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
    allowed: Arc<AtomicUsize>,
    second: Arc<AtomicUsize>,
    control: Arc<AtomicUsize>,
    denied: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Fixture {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let allowed = Arc::new(AtomicUsize::new(0));
        let second = Arc::new(AtomicUsize::new(0));
        let control = Arc::new(AtomicUsize::new(0));
        let denied = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (allowed_count, denied_count, shutdown) =
            (allowed.clone(), denied.clone(), stop.clone());
        let (second_count, control_count) = (second.clone(), control.clone());
        let worker = thread::spawn(move || {
            while !shutdown.load(Ordering::Relaxed) {
                let (mut stream, _) = match listener.accept() {
                    Ok(connection) => connection,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(error) => panic!("fixture accept failed: {error}"),
                };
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
                let body = match path {
                    "/blocked" => {
                        denied_count.fetch_add(1, Ordering::Relaxed);
                        String::from("This request should have been blocked")
                    }
                    "/redirect" => {
                        status = "302 Found";
                        headers = format!("Location: http://127.0.0.1:{port}/blocked\r\n");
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
                                const expectedOrigin = "http://localhost:{child_port}";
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
                                <iframe src="http://localhost:{child_port}/origin-child"></iframe>"#
                            ),
                            None => String::from("<!doctype html><title>invalid fixture port</title>"),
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
                                fetch("http://127.0.0.1:{port}/blocked"),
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
                    }) => {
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
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\n{headers}Content-Type: text/html; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Self {
            port,
            allowed,
            second,
            control,
            denied,
            stop,
            worker: Some(worker),
        }
    }

    /// Establish that the exact denied destination is reachable independently
    /// of the engine. A DNS or connection failure must not masquerade as blocking.
    fn verify_denied_endpoint(&self) {
        use std::io::Read;
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write!(
            stream,
            "GET /blocked HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            self.port
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(self.denied.swap(0, Ordering::Relaxed), 1);
    }

    fn url(&self, path: &str) -> Url {
        Url::parse(&format!("http://localhost:{}{path}", self.port)).unwrap()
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

fn wait_for(session: &mut impl Session, mut check: impl FnMut(Event) -> bool) {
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
            matched |= check(event);
        }
        if matched {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("timed out waiting for an engine event");
}

#[test]
fn real_servo_loads_blocks_paints_and_manages_views() {
    let fixture = Fixture::start();
    let cross_origin = Fixture::start();
    fixture.verify_denied_endpoint();
    let mut policy = RequestPolicy::default();
    policy.deny_host("127.0.0.1").unwrap();
    let viewport = Viewport::new(320, 240, 1.0).unwrap();
    let started = Instant::now();
    let mut session = start_offscreen(EngineConfig { policy, wake: None }, viewport).unwrap();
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
            &Url::parse(&format!("http://127.0.0.1:{}/blocked", fixture.port)).unwrap()
        ),
        Err(EngineError::NavigationDenied)
    );
    assert_eq!(session.stop(first), Err(EngineError::Unsupported));
    let navigation_started = Instant::now();
    session.navigate(first, &fixture.url("/fixture")).unwrap();
    wait_for(&mut session, |event| {
        matches!(event, Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
            if id == first && title == "fixture ready")
    });
    let fixture_loaded = navigation_started.elapsed();
    assert_eq!(fixture.allowed.load(Ordering::Relaxed), 1);
    assert_eq!(fixture.control.load(Ordering::Relaxed), 1);
    assert_eq!(fixture.denied.load(Ordering::Relaxed), 0);
    session.present(first).unwrap();
    session.request_screenshot(first).unwrap();
    wait_for(&mut session, |event| {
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
    wait_for(&mut session, |event| {
        matches!(event, Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
            if id == first && title == "second")
    });
    let before_reload = fixture.second.load(Ordering::Relaxed);
    session.reload(first).unwrap();
    wait_for(&mut session, |event| {
        matches!(event, Event::View {
            id,
            event: ViewEvent::LoadState(urn_engine::NavigationState::Complete),
        } if id == first && fixture.second.load(Ordering::Relaxed) > before_reload)
    });
    session.back(first).unwrap();
    wait_for(&mut session, |event| {
        matches!(event, Event::View { id, event: ViewEvent::UrlChanged(url) }
            if id == first && url.path() == "/fixture")
    });
    session.forward(first).unwrap();
    wait_for(&mut session, |event| {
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
    wait_for(&mut session, |event| {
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
    wait_for(&mut session, |event| {
        match event {
            Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
                if id == views[1] => {
                    assert_ne!(title, "origin failure", "cross-origin isolation failed");
                    title == "origin isolated"
                }
            _ => false,
        }
    });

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
            wait_for(&mut session, |event| {
                matches!(event, Event::View {
                    id, event: ViewEvent::TitleChanged(Some(observed))
                } if id == views[1] && observed == title)
            });
            durations.push(iteration.elapsed());
        }
        durations.sort_unstable();
        println!(
            "1000 navigations: total {:?}, median {:?}, p95 {:?}",
            start.elapsed(), durations[499], durations[949]
        );
        let start = Instant::now();
        for _ in 0..500 {
            let id = session.create_view(viewport).unwrap();
            session.destroy_view(id).unwrap();
            for event in session.poll() {
                assert!(
                    !matches!(event, Event::BackendError(_) | Event::View {
                        event: ViewEvent::Crashed, ..
                    }),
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
                    !matches!(event, Event::BackendError(_) | Event::View {
                        event: ViewEvent::Crashed, ..
                    }),
                    "backend failure during resize stress"
                );
            }
        }
        println!("1000 resize cycles: {:?}", start.elapsed());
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
