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
    if args.first().map(String::as_str) == Some("--host-death-fixture") {
        windows::content_process_loads_script_and_paints(true);
        return;
    }
    windows::content_process_loads_script_and_paints(false);
    windows::host_death_reaps_content();
}

#[cfg(windows)]
mod windows {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::process::{Child, Command, Stdio};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::thread;
    use std::time::{Duration, Instant};
    use urn_engine::{EngineConfig, Event, Session, Url, ViewEvent, Viewport, start_offscreen};

    fn content_children(parent_pid: u32) -> Vec<u32> {
        // The inventory helper itself contains the pattern in its command line.
        // Match the actual test executable as well as the parent and child flag.
        let executable = std::env::current_exe().expect("current test executable");
        let executable = executable.to_str().expect("Unicode test executable");
        let script = format!(
            "$ErrorActionPreference='Stop'; Get-CimInstance Win32_Process -Filter 'ParentProcessId = {}' | Where-Object {{ $_.ProcessId -ne $PID -and $_.ExecutablePath -eq '{}' -and $_.CommandLine -match '\\s--content-process\\s' }} | ForEach-Object {{ $_.ProcessId }}",
            parent_pid,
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

    pub fn content_process_loads_script_and_paints(abrupt_host: bool) {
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
            content_children(std::process::id()).is_empty(),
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
        let children = content_children(std::process::id());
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
        report_memory(&children);
        if abrupt_host {
            // Ready only after JavaScript, pixels and real content PIDs are verified.
            // The outer harness terminates this process without calling shutdown.
            println!("URN_HOST_DEATH_READY");
            std::io::stdout().flush().unwrap();
            loop {
                thread::park();
            }
        }
        session.destroy_view(id).unwrap();
        session.shutdown();
        stop.store(true, Ordering::Relaxed);
        worker.join().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let remaining = content_children(std::process::id());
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

    // Only test-time observation: Windows Get-Process returns working set and
    // private bytes for the live browser and content processes. These are not
    // additive unique physical memory figures and are not a single-process comparison.
    fn report_memory(children: &[u32]) {
        let pids = std::iter::once(std::process::id())
            .chain(children.iter().copied())
            .map(|pid| pid.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let script = format!(
            "$ErrorActionPreference='Stop'; Get-Process -Id {} | Select-Object Id,WorkingSet64,PrivateMemorySize64 | ConvertTo-Csv -NoTypeInformation",
            pids
        );
        let result = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output();
        match result {
            Ok(output) if output.status.success() => {
                println!(
                    "Memory snapshot (bytes):\n{}",
                    String::from_utf8_lossy(&output.stdout)
                );
            }
            _ => eprintln!("Memory snapshot unavailable; not a security assertion"),
        }
    }

    struct HostGuard(Child);

    impl Drop for HostGuard {
        fn drop(&mut self) {
            // Also reap the fixture host if an assertion or readiness timeout fails.
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    pub fn host_death_reaps_content() {
        let child = Command::new(std::env::current_exe().unwrap())
            .arg("--host-death-fixture")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start isolated browser host for abrupt termination test");
        let mut host = HostGuard(child);
        let parent_pid = host.0.id();
        let stdout = host.0.stdout.take().unwrap();
        let (ready, observed) = std::sync::mpsc::channel();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                println!("host-death fixture: {line}");
                if line == "URN_HOST_DEATH_READY" {
                    let _ = ready.send(());
                }
            }
        });
        observed
            .recv_timeout(Duration::from_secs(90))
            .expect("browser host did not reach verified ready state");
        let before = content_children(parent_pid);
        assert!(
            !before.is_empty(),
            "no live content processes before host death"
        );
        host.0
            .kill()
            .expect("terminate only the isolated fixture host");
        let status = host.0.wait().expect("reap terminated host");
        assert!(
            !status.success(),
            "fixture host unexpectedly exited successfully"
        );
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let remaining = content_children(parent_pid);
            if remaining.is_empty() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "content processes survived abrupt host death: {remaining:?}"
            );
            thread::sleep(Duration::from_millis(100));
        }
        reader.join().expect("fixture output reader");
        println!("host_death_reaps_content: passed; host {parent_pid}, children {before:?}");
    }
}
