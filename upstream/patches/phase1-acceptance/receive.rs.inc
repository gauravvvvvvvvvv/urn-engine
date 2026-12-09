            if let Some(oob) = message.oob_data()? {
                // Adopt ALL local duplicates before any fallible validation.
                // Do not close the original, untrusted wire handle numbers.
                let pipes: Vec<_> = oob.channel_handles.into_iter()
                    .map(|raw| WinHandle::new(HANDLE(raw as _))).collect();
                let sections: Vec<_> = oob.shmem_handles.into_iter()
                    .map(|(raw, size)| (WinHandle::new(HANDLE(raw as _)), size as usize))
                    .collect();
                let large = oob.big_data_receiver_handle.map(|(raw, size)|
                    (WinHandle::new(HANDLE(raw as _)), size as usize));

                for pipe in &pipes {
                    validate_pipe(pipe)?;
                }
                if let Some((pipe, _)) = &large {
                    validate_pipe(pipe)?;
                }
                // Map exactly the claimed extent, not the whole underlying
                // section followed by a possibly out-of-bounds Rust slice.
                for (handle, size) in sections {
                    shmems.push(OsIpcSharedMemory::from_handle(handle, size)?);
                }
                if let Some((handle, size)) = large {
                    let receiver = OsIpcReceiver::from_handle(handle);
                    big_data = Some(receiver.recv_raw(size)?);
                }
                // Only construct opaque channel objects after validation.
                channels.extend(pipes.into_iter().map(OsOpaqueIpcChannel::new));
            }

