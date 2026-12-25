// SPDX-License-Identifier: MPL-2.0
//! Exercise the renderer launcher without Servo. This cannot satisfy the renderer gate.
#[cfg(not(windows))]
fn main() {
    panic!("Requires Windows");
}

#[cfg(windows)]
fn main() {
    use std::net::{TcpListener, TcpStream};
    use std::process::Command;
    use std::time::Duration;

    use urn_engine_sandbox::process::ContentProcess;
    use windows_sys::Win32::System::Threading::*;
    const FILE: &str = "URN_GATE_SYNTHETIC_FILE";
    const SOCKET: &str = "URN_GATE_SYNTHETIC_SOCKET";
    let exe = std::env::current_exe().unwrap();
    match std::env::args().nth(1).as_deref() {
        Some("--positive") => return,
        Some("--content-process") => {
            if std::env::var_os("URN_PRIVATE_CANARY").is_some() {
                std::process::exit(11);
            }
            if std::fs::read(std::env::var_os(FILE).unwrap())
                .unwrap_err()
                .raw_os_error()
                != Some(5)
            {
                std::process::exit(12);
            }
            let addr = std::env::var(SOCKET)
                .unwrap()
                .parse::<std::net::SocketAddr>()
                .unwrap();
            assert!(addr.ip().is_loopback());
            if Command::new(&exe).arg("--positive").status().is_ok() {
                std::process::exit(14);
            }
            let pid = u32::from_str_radix(&std::env::args().nth(2).unwrap(), 16).unwrap();
            // SAFETY: attempt to open only our test host. The child exits immediately.
            if !unsafe { OpenProcess(PROCESS_DUP_HANDLE, 0, pid) }.is_null()
                || std::io::Error::last_os_error().raw_os_error() != Some(5)
            {
                std::process::exit(15);
            }
            match TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
                Ok(_) => std::process::exit(13),
                Err(e) if e.raw_os_error() == Some(10013) => std::process::exit(42),
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => std::process::exit(43),
                Err(_) => std::process::exit(16),
            }
        }
        Some("--launch") => {
            let child = ContentProcess::spawn(&exe, &format!("{:x}", std::process::id())).unwrap();
            child.wait().unwrap();
            let status = child.exit_code().unwrap().unwrap();
            if status == 43 {
                panic!(
                    "File, environment, descendant and host duplication checks passed, but direct socket timed out instead of WSAEACCES"
                );
            }
            assert_eq!(status, 42, "unexpected restricted child exit {status:#x}");
        }
        None => {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("host-only");
            std::fs::write(&path, b"synthetic").unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), b"synthetic");
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            TcpStream::connect(addr).unwrap();
            assert!(
                Command::new(&exe)
                    .arg("--positive")
                    .status()
                    .unwrap()
                    .success()
            );
            assert!(
                Command::new(&exe)
                    .arg("--launch")
                    .env("URN_RENDERER_APPCONTAINER", "1")
                    .env(FILE, path)
                    .env(SOCKET, addr.to_string())
                    .env("URN_PRIVATE_CANARY", "synthetic")
                    .status()
                    .unwrap()
                    .success()
            );
            println!(
                "PASS: launcher denied file, direct socket, child process and host duplication; environment filtered"
            );
        }
        _ => panic!("invalid arguments"),
    }
}
