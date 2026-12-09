    #[cfg(windows)]
    {
        // The actual renderer, not a probe, is launched under a parent-owned job.
        // No fallback to a normal Command::spawn on launch failure.
        let executable = env::current_exe().expect("Failed to get current executor.");
        let child = urn_engine_sandbox::process::ContentProcess::spawn(&executable, &token)
            .expect("Failed to launch job-supervised Servo content process");

        // ipc-channel's synchronous accept has no timeout. Keep its transport
        // unchanged and abort this experimental host if bootstrap stalls.
        // OS process teardown closes the parent-owned kill-on-close job handles.
        let result = std::thread::scope(|scope| {
            let (done, finished) = std::sync::mpsc::channel::<()>();
            scope.spawn(move || {
                if matches!(
                    finished.recv_timeout(std::time::Duration::from_secs(30)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                ) {
                    log::error!("Servo content bootstrap timed out; aborting host");
                    std::process::abort();
                }
            });
            let result = server.accept().and_then(|(_receiver, sender)| sender.send(content));
            drop(done);
            result
        });
        result?;
        Ok(crate::process_manager::Process::WindowsSupervised(child))
    }