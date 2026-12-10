// SPDX-License-Identifier: MPL-2.0
#![cfg(all(windows, feature = "servo-backend"))]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use urn_engine::{
    EngineConfig, EngineError, Event, RequestPolicy, Session, Url, ViewEvent, Viewport,
    start_offscreen,
};

struct Fixture {
    port: u16,
    denied_port: u16,
    allowed: Arc<AtomicUsize>,
    second: Arc<AtomicUsize>,
    control: Arc<AtomicUsize>,
    redirects: Arc<AtomicUsize>,
    denied: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Fixture {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let denied_listener = TcpListener::bind("127.0.0.2:0").unwrap();
        denied_listener.set_nonblocking(true).unwrap();
        let denied_port = denied_listener.local_addr().unwrap().port();
        let allowed = Arc::new(AtomicUsize::new(0));
        let second = Arc::new(AtomicUsize::new(0));
        let control = Arc::new(AtomicUsize::new(0));
        let redirects = Arc::new(AtomicUsize::new(0));
        let denied = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (allowed_count, denied_count, shutdown) =
            (allowed.clone(), denied.clone(), stop.clone());
        let (second_count, control_count, redirect_count) =
            (second.clone(), control.clone(), redirects.clone());
        let worker = thread::spawn(move || {
            while !shutdown.load(Ordering::Relaxed) {
                let (mut stream, _) = match listener.accept().or_else(|error| {
                    if error.kind() == std::io::ErrorKind::WouldBlock {
                        denied_listener.accept()
                    } else {
                        Err(error)
                    }
                }) {
                    Ok(connection) => connection,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(error) => panic!("fixture accept failed: {error}"),
                };
                // Winsock accept inherits the listener's nonblocking mode.
                // Read timeouts apply only after switching back to blocking I/O.
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                stream
                    .set_write_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let path = line.split_whitespace().nth(1).unwrap_or_default();
                let mut status = "200 OK";
                let mut headers = String::new();
                let mut content_type = "text/html; charset=utf-8";
                let body = match path {
                    "/metadata-gate" => String::from(
                        r#"<!doctype html><title>metadata pending</title><script>fetch('/metadata-missing?token=synthetic-private').then(r=>r.text()).then(()=>document.title='metadata complete')</script>"#,
                    ),
                    "/metadata-missing?token=synthetic-private" => {
                        status = "404 Not Found";
                        headers = String::from("X-Private: synthetic-private\r\n");
                        String::from("synthetic-body")
                    }
                    "/dom-outline" => String::from(
                        r#"<!doctype html><title>DOM outline fixture</title><main><input value="synthetic-secret"><p>synthetic-secret</p></main>"#,
                    ),
                    "/data-write" => {
                        headers = String::from("Set-Cookie: urn_clear=A; Path=/; Max-Age=3600\r\n");
                        String::from(
                            r#"<!doctype html><title>pending</title><script>localStorage.setItem('urn_clear','A');sessionStorage.setItem('urn_clear','A');document.title='data-'+localStorage.getItem('urn_clear')+sessionStorage.getItem('urn_clear')+(document.cookie.includes('urn_clear=A')?'A':'X');</script>"#,
                        )
                    }
                    "/data-read" => String::from(
                        r#"<!doctype html><title>pending</title><script>document.title='data-'+(localStorage.getItem('urn_clear')||'X')+(sessionStorage.getItem('urn_clear')||'X')+(document.cookie.includes('urn_clear=A')?'A':'X');</script>"#,
                    ),
                    "/stable-state" => String::from(
                        r#"<!doctype html><title>count-0</title><style>body,html{margin:0;width:100%;height:100%}button{width:100%;height:100%}</style><button onclick="document.title='count-'+(++window.clicks)">Increment</button><script>window.clicks=0</script>"#,
                    ),
                    "/split-left" => String::from(
                        r#"<!doctype html><title>left pending</title><style>html,body{margin:0;background:rgb(24,130,45)}</style><script>document.title='left-'+(6*7);</script>"#,
                    ),
                    "/split-right" => String::from(
                        r#"<!doctype html><title>right pending</title><style>html,body{margin:0;background:rgb(44,77,190)}</style><script>document.title='right-'+(6*7);</script>"#,
                    ),
                    "/urn-inspector-document" => String::from(
                        r#"<!doctype html><title>inspector pending</title><script src="/urn-inspector-script.js?token=synthetic"></script>"#,
                    ),
                    "/urn-inspector-script.js?token=synthetic" => {
                        content_type = "text/javascript";
                        String::from("document.title = 'inspector ready';")
                    }
                    "/urn-alpha-mask" => {
                        include_str!("../../../tests/fixtures/rendering/urn-alpha-mask.html").into()
                    }
                    "/urn-mask-geometry" => {
                        include_str!("../../../tests/fixtures/rendering/urn-mask-geometry.html")
                            .into()
                    }
                    "/icons" => include_str!("../../../tests/fixtures/rendering/icons.html").into(),
                    "/half.svg" => {
                        content_type = "image/svg+xml";
                        include_str!("../../../tests/fixtures/rendering/half.svg").into()
                    }
                    "/blocked" => {
                        denied_count.fetch_add(1, Ordering::Relaxed);
                        String::from("This request should have been blocked")
                    }
                    "/redirect" => {
                        redirect_count.fetch_add(1, Ordering::Relaxed);
                        status = "302 Found";
                        headers = format!("Location: http://127.0.0.2:{denied_port}/blocked\r\n");
                        String::new()
                    }
                    "/urn-same-origin-redirect" => {
                        status = "302 Found";
                        headers = String::from("Location: /second\r\n");
                        String::new()
                    }
                    path if path.starts_with("/urn-cross-origin-redirect?port=") => {
                        let destination = path
                            .strip_prefix("/urn-cross-origin-redirect?port=")
                            .and_then(|value| value.parse::<u16>().ok())
                            .unwrap();
                        redirect_count.fetch_add(1, Ordering::Relaxed);
                        status = "302 Found";
                        headers = format!("Location: http://127.0.0.1:{destination}/second\r\n");
                        String::new()
                    }
                    "/second" => {
                        second_count.fetch_add(1, Ordering::Relaxed);
                        String::from("<!doctype html><title>second</title>")
                    }
                    "/origin-child" => String::from(
                        r#"<!doctype html><title>origin child</title><script>
                        let isolated = false;
                        let storageIsolated = false;
                        try { void parent.document; } catch (error) {
                            isolated = error.name === "SecurityError";
                        }
                        try { storageIsolated = localStorage.getItem("urn-origin-parent") === null; }
                        catch (error) { storageIsolated = false; }
                        parent.postMessage({ isolated, storageIsolated }, "*");
                        </script>"#,
                    ),
                    path if path.starts_with("/origin-parent?port=") => {
                        let child_port = path
                            .strip_prefix("/origin-parent?port=")
                            .and_then(|port| port.parse::<u16>().ok());
                        match child_port {
                            Some(child_port) => format!(
                                r#"<!doctype html><title>origin checking</title><script>
                                localStorage.setItem("urn-origin-parent", "parent-only");
                                const expectedOrigin = "http://127.0.0.1:{child_port}";
                                window.addEventListener("message", event => {{
                                    const frame = document.querySelector("iframe");
                                    if (event.origin !== expectedOrigin ||
                                        event.source !== frame.contentWindow) return;
                                    let parentIsolated = false;
                                    try {{ void frame.contentWindow.document; }} catch (error) {{
                                        parentIsolated = error.name === "SecurityError";
                                    }}
                                    document.title = event.data.isolated &&
                                        event.data.storageIsolated && parentIsolated &&
                                        localStorage.getItem("urn-origin-parent") === "parent-only"
                                        ? "origin isolated" : "origin failure";
                                }});
                                </script>
                                <iframe src="http://127.0.0.1:{child_port}/origin-child"></iframe>"#
                            ),
                            None => {
                                String::from("<!doctype html><title>invalid fixture port</title>")
                            }
                        }
                    }
                    "/control" => {
                        control_count.fetch_add(1, Ordering::Relaxed);
                        String::from("control reached")
                    }
                    "/fixture" => {
                        allowed_count.fetch_add(1, Ordering::Relaxed);
                        format!(
                            r#"<!doctype html>
                            <title>loading</title>
                            <style>body {{ background: rgb(24, 130, 45); }}</style>
                            <script>
                            Promise.allSettled([
                                fetch("http://127.0.0.2:{denied_port}/blocked"),
                                fetch("/redirect"),
                                fetch("/control").then(response => response.text())
                            ]).then(results => {{
                                document.title = results[0].status === "rejected" &&
                                    results[1].status === "rejected" &&
                                    results[2].status === "fulfilled" &&
                                    results[2].value === "control reached"
                                    ? "fixture ready"
                                    : "unexpected request";
                            }});
                            </script>"#
                        )
                    }
                    path if path.strip_prefix("/stress-").is_some_and(|n| {
                        !n.is_empty() && n.bytes().all(|byte| byte.is_ascii_digit())
                    }) =>
                    {
                        let title = &path[1..];
                        format!("<!doctype html><title>{title}</title>")
                    }
                    _ => String::new(),
                };
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) if line == "\r\n" => break,
                        Ok(_) => {}
                    }
                }
                let response = format!(
                    "HTTP/1.1 {status}\r\n{headers}Content-Type: {content_type}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        Self {
            port,
            denied_port,
            allowed,
            second,
            control,
            redirects,
            denied,
            stop,
            worker: Some(worker),
        }
    }

