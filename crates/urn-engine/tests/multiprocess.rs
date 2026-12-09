// SPDX-License-Identifier: MPL-2.0
// Child entry point adapted from Servo v0.8.0 components/servo/tests/multiprocess.rs.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--job-probe-child") {
        return;
    }
    if args.first().map(String::as_str) == Some("--content-process") {
        let attempt = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--job-probe-child")
            .status();
        assert!(
            attempt.is_err(),
            "content child could launch another process"
        );
        assert_eq!(args.len(), 2, "invalid Servo content bootstrap");
        urn_engine::run_content_process(args[1].clone());
        return;
    }
    if args.iter().any(|arg| arg == "--list") {
        println!("content_process_loads_script_and_paints: test");
        return;
    }
    if args.iter().any(|arg| arg == "--ignored") {
        return;
    }
    windows::content_process_loads_script_and_paints();
}

#[cfg(windows)]
mod windows {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::process::Command;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::thread;
    use std::time::{Duration, Instant};
    use urn_engine::{EngineConfig, Event, Session, Url, ViewEvent, Viewport, start_offscreen};

    fn content_children() -> Vec<u32> {
        // The inventory helper itself contains the pattern in its command line.
        // Match the actual test executable as well as the parent and child flag.
        let executable = std::env::current_exe().expect("current test executable");
        let executable = executable.to_str().expect("Unicode test executable");
        let script = format!(
            "$ErrorActionPreference='Stop'; Get-CimInstance Win32_Process -Filter 'ParentProcessId = {}' | Where-Object {{ $_.ProcessId -ne $PID -and $_.ExecutablePath -eq '{}' -and $_.CommandLine -match '\\s--content-process\\s' }} | ForEach-Object {{ $_.ProcessId }}",
            std::process::id(),
            executable.replace('\'', "''")
        );
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .expect("query Windows child processes");
        assert!(output.status.success(), "child process inventory failed");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.trim().parse::<u32>().ok())
            .collect()
    }

    pub fn content_process_loads_script_and_paints() {
        // The same executable is launchable by the unsandboxed host.
        assert!(
            Command::new(std::env::current_exe().unwrap())
                .arg("--job-probe-child")
                .status()
                .unwrap()
                .success()
        );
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
                        stream
                            .set_read_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        stream
                            .set_write_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        let mut reader = BufReader::new(&stream);
                        let mut line = String::new();
                        loop {
                            line.clear();
                            match reader.read_line(&mut line) {
                                Ok(0) | Err(_) => break,
                                Ok(_) if line == "\r\n" || line == "\n" => break,
                                _ => {}
                            }
                        }
                        let body = r#"<!doctype html><title>pending</title><style>html,body{margin:0;background:rgb(33,170,121);}</style><script>document.title = 'multiprocess-js-' + (6*7);</script>"#;
                        let _ = write!(
                            stream,
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.flush();
                        let _ = stream.shutdown(std::net::Shutdown::Write);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("fixture accept: {error}"),
                }
            }
        });

        assert!(
            content_children().is_empty(),
            "inventory must not count its own helper"
        );
        let viewport = Viewport::new(320, 240, 1.0).unwrap();
        let mut session = start_offscreen(
            EngineConfig {
                experimental_multiprocess: true,
                ..Default::default()
            },
            viewport,
        )
        .unwrap();
        assert!(session.capabilities().renderer_out_of_process);
        assert!(!session.capabilities().renderer_isolated);
        let id = session.create_view(viewport).unwrap();
        session.show(Some(id)).unwrap();
        session.focus(id, true).unwrap();
        session.navigate(id, &url).unwrap();
        let deadline = Instant::now() + Duration::from_secs(45);
        let mut script_ready = false;
        while Instant::now() < deadline && !script_ready {
            for event in session.poll() {
                match event {
                    Event::BackendError(error) => panic!("backend error: {error}"),
                    Event::View {
                        event: ViewEvent::Crashed,
                        ..
                    } => panic!("content process crashed"),
                    Event::View {
                        id: owner,
                        event: ViewEvent::TitleChanged(Some(title)),
                    } if owner == id && title == "multiprocess-js-42" => script_ready = true,
                    _ => {}
                }
            }
            if !script_ready {
                thread::sleep(Duration::from_millis(5));
            }
        }
        assert!(
            script_ready,
            "content process did not execute fixture JavaScript"
        );
        let children = content_children();
        assert!(
            !children.is_empty(),
            "no actual Servo content child was observed"
        );
        println!(
            "Host PID {}; content child PIDs {:?}",
            std::process::id(),
            children
        );

        session.request_screenshot(id).unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut painted = false;
        while Instant::now() < deadline && !painted {
            for event in session.poll() {
                match event {
                    Event::BackendError(error) => panic!("backend error: {error}"),
                    Event::View {
                        event: ViewEvent::Crashed,
                        ..
                    } => panic!("content process crashed"),
                    Event::View {
                        id: owner,
                        event: ViewEvent::Screenshot(result),
                    } if owner == id => {
                        let image = result.unwrap();
                        assert_eq!((image.width, image.height), (320, 240));
                        let i = (120 * 320 + 160) * 4;
                        assert_eq!(&image.rgba[i..i + 4], &[33, 170, 121, 255]);
                        painted = true;
                    }
                    _ => {}
                }
            }
            if !painted {
                thread::sleep(Duration::from_millis(5));
            }
        }
        assert!(painted, "content process did not paint fixture");
        session.destroy_view(id).unwrap();
        session.shutdown();
        stop.store(true, Ordering::Relaxed);
        worker.join().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let remaining = content_children();
            if remaining.is_empty() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "content children leaked after shutdown: {remaining:?}"
            );
            thread::sleep(Duration::from_millis(100));
        }
        println!(
            "content_process_loads_script_and_paints: passed (job-supervised; token unsandboxed)"
        );
    }
}
