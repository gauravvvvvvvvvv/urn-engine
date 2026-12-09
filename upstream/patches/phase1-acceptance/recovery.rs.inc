    fn recover_handles(&mut self) -> Result<(), WinError> {
        let current_process = unsafe { GetCurrentProcess() };
        let target_process = process_handle_for_pid(self.target_process_id)?;
        let duplicate = |raw: isize| -> Result<WinHandle, WinError> {
            let mut local = INVALID_HANDLE_VALUE;
            unsafe {
                DuplicateHandle(
                    target_process.as_raw(), HANDLE(raw as _), current_process,
                    &mut local, 0, false, DUPLICATE_SAME_ACCESS,
                )?;
            }
            Ok(WinHandle::new(local))
        };
        // Do not publish any raw duplicates until every duplication succeeds.
        // On an error, the temporary owned handles close automatically.
        let channels = self.channel_handles.iter().copied().map(duplicate)
            .collect::<Result<Vec<_>, _>>()?;
        let sections = self.shmem_handles.iter().map(|(raw, _)| duplicate(*raw))
            .collect::<Result<Vec<_>, _>>()?;
        let big = self.big_data_receiver_handle.map(|(raw, _)| duplicate(raw)).transpose()?;
        for (wire, mut owned) in self.channel_handles.iter_mut().zip(channels) {
            *wire = owned.take_raw().0 as isize;
        }
        for ((wire, _), mut owned) in self.shmem_handles.iter_mut().zip(sections) {
            *wire = owned.take_raw().0 as isize;
        }
        if let (Some((wire, _)), Some(mut owned)) = (&mut self.big_data_receiver_handle, big) {
            *wire = owned.take_raw().0 as isize;
        }
        Ok(())
    }
