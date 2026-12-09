// SPDX-License-Identifier: MPL-2.0
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use ipc_channel::ipc::{self, IpcOneShotServer, IpcSender};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--peer-fixture") {
        assert_eq!(args.len(), 3);
        let bootstrap = IpcSender::<IpcSender<u32>>::connect(args[1].clone()).unwrap();
        if args[2] == "valid" {
            let (tx, rx) = ipc::channel::<u32>().unwrap();
            bootstrap.send(tx).unwrap();
            println!("READY");
            std::io::stdout().flush().unwrap();
            assert_eq!(rx.recv().unwrap(), 42);
        } else {
            assert_eq!(args[2], "wrong");
            // An unexpected process sends no payload at all. Acceptance must
            // reject it before reading, rather than waiting for a message.
            println!("READY");
            std::io::stdout().flush().unwrap();
            let mut byte = [0u8; 1];
            assert_eq!(std::io::stdin().read(&mut byte).unwrap(), 0);
        }
        drop(bootstrap);
        return;
    }
    if args.iter().any(|arg| arg == "--list") {
        println!("bootstrap_checks_kernel_peer_before_receive: test");
        return;
    }
    if args.iter().any(|arg| arg == "--ignored") {
        return;
    }
    // Bound a regression in accept/receive rather than leave the test hanging.
    let (finished, wait) = mpsc::channel::<()>();
    thread::spawn(move || {
        if matches!(wait.recv_timeout(Duration::from_secs(30)), Err(mpsc::RecvTimeoutError::Timeout)) {
            eprintln!("IPC bootstrap test timed out");
            std::process::exit(124);
        }
    });
    struct Guard(Child);
    impl Drop for Guard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    for valid in [true, false] {
        let (server, token) = IpcOneShotServer::<IpcSender<u32>>::new().unwrap();
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--peer-fixture", &token, if valid { "valid" } else { "wrong" }])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn().unwrap();
        let mut child = Guard(child);
        let stdout = child.0.stdout.take().unwrap();
        let (ready, observed) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let result = BufReader::new(stdout).read_line(&mut line);
            let _ = ready.send(result.map(|_| line));
        });
        assert_eq!(observed.recv_timeout(Duration::from_secs(10)).unwrap().unwrap().trim(), "READY");
        let expected = if valid { child.0.id() } else { std::process::id() };
        let result = server.accept_from_pid(expected);
        if valid {
            let (_receiver, sender) = result.expect("correct process rejected");
            sender.send(42).unwrap();
            println!("authenticated_bootstrap_and_channel_transfer: passed");
        } else {
            assert!(result.is_err(), "unexpected process accepted");
            println!("wrong_process_rejected_before_receive: passed");
        }
        drop(child.0.stdin.take());
        assert!(child.0.wait().unwrap().success(), "peer fixture failed");
    }
    let _ = finished.send(());
}