    /// Establish that the exact denied destination is reachable independently
    /// of the engine. A DNS or connection failure must not masquerade as blocking.
    fn verify_denied_endpoint(&self) {
        use std::io::Read;
        let mut stream = TcpStream::connect(("127.0.0.2", self.denied_port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let request = format!(
            "GET /blocked HTTP/1.1\r\nHost: 127.0.0.2:{}\r\nConnection: close\r\n\r\n",
            self.denied_port
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(self.denied.swap(0, Ordering::Relaxed), 1);
    }

    fn url(&self, path: &str) -> Url {
        Url::parse(&format!("http://127.0.0.1:{}{path}", self.port)).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn wait_for(session: &mut impl Session, operation: &str, mut check: impl FnMut(Event) -> bool) {
    let mut recent = std::collections::VecDeque::with_capacity(12);
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        let mut matched = false;
        for event in session.poll() {
            if let Event::BackendError(error) = &event {
                panic!("backend error while waiting: {error}");
            }
            assert!(
                !matches!(
                    &event,
                    Event::View {
                        event: ViewEvent::Crashed,
                        ..
                    }
                ),
                "WebView crashed while waiting"
            );
            if !matches!(
                &event,
                Event::View {
                    event: ViewEvent::FrameReady | ViewEvent::Screenshot(_),
                    ..
                }
            ) {
                if recent.len() == 12 {
                    recent.pop_front();
                }
                recent.push_back(format!("{event:?}"));
            }
            matched |= check(event);
        }
        if matched {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("timed out during {operation}; recent events: {recent:#?}");
}

#[test]
fn real_servo_loads_blocks_paints_and_manages_views() {
    let fixture = Fixture::start();
    let cross_origin = Fixture::start();
    fixture.verify_denied_endpoint();
    let mut policy = RequestPolicy::default();
    policy.deny_host("127.0.0.2").unwrap();
    let viewport = Viewport::new(320, 240, 1.0).unwrap();
    let started = Instant::now();
    let mut session = start_offscreen(
        EngineConfig {
            policy,
            #[cfg(feature = "local-debugger")]
            document_inspector_confirmed: std::env::var_os("URN_DOCUMENT_INSPECTOR_TEST").is_some(),
            independent_surface_limit: if std::env::var_os("URN_STABLE_SURFACE_TEST").is_some() {
                Some(3)
            } else {
                None
            },
            ..Default::default()
        },
        viewport,
    )
    .unwrap();
    let initialization = started.elapsed();
    let views = (0..10)
        .map(|_| session.create_view(viewport).unwrap())
        .collect::<Vec<_>>();
    let first = views[0];
    session.show(Some(first)).unwrap();
    session.focus(first, true).unwrap();
    assert!(!session.capabilities().renderer_isolated);
    assert_eq!(
        session.navigate(first, &Url::parse("file:///C:/urn-fixture.txt").unwrap()),
        Err(EngineError::NavigationDenied)
    );
    assert_eq!(
        session.navigate(
            first,
            &Url::parse(&format!("http://127.0.0.2:{}/blocked", fixture.denied_port)).unwrap()
        ),
        Err(EngineError::NavigationDenied)
    );
    assert_eq!(session.stop(first), Err(EngineError::Unsupported));

    let navigation_started = Instant::now();
    session.navigate(first, &fixture.url("/fixture")).unwrap();
    wait_for(
        &mut session,
        "initial HTML, JavaScript, and Fetch checks",
        |event| {
            if let Event::View {
                id,
                event: ViewEvent::TitleChanged(Some(title)),
            } = event
                && id == first
            {
                assert!(
                    !matches!(title.as_str(), "Error loading page" | "unexpected request"),
                    "fixture title {title:?} on port {} (page {}, control {}, denied {})",
                    fixture.port,
                    fixture.allowed.load(Ordering::Relaxed),
                    fixture.control.load(Ordering::Relaxed),
                    fixture.denied.load(Ordering::Relaxed)
                );
                return title == "fixture ready";
            }
            false
        },
    );
    let fixture_loaded = navigation_started.elapsed();
    assert_eq!(fixture.allowed.load(Ordering::Relaxed), 1);
    assert_eq!(fixture.control.load(Ordering::Relaxed), 1);
    assert_eq!(fixture.redirects.load(Ordering::Relaxed), 1);
    assert_eq!(fixture.denied.load(Ordering::Relaxed), 0);
    session.present(first).unwrap();
    session.request_screenshot(first).unwrap();
    wait_for(&mut session, "screenshot capture", |event| {
        let Event::View {
            id,
            event: ViewEvent::Screenshot(result),
        } = event
        else {
            return false;
        };
        assert_eq!(id, first);
        let image = result.unwrap();
        assert_eq!((image.width, image.height), (320, 240));
        let center = ((image.height / 2 * image.width + image.width / 2) * 4) as usize;
        assert_eq!(&image.rgba[center..center + 4], &[24, 130, 45, 255]);
        true
    });
    let navigation = session.navigate(first, &fixture.url("/second")).unwrap();
    wait_for(&mut session, "second page title", |event| {
        matches!(event, Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
            if id == first && title == "second")
    });
    let before_reload = fixture.second.load(Ordering::Relaxed);
    session.reload(first).unwrap();
    wait_for(&mut session, "reload completion", |event| {
        matches!(event, Event::View {
            id,
            event: ViewEvent::LoadState(urn_engine::NavigationState::Complete),
        } if id == first && fixture.second.load(Ordering::Relaxed) > before_reload)
    });
    session.back(first).unwrap();
    wait_for(&mut session, "back navigation", |event| {
        matches!(event, Event::View { id, event: ViewEvent::UrlChanged(url) }
            if id == first && url.path() == "/fixture")
    });
    session.forward(first).unwrap();
    wait_for(&mut session, "forward navigation", |event| {
        matches!(event, Event::View { id, event: ViewEvent::UrlChanged(url) }
            if id == first && url.path() == "/second")
    });
    session.show(Some(views[1])).unwrap();
    assert_eq!(session.present(first), Err(EngineError::HiddenView));
    session
        .resize(views[1], Viewport::new(360, 260, 1.25).unwrap())
        .unwrap();
    let next = session.navigate(views[1], &fixture.url("/second")).unwrap();
    assert_ne!(navigation, next);
    wait_for(&mut session, "second WebView title", |event| {
        matches!(event, Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
            if id == views[1] && title == "second")
    });
    assert_eq!(
        session.input(
            first,
            urn_engine::Input::PointerMoved(urn_engine::Point { x: 0.0, y: 0.0 })
        ),
        Err(EngineError::HiddenView)
    );
    assert_eq!(
        session.input(
            views[1],
            urn_engine::Input::PointerMoved(urn_engine::Point {
                x: f32::NAN,
                y: 0.0
            })
        ),
        Err(EngineError::InvalidInput)
    );
    // Separate loopback ports are separate origins. Both servers are allowed
    // by request policy, so this tests the engine's own origin/storage rules.
    let origin_url = fixture.url(&format!("/origin-parent?port={}", cross_origin.port));
    session.navigate(views[1], &origin_url).unwrap();
    wait_for(
        &mut session,
        "cross-origin DOM and storage checks",
        |event| match event {
            Event::View {
                id,
                event: ViewEvent::TitleChanged(Some(title)),
            } if id == views[1] => {
                assert_ne!(title, "origin failure", "cross-origin isolation failed");
                title == "origin isolated"
            }
            _ => false,
        },
    );

    let icon_view = views[1];
    session
        .resize(icon_view, Viewport::new(640, 570, 1.0).unwrap())
        .unwrap();
    session.navigate(icon_view, &fixture.url("/icons")).unwrap();
    wait_for(&mut session, "icon fixture navigation", |event| {
        matches!(event, Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
            if id == icon_view && title == "URN icon rendering fixture")
    });
    session.request_screenshot(icon_view).unwrap();
    wait_for(&mut session, "icon fixture pixel comparison", |event| {
        let Event::View {
            id,
            event: ViewEvent::Screenshot(result),
        } = event
        else {
            return false;
        };
        assert_eq!(id, icon_view);
        let image = result.unwrap();
        assert_eq!((image.width, image.height), (640, 570));
        let pixel = |x, y| {
            let i = ((y * image.width + x) * 4) as usize;
            <[u8; 4]>::try_from(&image.rgba[i..i + 4]).unwrap()
        };
        let foreground = [33, 170, 121, 255];
        let tile = [37, 54, 72, 255];
        assert_eq!(pixel(45, 110), foreground, "solid control");
        assert_eq!(pixel(235, 110), foreground, "external SVG image left");
        assert_eq!(pixel(269, 110), tile, "external SVG image right");
        assert_eq!(pixel(425, 110), foreground, "inline SVG left");
        assert_eq!(pixel(461, 110), tile, "inline SVG right");
        assert_eq!(pixel(45, 360), foreground, "clip-path left");
        assert_eq!(pixel(77, 360), tile, "clip-path right");
        assert_eq!(pixel(235, 484), [242, 246, 251, 255], "themed icon left");
        println!(
            "Urn mask right-side pixels (gradient, image, fragment, themed icon): {:?}",
            [
                pixel(77, 235),
                pixel(269, 235),
                pixel(461, 235),
                pixel(269, 484)
            ]
        );
        true
    });

    // Two genuinely separate software rendering contexts must show live,
    // independently sized views simultaneously. A static screenshot in a
    // host pane would not satisfy these checks.
    let right_size = Viewport::new(180, 120, 1.0).unwrap();
    let right = session.create_offscreen_auxiliary(right_size).unwrap();
    assert_ne!(right, icon_view);
    assert_eq!(session.present(right), Err(EngineError::HiddenView));
    if std::env::var_os("URN_STABLE_SURFACE_TEST").is_none() {
        assert!(session.create_offscreen_auxiliary(right_size).is_err());
    }
    assert_eq!(
        session.show(Some(right)),
        Err(EngineError::InvalidView(right))
    );
    session.resize(icon_view, viewport).unwrap();
    session.show_auxiliary(right, true).unwrap();
    session
        .navigate(icon_view, &fixture.url("/split-left"))
        .unwrap();
    session
        .navigate(right, &fixture.url("/split-right"))
        .unwrap();
    let mut left_ready = false;
    let mut right_ready = false;
    wait_for(&mut session, "two independently loaded views", |event| {
        if let Event::View {
            id,
            event: ViewEvent::TitleChanged(Some(title)),
        } = event
        {
            left_ready |= id == icon_view && title == "left-42";
            right_ready |= id == right && title == "right-42";
        }
        left_ready && right_ready
    });
    session.focus(right, true).unwrap();
    session.focus(icon_view, true).unwrap();
    session.present(icon_view).unwrap();
    session.present(right).unwrap();
    session.request_screenshot(icon_view).unwrap();
    session.request_screenshot(right).unwrap();
    let mut left_painted = false;
    let mut right_painted = false;
    wait_for(
        &mut session,
        "independent surface dimensions and pixels",
        |event| {
            if let Event::View {
                id,
                event: ViewEvent::Screenshot(result),
            } = event
            {
                let (size, expected) = if id == icon_view {
                    (viewport, [24, 130, 45, 255])
                } else if id == right {
                    (right_size, [44, 77, 190, 255])
                } else {
                    return false;
                };
                let image = result.unwrap();
                assert_eq!((image.width, image.height), (size.width(), size.height()));
                let offset = ((image.height / 2 * image.width + image.width / 2) * 4) as usize;
                assert_eq!(&image.rgba[offset..offset + 4], &expected);
                left_painted |= id == icon_view;
                right_painted |= id == right;
            }
            left_painted && right_painted
        },
    );
    #[cfg(feature = "local-debugger")]
    if std::env::var_os("URN_DOCUMENT_INSPECTOR_TEST").is_some() {
        session
            .navigate(right, &fixture.url("/urn-inspector-document"))
            .unwrap();
        wait_for(
            &mut session,
            "inspector document loaded",
            |event| matches!(event, Event::View { id, event: ViewEvent::LoadState(urn_engine::NavigationState::Complete) } if id == right),
        );
        // A commit notification can reach the actor registry after the
        // host's load-complete callback. Bound all retries by a deadline.
        let deadline = Instant::now() + Duration::from_secs(20);
        let expected = fixture.url("/urn-inspector-script.js").to_string();
        loop {
            assert!(
                Instant::now() < deadline,
                "visible auxiliary source binding not observed"
            );
            session.poll();
            if !session.document_sources_pending() {
                session.document_sources_request(right).unwrap();
            }
            if let Ok(Some(result)) = session.document_sources_poll() {
                assert_eq!(result.view, right);
                if result.sources.contains(&expected) {
                    assert!(!result.sources.iter().any(|url| url.contains("token=")));
                    break;
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        session.document_sources_request(right).unwrap();
        session.show_auxiliary(right, false).unwrap();
        let deadline = Instant::now() + Duration::from_secs(7);
        while session.document_sources_pending() {
            assert!(
                Instant::now() < deadline,
                "hidden auxiliary inspector request did not drain"
            );
            session.poll();
            assert!(!matches!(session.document_sources_poll(), Ok(Some(_))));
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            session.document_sources_request(right),
            Err(EngineError::HiddenView)
        );
        session.show_auxiliary(right, true).unwrap();
        println!("URN_AUXILIARY_DOCUMENT_INSPECTOR=PASS");
    }
    session.show_auxiliary(right, false).unwrap();
    assert_eq!(session.present(right), Err(EngineError::HiddenView));
    session.present(icon_view).unwrap();
    session.show_auxiliary(right, true).unwrap();
    session.present(right).unwrap();
    session.destroy_view(right).unwrap();
    assert_eq!(session.present(right), Err(EngineError::InvalidView(right)));
    session.present(icon_view).unwrap();
    println!("URN_AUXILIARY_SURFACES=PASS");

    if std::env::var_os("URN_STABLE_SURFACE_TEST").is_some() {
        use urn_engine::{Input, MouseButton, Point};
        let mut tabs = Vec::new();
        for _ in 0..3 {
            let id = session.create_offscreen_auxiliary(viewport).unwrap();
            session.show_auxiliary(id, true).unwrap();
            session.navigate(id, &fixture.url("/stable-state")).unwrap();
            wait_for(
                &mut session,
                "stable tab initial load",
                |event| matches!(event,Event::View{id:owner,event:ViewEvent::TitleChanged(Some(title))} if owner==id && title=="count-0"),
            );
            session.show_auxiliary(id, false).unwrap();
            tabs.push(id);
        }
        assert!(session.create_offscreen_auxiliary(viewport).is_err());
        let click = |session: &mut dyn Session, id| {
            session.focus(id, true).unwrap();
            let point = Point { x: 30.0, y: 30.0 };
            session.input(id, Input::PointerMoved(point)).unwrap();
            for pressed in [true, false] {
                session
                    .input(
                        id,
                        Input::PointerButton {
                            point,
                            button: MouseButton::Left,
                            pressed,
                        },
                    )
                    .unwrap();
            }
        };
        // Rotate every view through visible/hidden roles, without navigation
        // or view recreation. Each page retains its own JS counter.
        for count in 1..=2 {
            for &id in tabs.iter().rev() {
                session
                    .resize(
                        id,
                        Viewport::new(280 + count * 20, 200 + count * 20, 1.0).unwrap(),
                    )
                    .unwrap();
                session.show_auxiliary(id, true).unwrap();
                session.present(id).unwrap();
                click(&mut session, id);
                let expected = format!("count-{count}");
                wait_for(
                    &mut session,
                    "retained independent JS state",
                    |event| matches!(event,Event::View{id:owner,event:ViewEvent::TitleChanged(Some(title))} if owner==id && title==expected),
                );
                session.show_auxiliary(id, false).unwrap();
                assert_eq!(session.present(id), Err(EngineError::HiddenView));
            }
        }
        for id in tabs {
            session.destroy_view(id).unwrap();
        }
        let replacement = session.create_offscreen_auxiliary(viewport).unwrap();
        session.destroy_view(replacement).unwrap();
        println!("URN_STABLE_TAB_SURFACES=PASS");
    }

    // Optional pixel gate for the patched upstream compositor. Never infer
    // a pass from style parsing, a screenshot callback, or only opaque pixels.
    if std::env::var_os("URN_ALPHA_MASK_TEST").is_some() {
        session.resize(icon_view, viewport).unwrap();
        session
            .navigate(icon_view, &fixture.url("/urn-alpha-mask"))
            .unwrap();
        wait_for(&mut session, "alpha mask document", |event| {
            matches!(event, Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
                if id == icon_view && title == "URN isolated PNG alpha mask acceptance")
        });
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut last = None;
        loop {
            session.present(icon_view).unwrap();
            session.request_screenshot(icon_view).unwrap();
            let mut passed = false;
            wait_for(&mut session, "alpha mask capture", |event| {
                let Event::View {
                    id,
                    event: ViewEvent::Screenshot(result),
                } = event
                else {
                    return false;
                };
                if id != icon_view {
                    return false;
                }
                let image = result.unwrap();
                assert_eq!((image.width, image.height), (320, 240));
                let pixel = |x: u32, y: u32| {
                    let i = ((y * image.width + x) * 4) as usize;
                    <[u8; 4]>::try_from(&image.rgba[i..i + 4]).unwrap()
                };
                let observed = [
                    pixel(20, 30),
                    pixel(60, 30),
                    pixel(100, 30),
                    pixel(60, 90),
                    pixel(60, 150),
                ];
                let expected: [[u8; 4]; 5] = [
                    [255, 255, 255, 255],
                    [255, 127, 127, 255],
                    [255, 0, 0, 255],
                    [255, 0, 0, 255],
                    [255, 255, 255, 255],
                ];
                passed = observed
                    .iter()
                    .zip(expected.iter())
                    .all(|(actual, target)| {
                        actual
                            .iter()
                            .zip(target.iter())
                            .all(|(a, b)| a.abs_diff(*b) <= 2)
                    });
                last = Some(observed);
                true
            });
            if passed {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "alpha mask pixel mismatch: {last:?}"
            );
            thread::sleep(Duration::from_millis(100));
        }
        println!("URN_WEBRENDER_ALPHA_MASK_GROUP=PASS");
    }

    if std::env::var_os("URN_MASK_GEOMETRY_TEST").is_some() {
        session.resize(icon_view, viewport).unwrap();
        session
            .navigate(icon_view, &fixture.url("/urn-mask-geometry"))
            .unwrap();
        wait_for(&mut session, "mask geometry document", |event| {
            matches!(event, Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
                if id == icon_view && title == "URN mask geometry acceptance")
        });
        // Each nontrivial geometry has transparent/half-alpha/opaque controls.
        // Cover's source rectangle must not be rescaled to the clipped width.
        let samples: [(u32, u32, u8); 14] = [
            (55, 30, 255),
            (70, 30, 255),
            (90, 30, 127),
            (110, 30, 0),
            (110, 5, 255),
            (5, 90, 255),
            (30, 90, 127),
            (55, 90, 0),
            (65, 90, 255),
            (5, 150, 255),
            (60, 150, 127),
            (95, 150, 0),
            (50, 195, 0),
            (50, 220, 255),
        ];
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            session.present(icon_view).unwrap();
            session.request_screenshot(icon_view).unwrap();
            let mut observed = Vec::new();
            wait_for(&mut session, "mask geometry capture", |event| {
                let Event::View {
                    id,
                    event: ViewEvent::Screenshot(result),
                } = event
                else {
                    return false;
                };
                if id != icon_view {
                    return false;
                }
                let image = result.unwrap();
                assert_eq!((image.width, image.height), (320, 240));
                for (x, y, _) in samples {
                    let offset = ((y * image.width + x) * 4) as usize;
                    observed.push(<[u8; 4]>::try_from(&image.rgba[offset..offset + 4]).unwrap());
                }
                true
            });
            if observed.iter().zip(samples).all(|(actual, (_, _, v))| {
                actual[0].abs_diff(255) <= 2
                    && actual[1].abs_diff(v) <= 2
                    && actual[2].abs_diff(v) <= 2
                    && actual[3].abs_diff(255) <= 2
            }) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "mask geometry pixel mismatch: {observed:?}"
            );
            thread::sleep(Duration::from_millis(100));
        }
        println!("URN_WEBRENDER_MASK_GEOMETRY=PASS");
    }

    session.observe_requests(true).unwrap();
    session
        .navigate(icon_view, &fixture.url("/data-write"))
        .unwrap();
    let mut observed = false;
    let mut stored = false;
    wait_for(
        &mut session,
        "request diagnostics and populated synthetic storage",
        |event| {
            match event {
                Event::View {
                    id,
                    event: ViewEvent::ResourceRequested(request),
                } if id == icon_view => {
                    if request.main_frame
                        && request.origin == fixture.url("/").origin().ascii_serialization()
                    {
                        assert_eq!(request.method, "GET");
                        assert!(request.host_policy_allowed);
                        observed = true;
                    }
                }
                Event::View {
                    id,
                    event: ViewEvent::TitleChanged(Some(title)),
                } if id == icon_view => {
                    stored |= title == "data-AAA";
                }
                _ => {}
            }
            observed && stored
        },
    );
    session.observe_requests(false).unwrap();
    session.clear_http_cache().unwrap();
    session.clear_cookies_and_web_storage().unwrap();
    session
        .navigate(icon_view, &fixture.url("/data-read"))
        .unwrap();
    wait_for(
        &mut session,
        "cleared cookies/localStorage/sessionStorage",
        |event| match event {
            Event::View {
                event: ViewEvent::ResourceRequested(_),
                ..
            } => panic!("diagnostics still recording"),
            Event::View {
                id,
                event: ViewEvent::TitleChanged(Some(title)),
            } if id == icon_view => title == "data-XXX",
            _ => false,
        },
    );
    println!("URN_REQUEST_DIAGNOSTICS_AND_WEB_STORAGE_CLEAR=PASS");
    session
        .navigate(icon_view, &fixture.url("/dom-outline"))
        .unwrap();
    wait_for(&mut session, "DOM outline fixture", |event| {
        matches!(event, Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
            if id == icon_view && title == "DOM outline fixture")
    });
    session.request_dom_outline(icon_view, 42).unwrap();
    wait_for(&mut session, "DOM outline callback", |event| match event {
        Event::View {
            id,
            event:
                ViewEvent::DomOutline {
                    request: 42,
                    result,
                },
        } if id == icon_view => {
            let outline = result.unwrap();
            assert!(outline.lines().any(|line| line.trim() == "main"));
            assert!(outline.lines().any(|line| line.trim() == "input"));
            assert!(!outline.contains("synthetic-secret"));
            true
        }
        _ => false,
    });
    println!("URN_DOM_OUTLINE=PASS");
    #[cfg(feature = "response-metadata")]
    {
        session.observe_responses(true).unwrap();
        session
            .navigate(icon_view, &fixture.url("/metadata-gate"))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut missing = false;
        let mut page = false;
        while Instant::now() < deadline && !(missing && page) {
            for event in session.poll() {
                if matches!(event, Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
                    if id == icon_view && title == "metadata complete")
                {
                    page = true;
                }
            }
            let (records, dropped) = session.drain_response_metadata().unwrap();
            assert_eq!(dropped, 0);
            for record in records {
                assert!(!format!("{record:?}").contains("synthetic-private"));
                assert!(!format!("{record:?}").contains("synthetic-body"));
                if record.status == 404
                    && record.origin == fixture.url("/").origin().ascii_serialization()
                {
                    assert!(record.completed);
                    assert_eq!(record.decoded_bytes, Some(14));
                    missing = true;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(missing && page, "missing actual 404 completion metadata");
        session.observe_responses(false).unwrap();
        assert_eq!(session.drain_response_metadata().unwrap(), (Vec::new(), 0));
        println!("URN_RESPONSE_METADATA=PASS");
    }

    // Optional local stress workload. It is intentionally opt-in so the
    // basic integration check remains suitable for every development build.
    if std::env::var_os("URN_ENGINE_STRESS").is_some() {
        let start = Instant::now();
        let mut durations = Vec::with_capacity(1000);
        for i in 0..1000 {
            let iteration = Instant::now();
            // Alternate title/URL to ensure the event belongs to this load.
            let title = format!("stress-{i}");
            let url = fixture.url(&format!("/{title}"));
            session.navigate(views[1], &url).unwrap();
            wait_for(&mut session, "stress navigation", |event| {
                matches!(event, Event::View {
                    id, event: ViewEvent::TitleChanged(Some(observed))
                } if id == views[1] && observed == title)
            });
            durations.push(iteration.elapsed());
        }
        durations.sort_unstable();
        println!(
            "1000 navigations: total {:?}, median {:?}, p95 {:?}",
            start.elapsed(),
            durations[499],
            durations[949]
        );
        let start = Instant::now();
        for _ in 0..500 {
            let id = session.create_view(viewport).unwrap();
            session.destroy_view(id).unwrap();
            for event in session.poll() {
                assert!(
                    !matches!(
                        event,
                        Event::BackendError(_)
                            | Event::View {
                                event: ViewEvent::Crashed,
                                ..
                            }
                    ),
                    "backend failure during view lifecycle stress"
                );
            }
        }
        println!("500 view lifecycle cycles: {:?}", start.elapsed());
        let start = Instant::now();
        for i in 0..1000 {
            let viewport = Viewport::new(320 + i % 20, 240 + i % 10, 1.0).unwrap();
            session.resize(views[1], viewport).unwrap();
            session.present(views[1]).unwrap();
            for event in session.poll() {
                assert!(
                    !matches!(
                        event,
                        Event::BackendError(_)
                            | Event::View {
                                event: ViewEvent::Crashed,
                                ..
                            }
                    ),
                    "backend failure during resize stress"
                );
            }
        }
        println!("1000 resize cycles: {:?}", start.elapsed());
    }
    if std::env::var_os("URN_ORIGIN_GUARD_TEST").is_some() {
        let guard_view = session.create_view(viewport).unwrap();
        session.show(Some(guard_view)).unwrap();
        // Both origins use the same host: the existing host deny list cannot
        // explain blocking a different port. Prove the target is reachable.
        let target = cross_origin.url("/second");
        session.navigate(guard_view, &target).unwrap();
        wait_for(
            &mut session,
            "direct cross-origin positive control",
            |event| {
                matches!(event, Event::View { id, event: ViewEvent::UrlChanged(url) }
                if id == guard_view && url == target)
            },
        );
        assert!(cross_origin.second.load(Ordering::Relaxed) > 0);
        session
            .navigate(guard_view, &fixture.url("/urn-same-origin-redirect"))
            .unwrap();
        wait_for(
            &mut session,
            "same-origin redirect positive control",
            |event| {
                matches!(event, Event::View { id, event: ViewEvent::UrlChanged(url) }
                if id == guard_view && url == fixture.url("/second"))
            },
        );
        let before = cross_origin.second.load(Ordering::Relaxed);
        let redirects_before = fixture.redirects.load(Ordering::Relaxed);
        session
            .navigate(
                guard_view,
                &fixture.url(&format!(
                    "/urn-cross-origin-redirect?port={}",
                    cross_origin.port
                )),
            )
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut served_at = None;
        while Instant::now() < deadline {
            for event in session.poll() {
                assert!(
                    !matches!(
                        &event,
                        Event::BackendError(_)
                            | Event::View {
                                event: ViewEvent::Crashed,
                                ..
                            }
                    ),
                    "backend failed during redirect guard"
                );
                assert!(
                    !matches!(&event, Event::View { id, event: ViewEvent::UrlChanged(url) }
                    if *id == guard_view && *url == target),
                    "cross-origin document committed"
                );
            }
            assert_eq!(
                cross_origin.second.load(Ordering::Relaxed),
                before,
                "redirect destination reached"
            );
            if fixture.redirects.load(Ordering::Relaxed) > redirects_before {
                let started = served_at.get_or_insert_with(Instant::now);
                if started.elapsed() >= Duration::from_secs(2) {
                    break;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            served_at.is_some_and(|t| t.elapsed() >= Duration::from_secs(2)),
            "redirect response was not observed for the full test window"
        );
        session
            .navigate(guard_view, &fixture.url("/second"))
            .unwrap();
        wait_for(
            &mut session,
            "same-origin navigation recovery after rejection",
            |event| {
                matches!(event, Event::View { id, event: ViewEvent::LoadState(urn_engine::NavigationState::Complete) }
                if id == guard_view)
            },
        );
        assert_eq!(cross_origin.second.load(Ordering::Relaxed), before);
        session.destroy_view(guard_view).unwrap();
        println!("URN_REQUESTED_ORIGIN_REDIRECT_GUARD=PASS");
    }
    for id in views {
        session.destroy_view(id).unwrap();
    }
    assert_eq!(
        session.destroy_view(first),
        Err(EngineError::InvalidView(first))
    );
    assert_eq!(fixture.denied.load(Ordering::Relaxed), 0);
    session.shutdown();
    println!("Servo initialization {initialization:?}, fixture load and JS {fixture_loaded:?}");
}
