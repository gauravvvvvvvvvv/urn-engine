
    /// Accept only the expected local client process, before reading its message.
    /// The caller must retain the launched process handle to bind its PID to
    /// that lifetime. This does not authenticate subsequent transferred handles.
    pub fn accept_from_pid(self, expected_pid: u32) -> Result<(OsIpcReceiver, IpcMessage), WinIpcError> {
        let receiver = self.receiver;
        receiver.accept()?;
        let mut observed_pid = 0;
        {
            let reader = receiver.reader.borrow();
            // SAFETY: the receiver owns a live connected named-pipe handle.
            unsafe {
                GetNamedPipeClientProcessId(reader.handle.as_raw(), &mut observed_pid)?;
            }
        }
        if expected_pid == 0 || observed_pid != expected_pid {
            return Err(WinError::new(ERROR_ACCESS_DENIED.to_hresult(),
                "IPC bootstrap client PID mismatch").into());
        }
        let ipc_message = receiver.recv()?;
        Ok((receiver, ipc_message))
    }
