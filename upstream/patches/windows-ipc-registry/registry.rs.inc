
// URN: process registrations belong to the trusted launching host. The
// registry contains only local handles with PROCESS_DUP_HANDLE rights.
// This limits which process objects can be opened; it is not a complete
// authorization policy for the individual handles carried by IPC messages.
#[derive(Default)]
struct ProcessRegistry {
    strict: bool,
    processes: std::collections::HashMap<u32, WinHandle>,
}

static PROCESS_REGISTRY: LazyLock<std::sync::Mutex<ProcessRegistry>> =
    LazyLock::new(|| std::sync::Mutex::new(ProcessRegistry::default()));

/// Permanently disable opening unregistered remote process IDs in this process.
/// Call in the trusted browser host before spawning content processes.
pub fn enable_registered_processes_only() {
    PROCESS_REGISTRY.lock().expect("IPC process registry").strict = true;
}

/// Owns a registration until the launched process is reaped.
pub struct WindowsProcessRegistration {
    pid: u32,
}

impl Drop for WindowsProcessRegistration {
    fn drop(&mut self) {
        PROCESS_REGISTRY.lock().expect("IPC process registry")
            .processes.remove(&self.pid);
    }
}

/// Register a process using an actual, already-owned process handle, never a
/// PID supplied by an IPC payload. The retained handle pins the process object.
pub fn register_process_handle(
    handle: std::os::windows::io::BorrowedHandle<'_>,
) -> Result<WindowsProcessRegistration, WinError> {
    use std::os::windows::io::AsRawHandle;
    let source = HANDLE(handle.as_raw_handle() as _);
    // SAFETY: BorrowedHandle guarantees the source remains live for this call.
    let pid = unsafe { GetProcessId(source) };
    if pid == 0 {
        return Err(WinError::from_thread());
    }
    if pid == *CURRENT_PROCESS_ID {
        return Err(WinError::new(ERROR_ACCESS_DENIED.to_hresult(),
            "Cannot register the host as a remote IPC process"));
    }
    let mut state = PROCESS_REGISTRY.lock().expect("IPC process registry");
    if !state.strict || state.processes.contains_key(&pid) {
        return Err(WinError::new(ERROR_ACCESS_DENIED.to_hresult(),
            "IPC process registry is not enabled or the process is already registered"));
    }
    let mut retained = INVALID_HANDLE_VALUE;
    // SAFETY: The source is a live process handle in this process. Request only
    // the right needed by the existing IPC transport, not full process access.
    unsafe {
        let current = GetCurrentProcess();
        DuplicateHandle(current, source, current, &mut retained,
            PROCESS_DUP_HANDLE.0, false, DUPLICATE_HANDLE_OPTIONS(0))?;
    }
    state.processes.insert(pid, WinHandle::new(retained));
    Ok(WindowsProcessRegistration { pid })
}

fn process_handle_for_pid(pid: u32) -> Result<WinHandle, WinError> {
    if pid != *CURRENT_PROCESS_ID {
        let state = PROCESS_REGISTRY.lock().expect("IPC process registry");
        if let Some(handle) = state.processes.get(&pid) {
            // The duplicated local handle remains valid even if registration is
            // concurrently removed after this lookup.
            return dup_handle(handle);
        }
        if state.strict {
            return Err(WinError::new(ERROR_ACCESS_DENIED.to_hresult(),
                "Unregistered remote IPC process"));
        }
        // Serialize legacy opening against policy activation. This path is
        // intentionally unchanged for other ipc-channel users and content
        // processes that have not enabled the trusted host policy.
        return unsafe { OpenProcess(PROCESS_DUP_HANDLE, false, pid) }
            .map(WinHandle::new);
    }
    // Use a real owned self handle, not the -1 process pseudohandle.
    unsafe { OpenProcess(PROCESS_DUP_HANDLE, false, pid) }.map(WinHandle::new)
}
