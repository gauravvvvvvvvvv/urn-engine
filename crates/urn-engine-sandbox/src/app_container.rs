// SPDX-License-Identifier: MPL-2.0

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::mem::{size_of, size_of_val};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, GENERIC_EXECUTE, GENERIC_READ, HANDLE, HANDLE_FLAG_INHERIT, LocalFree,
    SetHandleInformation, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Authorization::*;
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile,
};
use windows_sys::Win32::Security::{
    DACL_SECURITY_INFORMATION, FreeSid, GetTokenInformation, PSID, SECURITY_ATTRIBUTES,
    SECURITY_CAPABILITIES, TOKEN_QUERY, TokenIsAppContainer,
};
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::*;
use windows_sys::core::w;

use crate::protocol::Message;

const FIXTURE: &str = "sensitive.txt";

#[derive(Clone, Copy)]
enum Trial {
    Access,
    Malformed,
    Timeout,
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Response(Message),
    ChildExit(u32),
    Terminated,
}

pub fn run() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    match (args.next().as_deref(), args.next()) {
        (Some(mode), None) if mode == "--probe-child" => child(),
        (None, None) => parent(),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid probe arguments",
        )),
    }
}

fn child() -> io::Result<()> {
    if !is_app_container()? || Message::read(io::stdin().lock())? != Message::Probe {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "probe requires an AppContainer and a valid request",
        ));
    }
    let file = std::env::current_exe()?.with_file_name(FIXTURE);
    let result = match File::open(file) {
        Ok(_) => Message::AccessAllowed,
        Err(error) if error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32) => {
            Message::AccessDenied
        }
        Err(_) => Message::UnexpectedError,
    };
    result.write(io::stdout().lock())
}

fn parent() -> io::Result<()> {
    let temp = tempfile::Builder::new().prefix("urn-probe-").tempdir()?;
    let profile = Profile::new(&format!(
        "Urn.Probe.{}",
        temp.path().file_name().unwrap().to_string_lossy()
    ))?;
    let sensitive = temp.path().join(FIXTURE);
    fs::write(&sensitive, "synthetic data")?;
    assert_eq!(fs::read(&sensitive)?, b"synthetic data");
    let executable = temp.path().join("urn-probe.exe");
    fs::copy(std::env::current_exe()?, &executable)?;
    grant_read_execute(temp.path(), profile.sid)?;
    grant_read_execute(&executable, profile.sid)?;

    for (trial, expected) in [
        (Trial::Access, Outcome::Response(Message::AccessDenied)),
        (Trial::Malformed, Outcome::ChildExit(1)),
        (Trial::Timeout, Outcome::Terminated),
    ] {
        let outcome = probe(&executable, temp.path(), &profile, trial)?;
        if outcome != expected {
            return Err(io::Error::other(format!(
                "expected {expected:?}, received {outcome:?}"
            )));
        }
    }
    println!("AppContainer child received access denied for the synthetic file.");
    println!("Malformed IPC was rejected and a stalled child was terminated.");
    profile.delete()?;
    Ok(())
}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(Some(0)).collect()
}

fn ok(value: i32) -> io::Result<()> {
    if value != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn winerror(value: u32) -> io::Result<()> {
    if value == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(value as i32))
    }
}

fn hresult(value: i32) -> io::Result<()> {
    if value >= 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!("Windows HRESULT {value:#010x}")))
    }
}

struct Profile {
    name: Vec<u16>,
    sid: PSID,
    deleted: bool,
}

impl Profile {
    fn new(name: &str) -> io::Result<Self> {
        let name = wide(OsStr::new(name));
        let mut sid = null_mut();
        // SAFETY: Names are UTF-16 and terminated. No capabilities are granted.
        hresult(unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                w!("Urn Engine probe"),
                w!("Disposable isolation test"),
                null(),
                0,
                &mut sid,
            )
        })?;
        Ok(Self {
            name,
            sid,
            deleted: false,
        })
    }

    fn delete(mut self) -> io::Result<()> {
        // SAFETY: Name was successfully registered by this object.
        hresult(unsafe { DeleteAppContainerProfile(self.name.as_ptr()) })?;
        self.deleted = true;
        Ok(())
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        // SAFETY: The SID came from CreateAppContainerProfile and is released exactly once.
        unsafe {
            FreeSid(self.sid);
            if !self.deleted {
                DeleteAppContainerProfile(self.name.as_ptr());
            }
        }
    }
}

