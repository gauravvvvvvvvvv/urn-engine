// SPDX-License-Identifier: MPL-2.0
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use ipc_channel::ipc::{self, IpcOneShotServer, IpcSender};
    use std::io::Read;
    use std::os::windows::io::AsHandle;
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--registry-peer") {
        assert_eq!(args.len(), 2);
        let sender = IpcSender::<IpcSender<Vec<u8>>>::connect(args[1].clone()).unwrap();
        let (tx, rx) = ipc::channel::<Vec<u8>>().unwrap();
        sender.send(tx).unwrap();
        assert_eq!(rx.recv().unwrap(), vec![37u8; 128 * 1024]);
        let mut end = [0u8; 1];
        assert_eq!(std::io::stdin().read(&mut end).unwrap(), 0);
        return;
    }
    if args.iter().any(|arg| arg == "--list") {
        println!("registered_process_handle_lifetime: test");
        return;
    }
    if args.iter().any(|arg| arg == "--ignored") {
        return;
    }
    let (finished, wait) = mpsc::channel::<()>();
    thread::spawn(move || {
        if matches!(wait.recv_timeout(Duration::from_secs(45)),
                    Err(mpsc::RecvTimeoutError::Timeout)) {
            eprintln!("IPC registry test timed out");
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
    ipc::enable_registered_processes_only();
    // Strict mode must not break same-process transfers.
    let (outer_tx, outer_rx) = ipc::channel::<IpcSender<u32>>().unwrap();
    let (inner_tx, inner_rx) = ipc::channel::<u32>().unwrap();
    outer_tx.send(inner_tx).unwrap();
    outer_rx.recv().unwrap().send(7).unwrap();
    assert_eq!(inner_rx.recv().unwrap(), 7);
    println!("registered_process_policy_local_channel: passed");
    let (server, token) = IpcOneShotServer::<IpcSender<Vec<u8>>>::new().unwrap();
    let mut child = Guard(Command::new(std::env::current_exe().unwrap())
        .args(["--registry-peer", &token])
        .stdin(Stdio::piped())
        .spawn().unwrap());
    let (_receiver, sender) = server.accept_from_pid(child.0.id()).unwrap();
    // Large payloads require transfer of a pipe handle to the peer; a scalar
    // message would not exercise OpenProcess or the process registry.
    let payload = vec![37u8; 128 * 1024];
    assert!(sender.send(payload.clone()).is_err(), "unknown peer process accepted");
    println!("unregistered_peer_handle_transfer_rejected: passed");
    let registration = ipc::register_process_handle(child.0.as_handle()).unwrap();
    assert!(ipc::register_process_handle(child.0.as_handle()).is_err(),
        "duplicate registration accepted");
    sender.send(payload.clone()).unwrap();
    println!("registered_peer_large_payload_transfer: passed");
    drop(registration);
    assert!(sender.send(payload).is_err(), "removed peer registration still accepted");
    println!("revoked_peer_handle_transfer_rejected: passed");
    drop(child.0.stdin.take());
    assert!(child.0.wait().unwrap().success(), "peer failed to receive payload");
    let _ = finished.send(());
}
