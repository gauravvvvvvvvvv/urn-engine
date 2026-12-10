// SPDX-License-Identifier: MPL-2.0
#![cfg(all(windows, feature = "owned-download", feature = "url-session-restore"))]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use std::thread;
use std::time::{Duration, Instant};
use urn_engine::{AutoDownloadEvent, ContextMenuPrompt, EngineConfig, Event, Input, MenuEntry,
    MouseButton, NavigationState, Point, RequestPolicy, Session, Url, UrlHistory, ViewEvent,
    ViewId, Viewport, start_offscreen};

const PAYLOAD: &[u8] = b"URN original attachment\n";
const FIRST: &[u8] = b"resume prefix";
const LAST: &[u8] = b" and verified suffix";
const FIXTURE_TAG: &str = "\"urn-v1\"";

struct Request {
    path: String,
    cookie: bool,
    authorization: bool,
    range: Option<String>,
    if_range: Option<String>,
    encoding: Option<String>,
}

struct Fixture {
    port: u16,
    requests: Arc<Mutex<Vec<Request>>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Fixture {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let shutdown = stop.clone();
        let worker = thread::spawn(move || {
            while !shutdown.load(Ordering::Acquire) {
                let (mut socket, _) = match listener.accept() {
                    Ok(connection) => connection,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5)); continue;
                    }
                    Err(e) => panic!("fixture accept: {e}"),
                };
                socket.set_nonblocking(false).unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                socket.set_write_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut reader = BufReader::new(&socket);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() { continue; }
                let path = line.split_whitespace().nth(1).unwrap_or("").to_owned();
                let mut request = Request { path: path.clone(), cookie: false, authorization: false,
                    range: None, if_range: None, encoding: None };
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) if line == "\r\n" => break,
                        Ok(_) => {
                            if let Some((name, value)) = line.trim_end().split_once(':') {
                                let value = value.trim();
                                match name.to_ascii_lowercase().as_str() {
                                    "cookie" => request.cookie = value.contains("urn_fixture=synthetic"),
                                    "authorization" => request.authorization = true,
                                    "range" => request.range = Some(value.to_owned()),
                                    "if-range" => request.if_range = Some(value.to_owned()),
                                    "accept-encoding" => request.encoding = Some(value.to_owned()),
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                drop(reader);
                let cookie = request.cookie;
                if path.starts_with("/resume-") {
                    let total = FIRST.len() + LAST.len();
                    let (status, extra, body, declared) = match request.range {
                        None => {
                            let tag = if path == "/resume-weak" { "W/\"urn-v1\"" } else { FIXTURE_TAG };
                            ("200 OK", format!("ETag: {tag}\r\n"), FIRST, total)
                        }
                        Some(_) if path == "/resume-ignored" =>
                            ("200 OK", format!("ETag: {FIXTURE_TAG}\r\n"), LAST, LAST.len()),
                        Some(_) => {
                            let tag = if path == "/resume-changed" { "\"urn-v2\"" } else { FIXTURE_TAG };
                            let start = FIRST.len() + usize::from(path == "/resume-wrong-offset");
                            let end = total - 1;
                            let body = if path == "/resume-second-interruption" { &[] } else { LAST };
                            ("206 Partial Content", format!("ETag: {tag}\r\nContent-Range: bytes {start}-{end}/{total}\r\n"),
                                body, LAST.len())
                        }
                    };
                    let range = request.range.is_some();
                    seen.lock().unwrap().push(request);
                    let header = format!("HTTP/1.1 {status}\r\n{extra}Content-Disposition: attachment\r\nContent-Length: {declared}\r\nConnection: close\r\n\r\n");
                    let _ = socket.write_all(header.as_bytes()).and_then(|_| socket.write_all(body));
                    if !range { thread::sleep(Duration::from_millis(50)); }
                    continue;
                }
                seen.lock().unwrap().push(request);
                let (status, kind, extra, body) = if matches!(path.as_str(), "/truncated-navigation" | "/truncated-direct") {
                    ("200 OK", "application/octet-stream", "Content-Disposition: attachment; filename=truncated.bin\r\n", b"incomplete".to_vec())
                } else if path == "/attachment" && cookie {
                    ("200 OK", "application/octet-stream", "Content-Disposition: attachment; filename=ignored.bin\r\n", PAYLOAD.to_vec())
                } else if path == "/attachment" {
                    ("403 Forbidden", "text/plain", "", b"Synthetic fixture session required".to_vec())
                } else {
                    let target = if path == "/after" { "/truncated-navigation" } else { "/attachment" };
                    ("200 OK", "text/html; charset=utf-8", "Set-Cookie: urn_fixture=synthetic; Path=/; HttpOnly; SameSite=Strict\r\n",
                        format!("<!doctype html><title>Fixture {path}</title><style>body{{margin:0}}a{{display:block;width:220px;height:60px}}</style><a href='{target}'>Download fixture</a>").into_bytes())
                };
                let declared = if matches!(path.as_str(), "/truncated-navigation" | "/truncated-direct") { 4096 } else { body.len() };
                let header = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\n{extra}Cache-Control: no-store\r\nContent-Length: {declared}\r\nConnection: close\r\n\r\n");
                let _ = socket.write_all(header.as_bytes()).and_then(|_| socket.write_all(&body));
            }
        });
        Self { port, requests, stop, worker: Some(worker) }
    }
    fn url(&self, path: &str) -> Url { Url::parse(&format!("http://127.0.0.1:{}{path}", self.port)).unwrap() }
    fn count(&self, path: &str) -> usize {
        self.requests.lock().unwrap().iter().filter(|request| request.path == path).count()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() { worker.join().unwrap(); }
    }
}