struct Allocation(*mut std::ffi::c_void);

impl Drop for Allocation {
    fn drop(&mut self) {
        // SAFETY: The buffer was allocated by an ACL API using LocalAlloc.
        unsafe { LocalFree(self.0) };
    }
}

fn grant_read_execute(path: &Path, sid: PSID) -> io::Result<()> {
    let path = wide(path.as_os_str());
    let mut original = null_mut();
    let mut descriptor = Allocation(null_mut());
    let mut acl = null_mut();
    let mut grant = EXPLICIT_ACCESS_W {
        grfAccessPermissions: GENERIC_READ | GENERIC_EXECUTE,
        grfAccessMode: GRANT_ACCESS,
        ..Default::default()
    };
    // SAFETY: Access is granted only for the copied executable and its disposable
    // directory. No ACE is inherited by the synthetic sensitive file.
    unsafe {
        winerror(GetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            &mut original,
            null_mut(),
            &mut descriptor.0,
        ))?;
        BuildTrusteeWithSidW(&mut grant.Trustee, sid);
        winerror(SetEntriesInAclW(1, &grant, original, &mut acl))?;
        let _allocation = Allocation(acl.cast());
        winerror(SetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            acl,
            null(),
        ))
    }
}

struct Attributes {
    // The Win32 attribute list requires pointer alignment and owns metadata in this buffer.
    storage: Vec<usize>,
}

impl Attributes {
    fn new() -> io::Result<Self> {
        let mut size = 0;
        // SAFETY: The null-list call computes the capacity. The next call initializes storage.
        unsafe { InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut size) };
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut storage = vec![0; size.div_ceil(size_of::<usize>())];
        // SAFETY: The vector is aligned and large enough for the queried list.
        ok(unsafe {
            InitializeProcThreadAttributeList(storage.as_mut_ptr().cast(), 2, 0, &mut size)
        })?;
        Ok(Self { storage })
    }

    fn ptr(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.storage.as_mut_ptr().cast()
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: The list was initialized successfully and its buffer is still live.
        unsafe { DeleteProcThreadAttributeList(self.ptr()) };
    }
}

fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
    let mut read = null_mut();
    let mut write = null_mut();
    let security = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        bInheritHandle: 1,
        ..Default::default()
    };
    // SAFETY: Win32 initializes these unique handles and ownership is taken once.
    unsafe {
        ok(CreatePipe(&mut read, &mut write, &security, 0))?;
        Ok((
            OwnedHandle::from_raw_handle(read),
            OwnedHandle::from_raw_handle(write),
        ))
    }
}

