// URN: Windows receive-side validation. The existing wire format is retained.
// Limits are for controlled development, not a complete security boundary.
const MAX_FRAGMENTED_MESSAGE: usize = 256 * 1024 * 1024;

fn invalid_ipc(message: &str) -> WinError {
    WinError::new(ERROR_INVALID_DATA.to_hresult(), message)
}

fn valid_wire_handle(value: isize) -> bool {
    // Exclude null, INVALID_HANDLE_VALUE and process/thread pseudohandles.
    value > 0
}

fn validate_pipe(handle: &WinHandle) -> Result<(), WinError> {
    // A process, thread, event, section or ordinary file is not an IPC pipe.
    // The kernel checks the actual object behind the duplicated handle.
    unsafe {
        if GetFileType(handle.as_raw()) != FILE_TYPE_PIPE {
            return Err(invalid_ipc("IPC channel attachment is not a pipe"));
        }
        GetNamedPipeInfo(handle.as_raw(), None, None, None, None)?;
    }
    Ok(())
}
