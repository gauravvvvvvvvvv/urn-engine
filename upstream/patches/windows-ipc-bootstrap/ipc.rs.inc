
    /// Windows-only one-shot connection check using the kernel-reported client PID.
    /// This check precedes the first message receive and deserialization.
    #[cfg(all(target_os = "windows", not(feature = "force-inprocess")))]
    pub fn accept_from_pid(self, expected_pid: u32) -> Result<(IpcReceiver<T>, T), IpcError> {
        let (os_receiver, ipc_message) = self.os_server.accept_from_pid(expected_pid)?;
        Ok((
            IpcReceiver {
                os_receiver,
                phantom: PhantomData,
            },
            ipc_message.to()?,
        ))
    }
