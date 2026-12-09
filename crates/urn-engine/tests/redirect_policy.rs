// SPDX-License-Identifier: MPL-2.0
#![cfg(all(windows, feature = "servo-backend"))]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};
use urn_engine::{
    EngineConfig, Event, RequestPolicy, Session, Url, ViewEvent, Viewport, start_offscreen,
};

struct Server {
    address: SocketAddr,
    requests: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Server {
    fn start(address: SocketAddr, denied_url: Option<String>) -> Self {
        let listener = TcpListener::bind(address).expect("loopback fixture bind failed");
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let observed = requests.clone();
        let stopping = stop.clone();
        let worker = thread::spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if let Err(error) = serve(stream, &observed, denied_url.as_deref()) {
                            eprintln!("fixture HTTP error: {error}");
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(error) => panic!("fixture accept: {error}"),
                }
            }
        });
        Self {
            address,
            requests,
            stop,
            worker: Some(worker),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    fn count(&self, path: &str) -> usize {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.as_str() == path)
            .count()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            worker.join().expect("fixture worker crashed");
        }
    }
}

fn serve(
    mut stream: TcpStream,
    requests: &Mutex<Vec<String>>,
    denied_url: Option<&str>,
) -> std::io::Result<()> {
    // Winsock accept can inherit FIONBIO from the nonblocking listener.
    // Restore blocking mode on the accepted stream before reading HTTP.
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    let path = {
        let mut reader = BufReader::new(&stream);
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let path = line
            .split_whitespace()
            .nth(1)
            .unwrap_or_default()
            .to_owned();
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
                break;
            }
        }
        path
    };
    requests.lock().unwrap().push(path.clone());
    let mut location = None;
    let body = match path.as_str() {
        "/" => format!(
            r#"<!doctype html><meta charset="utf-8"><title>redirect pending</title><script>
Promise.allSettled([
  fetch('/allow').then(r => r.text()),
  fetch('/chain').then(r => r.text()),
  fetch('/deny'),
  fetch('/deny-chain'),
  fetch({:?}),
  fetch('/urn-ad'),
  fetch('/urn-ad-allowed').then(r => r.text()),
  fetch('/ad-hop')
]).then(r => {{
  const ok = r[0].status === 'fulfilled' && r[0].value === 'allowed' &&
             r[1].status === 'fulfilled' && r[1].value === 'allowed' &&
             r.slice(2, 5).every(x => x.status === 'rejected') &&
             r[5].status === '{}' &&
             r[6].status === 'fulfilled' && r[6].value === 'exception' &&
             r[7].status === '{}';
  document.title = ok ? 'redirect pass' : 'redirect fail ' + JSON.stringify(r.map(x => x.status));
}});
</script>"#,
            denied_url.expect("allowed fixture must have denied URL"),
            if cfg!(feature = "brave-content-blocking") {
                "rejected"
            } else {
                "fulfilled"
            },
            if cfg!(feature = "brave-content-blocking") {
                "rejected"
            } else {
                "fulfilled"
            },
        ),
        "/allow" => {
            location = Some("/ok");
            String::new()
        }
        "/chain" => {
            location = Some("/allow");
            String::new()
        }
        "/deny-chain" => {
            location = Some("/deny");
            String::new()
        }
        "/deny" => {
            location = Some(denied_url.unwrap());
            String::new()
        }
        "/urn-ad" => "advertisement".to_owned(),
        "/urn-ad-allowed" => "exception".to_owned(),
        "/ad-hop" => {
            location = Some("/urn-ad");
            String::new()
        }
        "/ok" => "allowed".to_owned(),
        "/blocked" => "denied destination reached".to_owned(),
        _ => String::new(),
    };
    let status = if location.is_some() {
        "302 Found"
    } else {
        "200 OK"
    };
    let headers = location
        .map(|value| format!("Location: {value}\r\n"))
        .unwrap_or_default();
    write!(
        stream,
        "HTTP/1.1 {status}\r\n{headers}Content-Type: text/html; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()?;
    stream.shutdown(std::net::Shutdown::Write)?;
    Ok(())
}

#[test]
fn actual_redirect_targets_are_checked() {
    let denied = Server::start(SocketAddr::from((Ipv6Addr::LOCALHOST, 0)), None);
    let denied_url = denied.url("/blocked");
    let mut probe = TcpStream::connect(denied.address).unwrap();
    probe
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    // Exercise acceptance before request bytes arrive (the Winsock race).
    thread::sleep(Duration::from_millis(50));
    write!(
        probe,
        "GET /blocked HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        denied.address
    )
    .unwrap();
    let mut response = String::new();
    probe.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert_eq!(denied.count("/blocked"), 1);

    let allowed = Server::start(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), Some(denied_url));
    let mut policy = RequestPolicy::default();
    policy.deny_host("[::1]").unwrap();
    let viewport = Viewport::new(320, 240, 1.0).unwrap();
    let mut session = start_offscreen(
        EngineConfig {
            policy,
            #[cfg(feature = "brave-content-blocking")]
            content_filter_list: Some(
                "*/urn-ad*$xmlhttprequest\n@@*/urn-ad-allowed$xmlhttprequest\n".to_owned(),
            ),
            ..Default::default()
        },
        viewport,
    )
    .unwrap();
    let id = session.create_view(viewport).unwrap();
    session.show(Some(id)).unwrap();
    session.focus(id, true).unwrap();
    session
        .navigate(id, &Url::parse(&allowed.url("/")).unwrap())
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut passed = false;
    let mut last_title = None;
    while Instant::now() < deadline && !passed {
        for event in session.poll() {
            match event {
                Event::BackendError(error) => panic!("backend error: {error}"),
                Event::View {
                    event: ViewEvent::Crashed,
                    ..
                } => panic!("view crashed"),
                Event::View {
                    id: owner,
                    event: ViewEvent::TitleChanged(Some(title)),
                } if owner == id => {
                    assert!(!title.starts_with("redirect fail"), "{title}");
                    passed |= title == "redirect pass";
                    last_title = Some(title);
                }
                _ => {}
            }
        }
        if !passed {
            thread::sleep(Duration::from_millis(5));
        }
    }
    assert!(
        passed,
        "redirect fixture timed out; title={last_title:?}; requests={:?}",
        allowed.requests.lock().unwrap()
    );
    assert_eq!(allowed.count("/ok"), 2);
    assert_eq!(allowed.count("/allow"), 2);
    assert_eq!(allowed.count("/deny"), 2);
    assert_eq!(allowed.count("/chain"), 1);
    assert_eq!(allowed.count("/deny-chain"), 1);
    assert_eq!(allowed.count("/ad-hop"), 1);
    assert_eq!(allowed.count("/urn-ad-allowed"), 1);
    assert_eq!(
        allowed.count("/urn-ad"),
        if cfg!(feature = "brave-content-blocking") {
            0
        } else {
            2
        },
        "blocked content must never reach the HTTP fixture",
    );
    assert_eq!(
        denied.count("/blocked"),
        1,
        "only the independent probe may hit the denied host"
    );
    session.destroy_view(id).unwrap();
    session.shutdown();
}