fn spin(session: &mut dyn Session, label: &str, mut ready: impl FnMut(&mut dyn Session, &[Event]) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        let events = session.poll();
        assert!(!events.iter().any(|event| matches!(event, Event::BackendError(_) |
            Event::View { event: ViewEvent::Crashed, .. })), "engine failure in {label}");
        if ready(session, &events) { return; }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out: {label}");
}

fn wait_loaded(session: &mut dyn Session, view: ViewId, url: &Url) {
    let mut complete = false;
    spin(session, "committed document", |session, events| {
        complete |= events.iter().any(|event| matches!(event, Event::View { id, event: ViewEvent::LoadState(NavigationState::Complete) } if *id == view));
        complete && session.history_snapshot(view).is_some_and(|h| h.entries.get(h.current) == Some(url))
    });
}

fn click_fixture_link(session: &mut dyn Session, view: ViewId, button: MouseButton) {
    session.present(view).unwrap();
    let point = Point { x: 30.0, y: 20.0 };
    session.input(view, Input::PointerMoved(point)).unwrap();
    for pressed in [true, false] {
        session.input(view, Input::PointerButton { point, button, pressed }).unwrap();
    }
}

fn open_context_menu(session: &mut dyn Session, view: ViewId) -> ContextMenuPrompt {
    click_fixture_link(session, view, MouseButton::Right);
    let mut prompt = None;
    spin(session, "page context menu", |session, _| {
        prompt = session.context_menu(view);
        prompt.is_some()
    });
    prompt.unwrap()
}

