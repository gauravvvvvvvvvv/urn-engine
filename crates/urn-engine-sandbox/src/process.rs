// SPDX-License-Identifier: MPL-2.0
//! Windows content process supervision. This is not a token sandbox.
use std::ffi::OsStr;
use std::io;
use std::mem::size_of_val;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::null;
use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Threading::*;

fn ok(value: i32) -> io::Result<()> {
    if value != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(Some(0)).collect()
}

pub fn single_process_job() -> io::Result<OwnedHandle> {
    // SAFETY: The unnamed job is independent and the handle is transferred once.
    let job = unsafe { CreateJobObjectW(null(), null()) };
    if job.is_null() {
        return Err(io::Error::last_os_error());
    }
    let job = unsafe { OwnedHandle::from_raw_handle(job) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    // SAFETY: Limits have the layout and length required by this information class.
    ok(unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of_val(&limits) as u32,
        )
    })?;
    Ok(job)
}

/// The host owns both handles for the lifetime of a real content process.
/// Dropping the job handle kills any remaining process in the job.
pub struct ContentProcess {
    job: OwnedHandle,
    process: OwnedHandle,
    pid: u32,
}

impl ContentProcess {
    pub fn spawn(executable: &Path, token: &str) -> io::Result<Self> {
        // ipc-channel v0.23 uses UUIDs as its Windows bootstrap names.
        if token.is_empty() || !token.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid IPC bootstrap name",
            ));
        }
        let job = single_process_job()?;
        let app = wide(executable.as_os_str());
        let mut command = Vec::new();
        command.push(b'"' as u16);
        command.extend(executable.as_os_str().encode_wide());
        command.extend(OsStr::new("\" --content-process ").encode_wide());
        command.extend(wide(OsStr::new(token)));
        // Opt-in process-level hardening. No fallback if the requested
        // mitigation policy cannot be installed and queried by the host.
        let hardening = crate::mitigations::requested()?;
        let mut attributes = hardening.then(crate::mitigations::Attributes::new).transpose()?;
        let mut startup = STARTUPINFOEXW::default();
        let mut flags = CREATE_SUSPENDED | CREATE_NO_WINDOW;
        if let Some(attributes) = attributes.as_mut() {
            startup.StartupInfo.cb = size_of_val(&startup) as u32;
            startup.lpAttributeList = attributes.ptr();
            flags |= EXTENDED_STARTUPINFO_PRESENT;
        } else {
            startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        }
        let mut info = PROCESS_INFORMATION::default();
        // SAFETY: All Win32 structures and NUL-terminated strings remain valid.
        // No handles are inherited. The primary thread cannot execute until
        // the parent has assigned and verified its job.
        ok(unsafe {
            CreateProcessW(
                app.as_ptr(),
                command.as_mut_ptr(),
                null(),
                null(),
                0,
                flags,
                null(),
                null(),
                &startup.StartupInfo,
                &mut info,
            )
        })?;
        // SAFETY: Successful CreateProcessW transfers these two unique handles.
        let process = unsafe { OwnedHandle::from_raw_handle(info.hProcess) };
        let thread = unsafe { OwnedHandle::from_raw_handle(info.hThread) };
        let result = (|| -> io::Result<()> {
            // SAFETY: The process is suspended and all handles are owned here.
            unsafe {
                ok(AssignProcessToJobObject(
                    job.as_raw_handle(),
                    process.as_raw_handle(),
                ))?;
                let mut member = 0;
                ok(IsProcessInJob(
                    process.as_raw_handle(),
                    job.as_raw_handle(),
                    &mut member,
                ))?;
                if member == 0 {
                    return Err(io::Error::other("content process is not in its job"));
                }
                if hardening {
                    crate::mitigations::verify(process.as_raw_handle())?;
                    eprintln!("URN renderer process mitigation policy verified before resume");
                }
                if ResumeThread(thread.as_raw_handle()) != 1 {
                    return Err(io::Error::other("failed to resume content process"));
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            // SAFETY: Even if job assignment failed, the child must not survive.
            unsafe {
                TerminateProcess(process.as_raw_handle(), 1);
                WaitForSingleObject(process.as_raw_handle(), 5_000);
            }
            return Err(error);
        }
        Ok(Self {
            job,
            process,
            pid: info.dwProcessId,
        })
    }

    /// Broker retains a reference to this exact launched process object,
    /// never opens a process using a PID supplied by content.
    pub(crate) fn broker_process_handle(&self) -> io::Result<OwnedHandle> {
        use windows_sys::Win32::Foundation::DuplicateHandle;
        let mut result = std::ptr::null_mut();
        let current = unsafe { GetCurrentProcess() };
        // SYNCHRONIZE (0x00100000) permits liveness checks; PROCESS_DUP_HANDLE
        // is held only by the trusted broker, never transferred to a child.
        ok(unsafe { DuplicateHandle(current, self.process.as_raw_handle(), current,
            &mut result, PROCESS_DUP_HANDLE | 0x0010_0000, 0, 0) })?;
        Ok(unsafe { OwnedHandle::from_raw_handle(result) })
    }

    pub fn id(&self) -> u32 {
        self.pid
    }

    /// Wait for normal exit, then terminate the entire job if needed.
    pub fn wait(&self) -> io::Result<()> {
        // SAFETY: Both handles are owned and live throughout the calls.
        unsafe {
            match WaitForSingleObject(self.process.as_raw_handle(), 5_000) {
                WAIT_OBJECT_0 => Ok(()),
                WAIT_TIMEOUT => {
                    ok(TerminateJobObject(self.job.as_raw_handle(), 124))?;
                    if WaitForSingleObject(self.process.as_raw_handle(), 5_000) == WAIT_OBJECT_0 {
                        Ok(())
                    } else {
                        Err(io::Error::other("content process did not terminate"))
                    }
                }
                _ => Err(io::Error::last_os_error()),
            }
        }
    }
}