fn job() -> io::Result<OwnedHandle> {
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

fn probe(
    executable: &Path,
    directory: &Path,
    profile: &Profile,
    trial: Trial,
) -> io::Result<Outcome> {
    use std::io::Write;

    let job = job()?;
    let (stdin, request) = pipe()?;
    let (reply, stdout) = pipe()?;
    // SAFETY: The two parent handles remain open but cannot be inherited.
    unsafe {
        ok(SetHandleInformation(
            request.as_raw_handle(),
            HANDLE_FLAG_INHERIT,
            0,
        ))?;
        ok(SetHandleInformation(
            reply.as_raw_handle(),
            HANDLE_FLAG_INHERIT,
            0,
        ))?;
    }
    let inherited = [stdin.as_raw_handle(), stdout.as_raw_handle()];
    let capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: profile.sid,
        ..Default::default()
    };
    let mut attributes = Attributes::new()?;
    // SAFETY: The attribute values, including the handle array and SID, remain valid through creation.
    unsafe {
        ok(UpdateProcThreadAttribute(
            attributes.ptr(),
            0,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
            (&capabilities as *const SECURITY_CAPABILITIES).cast(),
            size_of_val(&capabilities),
            null_mut(),
            null_mut(),
        ))?;
        ok(UpdateProcThreadAttribute(
            attributes.ptr(),
            0,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            inherited.as_ptr().cast(),
            size_of_val(&inherited),
            null_mut(),
            null_mut(),
        ))?;
    }
    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb = size_of_val(&startup) as u32;
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.StartupInfo.hStdInput = stdin.as_raw_handle();
    startup.StartupInfo.hStdOutput = stdout.as_raw_handle();
    startup.StartupInfo.hStdError = stdout.as_raw_handle();
    startup.lpAttributeList = attributes.ptr();
    let app = wide(executable.as_os_str());
    let directory = wide(directory.as_os_str());
    let mut command = wide(OsStr::new("urn-probe.exe --probe-child"));
    let mut environment = Vec::new();
    for name in ["LOCALAPPDATA", "SystemDrive", "SystemRoot", "USERPROFILE"] {
        let value = std::env::var_os(name).ok_or_else(|| {
            io::Error::other(format!("missing Windows environment variable {name}"))
        })?;
        environment.extend(OsStr::new(name).encode_wide());
        environment.push(b'=' as u16);
        environment.extend(wide(&value));
    }
    environment.push(0);
    let mut process = PROCESS_INFORMATION::default();
    // SAFETY: Process, strings, environment and startup structures remain live during the call.
    // The fixed executable is a disposable copy of this binary.
    unsafe {
        ok(CreateProcessW(
            app.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            1,
            EXTENDED_STARTUPINFO_PRESENT
                | CREATE_SUSPENDED
                | CREATE_NO_WINDOW
                | CREATE_UNICODE_ENVIRONMENT,
            environment.as_ptr().cast(),
            directory.as_ptr(),
            &startup.StartupInfo,
            &mut process,
        ))?;
    }
    // SAFETY: The process and thread handles were initialized by successful process creation.
    let handle = unsafe { OwnedHandle::from_raw_handle(process.hProcess) };
    let thread = unsafe { OwnedHandle::from_raw_handle(process.hThread) };
    // SAFETY: The process is suspended. Terminate it before returning if it cannot be supervised.
    unsafe {
        if let Err(error) = ok(AssignProcessToJobObject(
            job.as_raw_handle(),
            handle.as_raw_handle(),
        )) {
            TerminateProcess(handle.as_raw_handle(), 1);
            WaitForSingleObject(handle.as_raw_handle(), 5_000);
            return Err(error);
        }
        if ResumeThread(thread.as_raw_handle()) == u32::MAX {
            return Err(io::Error::last_os_error());
        }
    }
    drop(stdin);
    drop(stdout);
    let mut request = Some(File::from(request));
    let timeout = match trial {
        Trial::Access => {
            Message::Probe.write(request.take().expect("parent pipe"))?;
            5_000
        }
        Trial::Malformed => {
            request
                .take()
                .expect("parent pipe")
                .write_all(b"URNP\x02\x01\x00\x00")?;
            5_000
        }
        Trial::Timeout => 250,
    };
    // SAFETY: Wait on the owned process handle and inspect its exit code only after it exits.
    unsafe {
        match WaitForSingleObject(handle.as_raw_handle(), timeout) {
            WAIT_OBJECT_0 => {}
            WAIT_TIMEOUT => {
                ok(TerminateJobObject(job.as_raw_handle(), 124))?;
                if WaitForSingleObject(handle.as_raw_handle(), 5_000) != WAIT_OBJECT_0 {
                    return Err(io::Error::other("sandbox process did not terminate"));
                }
                return Ok(Outcome::Terminated);
            }
            _ => return Err(io::Error::last_os_error()),
        }
        let mut code = 0;
        ok(GetExitCodeProcess(handle.as_raw_handle(), &mut code))?;
        if code != 0 {
            return Ok(Outcome::ChildExit(code));
        }
    }
    Message::read(File::from(reply)).map(Outcome::Response)
}

fn is_app_container() -> io::Result<bool> {
    let mut token: HANDLE = null_mut();
    // SAFETY: Only the current process token is queried. The new handle is transferred once.
    ok(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut flag = 0u32;
    let mut returned = 0;
    // SAFETY: TokenIsAppContainer writes a DWORD into the supplied buffer.
    ok(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            (&mut flag as *mut u32).cast(),
            size_of_val(&flag) as u32,
            &mut returned,
        )
    })?;
    Ok(flag != 0)
}