#[test]
fn original_attachment_and_native_restored_back_forward_history() {
    let fixture = Fixture::start();
    let mut session = start_offscreen(EngineConfig {
        policy: RequestPolicy::controlled_loopback(), native_context_menus: true, ..Default::default()
    }, Viewport::new(640, 480, 1.0).unwrap()).unwrap();
    let a = fixture.url("/a");
    let b = fixture.url("/b");
    let c = fixture.url("/c");
    let attachment = fixture.url("/attachment");
    let view = session.create_view_at(Viewport::new(640, 480, 1.0).unwrap(), &b).unwrap();
    session.show(Some(view)).unwrap();
    wait_loaded(&mut session, view, &b);
    let saved = UrlHistory { entries: vec![a.clone(), b.clone(), c.clone()], current: 1 };
    session.restore_url_history(view, &saved).unwrap();
    let mut acknowledged = false;
    spin(&mut session, "actual history import", |session, _| {
        if !acknowledged {
            if let Some(result) = session.history_restore_result(view).unwrap() {
                assert!(result, "constellation rejected fresh matching document");
                acknowledged = true;
            }
        }
        acknowledged && session.history_snapshot(view).as_ref() == Some(&saved)
    });
    assert_eq!(fixture.count("/a"), 0);
    assert_eq!(fixture.count("/b"), 1);
    assert_eq!(fixture.count("/c"), 0);
    session.back(view).unwrap();
    wait_loaded(&mut session, view, &a);
    assert_eq!(fixture.count("/a"), 1);
    session.forward(view).unwrap();
    spin(&mut session, "forward to live current", |session, _| {
        session.history_snapshot(view).is_some_and(|h| h.entries.get(h.current) == Some(&b))
    });
    session.forward(view).unwrap();
    wait_loaded(&mut session, view, &c);
    assert_eq!(fixture.count("/c"), 1);

    // Physical page input, not a separate download API or a second request.
    session.focus(view, true).unwrap();
    session.set_auto_download_view(Some(view)).unwrap();
    click_fixture_link(&mut session, view, MouseButton::Left);
    spin(&mut session, "page attachment takeover", |session, events| {
        assert!(!events.iter().any(|e| matches!(e, Event::View { id, event: ViewEvent::UrlChanged(url) } if *id == view && url == &attachment)));
        match session.poll_auto_download().unwrap() {
            AutoDownloadEvent::Ready { view: Some(owner), source, bytes } => {
                assert_eq!(owner, view);
                assert_eq!(source, attachment);
                assert_eq!(bytes, PAYLOAD);
                true
            }
            AutoDownloadEvent::Failed { .. } => panic!("original attachment transfer failed"),
            _ => false,
        }
    });
    assert_eq!(fixture.count("/attachment"), 1, "original navigation must not be refetched");
    assert!(fixture.requests.lock().unwrap().iter().any(|request| request.path == "/attachment" && request.cookie),
        "original navigation must preserve the actual fixture session cookie");
    assert_eq!(session.history_snapshot(view).unwrap().entries.last(), Some(&c));

    // A user can navigate as soon as the host finishes receiving the response.
    session.navigate(view, &fixture.url("/after")).unwrap();
    wait_loaded(&mut session, view, &fixture.url("/after"));

    // A response that closes early despite a larger Content-Length must not
    // become a validated Ready transfer or a committed attachment document.
    let truncated = fixture.url("/truncated-navigation");
    click_fixture_link(&mut session, view, MouseButton::Left);
    spin(&mut session, "truncated automatic attachment", |session, events| {
        assert!(!events.iter().any(|event| matches!(event,
            Event::View { id, event: ViewEvent::UrlChanged(url) } if *id == view && url == &truncated)));
        match session.poll_auto_download().unwrap() {
            AutoDownloadEvent::Ready { .. } => panic!("truncated response was accepted"),
            AutoDownloadEvent::Failed { view: Some(owner), source: Some(source) } => {
                assert_eq!(owner, view);
                assert_eq!(source, truncated);
                true
            },
            _ => false,
        }
    });
    assert_eq!(fixture.count("/truncated-navigation"), 1);

    // The direct owned callback is also required to reject premature EOF.
    // No second request and no valid End may be delivered to the disk worker.
    session.set_auto_download_view(None).unwrap();
    let direct_url = fixture.url("/truncated-direct");
    let owned = session.start_direct_attachment(&direct_url, 64 * 1024, true).unwrap();
    spin(&mut session, "truncated direct attachment", |_, _| {
        use servo_net::urn_original_stream::Message;
        match owned.recv_timeout(Duration::from_millis(1)) {
            Ok(Message::End { .. }) => panic!("truncated direct response produced validated End"),
            Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => false,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => true,
        }
    });
    assert_eq!(fixture.count("/truncated-direct"), 1);
    drop(owned);
    check_direct_resume(&mut session, &fixture);
    let prompt = open_context_menu(&mut session, view);
    assert!(prompt.entries.iter().any(|entry| matches!(entry, MenuEntry::Separator)));
    assert!(prompt.entries.iter().any(|entry| matches!(entry, MenuEntry::Item { enabled: false, .. })));
    session.resolve_context_menu(view, prompt.token, None).unwrap();
    assert!(session.context_menu(view).is_none());
    assert!(session.resolve_context_menu(view, prompt.token, None).is_err());
    let prompt = open_context_menu(&mut session, view);
    let back = prompt.entries.iter().position(|entry|
        matches!(entry, MenuEntry::Item { label, enabled: true } if label == "Back"))
        .expect("Servo context menu exposes Back");
    session.resolve_context_menu(view, prompt.token, Some(back)).unwrap();
    spin(&mut session, "context menu Back commits the preceding document", |session, _|
        session.history_snapshot(view).is_some_and(|history| history.entries.get(history.current) == Some(&c)));
    println!("URN_ENGINE_CONTEXT_MENU_DISMISS_AND_BACK=PASS");

    session.navigate(view, &fixture.url("/recovery")).unwrap();
    wait_loaded(&mut session, view, &fixture.url("/recovery"));
    println!("URN_ENGINE_TRUNCATED_ATTACHMENT_RECOVERY=PASS");
    session.destroy_view(view).unwrap();
    session.shutdown();
    println!("URN_INTEGRATED_BROWSER_SERVICES=PASS");
}

