// SPDX-License-Identifier: MPL-2.0
//! Test actual cookie and Web Storage persistence in distinct host processes.
//! The same loopback origin remains alive for the entire test.

#[cfg(not(windows))]
fn main() {
    eprintln!("Persistent profile acceptance requires Windows x64.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    windows::entry();
}

#[cfg(windows)]
mod windows {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::thread;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    use urn_engine::{
        EngineConfig, EngineError, Event, Session, Url, ViewEvent, Viewport, start_offscreen,
    };

    pub fn entry() {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        match args.first().and_then(|arg| arg.to_str()) {
            Some("--content-process") => {
                assert_eq!(args.len(), 2);
                urn_engine::run_content_process(args[1].to_str().unwrap().to_owned());
            }
            Some("--profile-host") => {
                assert_eq!(args.len(), 5);
                let profile = if args[2] == "-" {
                    None
                } else {
                    Some(PathBuf::from(&args[2]))
                };
                host(
                    Url::parse(args[1].to_str().unwrap()).unwrap(),
                    profile,
                    args[3].to_str().unwrap(),
                    args[4] == "zoom",
                );
            }
            Some("--list") => println!("cross_process_profile_persistence: test"),
            Some("--ignored") => {}
            _ => supervise(),
        }
    }

    struct TemporaryDirectory(PathBuf);
    impl Drop for TemporaryDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn run_host(base: &str, mode: &str, profile: Option<&Path>, expected: &str, zoom: bool) {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .arg("--profile-host")
            .arg(format!("{base}/{mode}"))
            .arg(profile.unwrap_or_else(|| Path::new("-")))
            .arg(expected)
            .arg(if zoom { "zoom" } else { "no-zoom" });
        let mut child = command.spawn().unwrap();
        let end = Instant::now() + Duration::from_secs(90);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    assert!(status.success(), "Profile host failed for {mode}: {status}");
                    return;
                }
                Ok(None) if Instant::now() < end => thread::sleep(Duration::from_millis(50)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("Profile host timed out for {mode}");
                }
            }
        }
    }

    fn supervise() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = TemporaryDirectory(
            std::env::temp_dir().join(format!("urn-profile-gate-{}-{nonce}", std::process::id())),
        );
        std::fs::create_dir(&root.0).unwrap();
        let a = root.0.join("a");
        let b = root.0.join("b");
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let worker = thread::spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        stream
                            .set_read_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        stream
                            .set_write_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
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
                        let first = String::from_utf8_lossy(&request);
                        let write_mode = first.starts_with("GET /write ");
                        let extra = if write_mode {
                            "Set-Cookie: urn_gate=A; Max-Age=3600; Path=/; SameSite=Lax\r\n"
                        } else {
                            ""
                        };
                        let setup = if write_mode {
                            "localStorage.setItem('urn_gate','A');"
                        } else {
                            ""
                        };
                        let idb_write = if write_mode { "true" } else { "false" };
                        let body = format!(
                            r#"<!doctype html><title>pending</title><style>html,body{{margin:0;background:rgb(10,20,30)}}#box{{width:40px;height:40px;background:rgb(33,170,121)}}</style><div id=box></div>
<script>
{setup}
const request = r => new Promise((resolve,reject)=>{{r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(Error('request failed'));}});
async function probe() {{
  const open=indexedDB.open('urn-profile-gate',1);
  open.onupgradeneeded=()=>open.result.createObjectStore('records');
  const db=await request(open);
  try {{
    if ({idb_write}) {{
      const tx=db.transaction('records','readwrite');
      const done=new Promise((resolve,reject)=>{{tx.oncomplete=resolve;tx.onabort=()=>reject(Error('transaction aborted'));}});
      tx.objectStore('records').put('A','marker');
      await done;
    }}
    return (await request(db.transaction('records').objectStore('records').get('marker')))||'missing';
  }} finally {{ db.close(); }}
}}
probe().then(value=>{{document.title='URN profile '+(localStorage.getItem('urn_gate')||'missing')+'|'+(document.cookie.split('; ').includes('urn_gate=A')?'A':'missing')+'|'+value;}},()=>{{document.title='URN profile IDB-error';}});
</script>"#
                        );
                        let _ = write!(
                            stream,
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.flush();
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5))
                    }
                    Err(error) => panic!("fixture accept: {error}"),
                }
            }
        });

        run_host(&base, "write", Some(&a), "URN profile A|A|A", true);
        run_host(&base, "read", Some(&a), "URN profile A|A|A", false);
        run_host(
            &base,
            "read",
            Some(&b),
            "URN profile missing|missing|missing",
            false,
        );
        run_host(&base, "write", None, "URN profile A|A|A", false);
        run_host(
            &base,
            "read",
            None,
            "URN profile missing|missing|missing",
            false,
        );
        stop.store(true, Ordering::Relaxed);
        worker.join().unwrap();
        println!(
            "PASS: cookie, localStorage and IndexedDB persistence across host restarts, distinct profile isolation, and temporary-storage reset."
        );
    }

    fn host(url: Url, profile: Option<PathBuf>, expected: &str, zoom: bool) {
        let viewport = Viewport::new(320, 240, 1.0).unwrap();
        let mut session = start_offscreen(
            EngineConfig {
                persistent_profile: profile,
                experimental_multiprocess: true,
                ..Default::default()
            },
            viewport,
        )
        .unwrap();
        let id = session.create_view(viewport).unwrap();
        session.show(Some(id)).unwrap();
        session.navigate(id, &url).unwrap();

        let end = Instant::now() + Duration::from_secs(45);
        let mut observed = None;
        while Instant::now() < end && observed.is_none() {
            for event in session.poll() {
                match event {
                    Event::BackendError(error) => panic!("Backend error: {error}"),
                    Event::View {
                        event: ViewEvent::Crashed,
                        ..
                    } => panic!("Renderer crashed"),
                    Event::View {
                        id: owner,
                        event: ViewEvent::TitleChanged(Some(title)),
                    } if owner == id && title.starts_with("URN profile ") => observed = Some(title),
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            observed.as_deref(),
            Some(expected),
            "Profile state mismatch"
        );

        if zoom {
            assert_eq!(
                session.set_page_zoom(id, f32::NAN),
                Err(EngineError::InvalidInput)
            );
            assert_eq!(
                session.set_page_zoom(id, 0.0),
                Err(EngineError::InvalidInput)
            );
            verify_pixel(&mut session, id, [10, 20, 30, 255]);
            session.set_page_zoom(id, 2.0).unwrap();
            verify_pixel(&mut session, id, [33, 170, 121, 255]);
            session.set_page_zoom(id, 1.0).unwrap();
            verify_pixel(&mut session, id, [10, 20, 30, 255]);
            println!("PASS: actual layout zoom changed expected pixels and reset.");
        }

        session.destroy_view(id).unwrap();
        session.shutdown();
    }

    fn verify_pixel(session: &mut impl Session, id: urn_engine::ViewId, expected: [u8; 4]) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            session.request_screenshot(id).unwrap();
            let screenshot_deadline = (Instant::now() + Duration::from_secs(3)).min(deadline);
            let mut received = false;
            while !received && Instant::now() < screenshot_deadline {
                for event in session.poll() {
                    match event {
                        Event::BackendError(error) => panic!("Backend error: {error}"),
                        Event::View {
                            event: ViewEvent::Crashed,
                            ..
                        } => panic!("Renderer crashed"),
                        Event::View {
                            id: owner,
                            event: ViewEvent::Screenshot(result),
                        } if owner == id => {
                            let image = result.unwrap();
                            assert_eq!((image.width, image.height), (320, 240));
                            let offset = (20 * 320 + 55) * 4;
                            if image.rgba[offset..offset + 4] == expected {
                                return;
                            }
                            received = true;
                        }
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(5));
            }
            assert!(received, "Screenshot did not complete");
        }
        panic!("Expected zoom pixel did not appear: {expected:?}");
    }
}
