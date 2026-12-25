// SPDX-License-Identifier: MPL-2.0
//! Deliberately failing release gate until actual content processes are confined.
//! All filesystem and network targets are synthetic and owned by this fixture.

#[cfg(not(windows))]
fn main() {
    eprintln!("Actual renderer confinement must be tested on Windows x64.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    windows::entry();
}

#[cfg(windows)]
mod windows {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::process::{Command, ExitStatus};
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
    use std::thread;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    use urn_engine::{EngineConfig, Event, Session, Url, ViewEvent, Viewport, start_offscreen};

    const FILE: &str = "URN_GATE_SYNTHETIC_FILE";
    const SOCKET: &str = "URN_GATE_SYNTHETIC_SOCKET";

    pub fn entry() {
        let args: Vec<_> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("--content-process") => {
                assert_eq!(args.len(), 2);
                assert_confinement();
                urn_engine::run_content_process(args[1].clone());
            }
            Some("--gate-child-positive") => {}
            Some("--gate-host") => fixture(),
            Some("--list") => println!("actual_renderer_confinement: test"),
            Some("--ignored") => {}
            _ => supervise(),
        }
    }

    fn assert_confinement() {
        let file = std::env::var_os(FILE).expect("explicit synthetic file fixture");
        let address: SocketAddr = std::env::var(SOCKET).expect("synthetic socket fixture")
            .parse().expect("fixture loopback address");
        assert!(address.ip().is_loopback());
        // Access must be denied by the OS, not simply fail because the file
        // disappeared, the listener closed, or the fixture provided a bad path.
        let file_error = std::fs::read(file).expect_err("FAIL: renderer read host-only synthetic file");
        assert_eq!(file_error.kind(), std::io::ErrorKind::PermissionDenied,
                   "Expected OS filesystem denial, got {file_error}");
        // The child has no inherited stderr. Distinct failure exits are observed
        // by the launcher even when the bootstrap watchdog aborts the host.
        match TcpStream::connect_timeout(&address, Duration::from_secs(2)) {
            Ok(_) => std::process::exit(40),
            Err(error) if error.raw_os_error() == Some(10013) => {}
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => std::process::exit(43),
            Err(_) => std::process::exit(44),
        }
        assert!(Command::new(std::env::current_exe().unwrap())
            .arg("--gate-child-positive").status().is_err(),
            "FAIL: renderer created a descendant process");
        println!("URN_RENDERER_OS_DENIALS=PASS");
        // A passing child proceeds to the real Servo bootstrap. The host also
        // requires successful page execution and pixels, preventing a fake
        // pass caused by prohibiting all renderer startup.
    }

    fn supervise() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let directory = std::env::temp_dir().join(format!("urn-renderer-gate-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();
        let file = directory.join("host-only.txt");
        std::fs::write(&file, b"synthetic fixture, no real data").unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("--gate-host")
            .env("URN_RENDERER_APPCONTAINER", "1")
            .env(FILE, &file)
            .env(SOCKET, address.to_string())
            .spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(120);
        let status: Option<ExitStatus> = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        drop(listener);
        let _ = std::fs::remove_dir_all(directory);
        assert!(status.is_some_and(|status| status.success()),
            "Actual renderer confinement gate failed or timed out. Job supervision alone is insufficient.");
    }

    fn fixture() {
        let file = std::env::var_os(FILE).unwrap();
        assert_eq!(std::fs::read(file).unwrap(), b"synthetic fixture, no real data");
        let address: SocketAddr = std::env::var(SOCKET).unwrap().parse().unwrap();
        assert!(TcpStream::connect_timeout(&address, Duration::from_secs(2)).is_ok(),
            "Positive host-only network control failed");
        assert!(Command::new(std::env::current_exe().unwrap())
            .arg("--gate-child-positive").status().unwrap().success());
        println!("Host filesystem, network, and process positive controls passed.");

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let worker = thread::spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                        stream.set_write_timeout(Some(Duration::from_secs(2))).unwrap();
                        let mut request = Vec::new();
                        let mut buffer = [0u8; 1024];
                        while request.len() < 16_384 {
                            match stream.read(&mut buffer) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => {
                                    request.extend_from_slice(&buffer[..n]);
                                    if request.windows(4).any(|window| window == b"\r\n\r\n") {
                                        break;
                                    }
                                }
                            }
                        }
                        let body = r#"<!doctype html><title>pending</title><style>html,body{margin:0;background:rgb(33,170,121);}</style><script>document.title='URN confined '+(6*7);</script>"#;
                        let _ = write!(stream,
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(), body);
                        let _ = stream.flush();
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock =>
                        thread::sleep(Duration::from_millis(5)),
                    Err(error) => panic!("Fixture accept: {error}"),
                }
            }
        });

        let viewport = Viewport::new(320, 240, 1.0).unwrap();
        let mut session = start_offscreen(EngineConfig {
            experimental_multiprocess: true,
            ..Default::default()
        }, viewport).unwrap();
        assert!(session.capabilities().renderer_out_of_process);
        let id = session.create_view(viewport).unwrap();
        session.show(Some(id)).unwrap();
        session.navigate(id, &url).unwrap();

        let until = Instant::now() + Duration::from_secs(45);
        let mut ready = false;
        while !ready && Instant::now() < until {
            for event in session.poll() {
                match event {
                    Event::BackendError(error) => panic!("Backend error: {error}"),
                    Event::View { event: ViewEvent::Crashed, .. } => panic!("Renderer gate child crashed"),
                    Event::View { id: owner, event: ViewEvent::TitleChanged(Some(title)) }
                        if owner == id && title == "URN confined 42" => ready = true,
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(ready, "Real renderer did not execute fixture JavaScript");
        session.request_screenshot(id).unwrap();
        let until = Instant::now() + Duration::from_secs(20);
        let mut painted = false;
        while !painted && Instant::now() < until {
            for event in session.poll() {
                match event {
                    Event::BackendError(error) => panic!("Backend error: {error}"),
                    Event::View { event: ViewEvent::Crashed, .. } => panic!("Renderer gate child crashed"),
                    Event::View { id: owner, event: ViewEvent::Screenshot(result) } if owner == id => {
                        let image = result.unwrap();
                        assert_eq!((image.width, image.height), (320, 240));
                        let center = (120 * 320 + 160) * 4;
                        assert_eq!(&image.rgba[center..center + 4], &[33, 170, 121, 255]);
                        painted = true;
                    }
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(painted, "Confined renderer did not paint expected pixels");
        // Do not confuse a behavioral test with complete security certification.
        // Capabilities must not advertise isolation until the integration is reviewed.
        session.destroy_view(id).unwrap();
        session.shutdown();
        stop.store(true, Ordering::Relaxed);
        worker.join().unwrap();
        println!("PASS: actual renderer synthetic file/network/process restrictions plus real JavaScript/pixels.");
    }
}