fn check_direct_resume(session: &mut dyn Session, fixture: &Fixture) {
    use servo_net::urn_original_stream::Message;
    use std::sync::mpsc::RecvTimeoutError;
    let external = Url::parse("http://example.invalid/attachment").unwrap();
    assert!(session.start_direct_attachment(&external, 1024, true).is_err());
    for (path, expected_requests, complete) in [
        ("/resume-ok", 2, true),
        ("/resume-changed", 2, false),
        ("/resume-wrong-offset", 2, false),
        ("/resume-ignored", 2, false),
        ("/resume-second-interruption", 2, false),
        ("/resume-weak", 1, false),
    ] {
        let job = session.start_direct_attachment(&fixture.url(path), 1024, true).unwrap();
        let mut bytes = Vec::new();
        let mut headers = 0;
        spin(session, path, |_, _| match job.recv_timeout(Duration::from_millis(1)) {
            Ok(Message::Headers { status: 200 }) => { headers += 1; false }
            Ok(Message::Chunk { offset, bytes: chunk }) => {
                assert_eq!(offset, bytes.len() as u64);
                bytes.extend_from_slice(&chunk);
                false
            }
            Ok(Message::End { received }) => {
                assert!(complete, "[{path}] unverified response produced End");
                assert_eq!(received, bytes.len() as u64);
                assert!(job.begin_publish());
                true
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => {
                assert!(!complete, "[{path}] continuation stopped without End");
                true
            }
            other => panic!("unexpected event for {path}: {other:?}"),
        });
        assert_eq!(headers, 1, "{path}");
        assert_eq!(bytes, if complete { [FIRST, LAST].concat() } else { FIRST.to_vec() }, "{path}");
        let log = fixture.requests.lock().unwrap();
        let requests: Vec<_> = log.iter().filter(|request| request.path == path).collect();
        assert_eq!(requests.len(), expected_requests, "{path}");
        for request in &requests {
            assert!(!request.cookie && !request.authorization);
            assert_eq!(request.encoding.as_deref(), Some("identity"));
        }
        assert!(requests[0].range.is_none());
        if let Some(continuation) = requests.get(1) {
            assert_eq!(continuation.range.as_deref(), Some(format!("bytes={}-", FIRST.len()).as_str()));
            assert_eq!(continuation.if_range.as_deref(), Some(FIXTURE_TAG));
        }
    }
    println!("URN_ENGINE_VALIDATED_DIRECT_RESUME=PASS");
}
