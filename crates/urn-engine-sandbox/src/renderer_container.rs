// SPDX-License-Identifier: MPL-2.0
//! Experimental, zero-capability launch for the real Windows renderer gate.
//! Never give the child a handle to the browser process.
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile,
};
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::Threading::OpenProcessToken;

struct Sid(PSID);
impl Drop for Sid {
    fn drop(&mut self) {
        // SAFETY: CreateAppContainerProfile allocated the SID.
        unsafe {
            FreeSid(self.0);
        }
    }
}

struct Profile(Vec<u16>);
impl Drop for Profile {
    fn drop(&mut self) {
        // SAFETY: only names successfully created by this launcher are retained.
        if unsafe { DeleteAppContainerProfile(self.0.as_ptr()) } < 0 {
            eprintln!("URN: could not remove disposable renderer profile");
        }
    }
}
pub(crate) struct Image {
    profile: Profile,
    pub directory: tempfile::TempDir,
    pub executable: PathBuf,
    pub environment: Vec<u16>,
    sid: Sid,
}

impl Image {
    pub fn requested(exe: &Path) -> io::Result<Option<Self>> {
        match std::env::var("URN_RENDERER_APPCONTAINER") {
            Err(std::env::VarError::NotPresent) => return Ok(None),
            Ok(s) if s == "1" => (),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid AppContainer launch setting",
                ));
            }
        }
        let directory = tempfile::Builder::new()
            .prefix("urn-renderer-")
            .rand_bytes(24)
            .tempdir()?;
        let name = directory
            .path()
            .file_name()
            .unwrap()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        let mut raw = null_mut();
        // SAFETY: terminated name and live output slot. No capabilities.
        let hr = unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                name.as_ptr(),
                name.as_ptr(),
                std::ptr::null(),
                0,
                &mut raw,
            )
        };
        if hr < 0 || raw.is_null() {
            return Err(io::Error::other(format!("container SID HRESULT {hr:#x}")));
        }
        let profile = Profile(name);
        let sid = Sid(raw);
        let executable = directory.path().join("renderer.exe");
        std::fs::copy(exe, &executable)?;
        crate::image_acl::grant_read_execute(&executable, sid.0)?;
        for dll in ["libEGL.dll", "libGLESv2.dll"] {
            let source = exe.with_file_name(dll);
            if source.try_exists()? {
                let dest = directory.path().join(dll);
                std::fs::copy(source, &dest)?;
                crate::image_acl::grant_read_execute(&dest, sid.0)?;
            }
        }
        crate::image_acl::grant_read_execute(directory.path(), sid.0)?;
        // Never forward the user's PATH, credentials or the browser profile.
        let mut environment = Vec::new();
        for key in [
            "LOCALAPPDATA",
            "SystemDrive",
            "SystemRoot",
            "URN_GATE_SYNTHETIC_FILE",
            "URN_GATE_SYNTHETIC_SOCKET",
        ] {
            if let Some(value) = std::env::var_os(key) {
                environment.extend(key.encode_utf16());
                environment.push('=' as u16);
                environment.extend(value.encode_wide());
                environment.push(0);
            } else if key == "SystemRoot" {
                return Err(io::Error::other("missing SystemRoot"));
            }
        }
        environment.extend("URN_IPC_LOCAL_CHANNELS=1".encode_utf16());
        environment.push(0);
        if let Some(home) = std::env::var_os("USERPROFILE") {
            environment.extend("USERPROFILE=".encode_utf16());
            environment.extend(home.encode_wide());
            environment.push(0);
        }
        environment.push(0);
        Ok(Some(Self {
            directory,
            profile,
            executable,
            environment,
            sid,
        }))
    }

    pub fn capabilities(&self) -> SECURITY_CAPABILITIES {
        SECURITY_CAPABILITIES {
            AppContainerSid: self.sid.0,
            ..Default::default()
        }
    }

    pub fn verify(&self, process: HANDLE) -> io::Result<()> {
        let mut raw = null_mut();
        // SAFETY: suspended child process and token remain owned during queries.
        if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut raw) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = unsafe { OwnedHandle::from_raw_handle(raw) };
        let denied = || io::Error::new(io::ErrorKind::PermissionDenied, "renderer token mismatch");
        for class in [TokenIsAppContainer, TokenAppContainerSid, TokenCapabilities] {
            // Pointer-aligned storage for the returned structures and embedded SIDs.
            let mut data = [0usize; 256];
            let mut size = 0;
            let ptr = data.as_mut_ptr().cast();
            // SAFETY: the buffer is writable, aligned and valid through inspection.
            unsafe {
                if GetTokenInformation(
                    token.as_raw_handle(),
                    class,
                    ptr,
                    std::mem::size_of_val(&data) as u32,
                    &mut size,
                ) == 0
                {
                    return Err(io::Error::last_os_error());
                }
                if class == TokenAppContainerSid {
                    let sid = (*ptr.cast::<TOKEN_APPCONTAINER_INFORMATION>()).TokenAppContainer;
                    if sid.is_null() || EqualSid(self.sid.0, sid) == 0 {
                        return Err(denied());
                    }
                } else if class == TokenIsAppContainer {
                    if *ptr.cast::<u32>() != 1 {
                        return Err(denied());
                    }
                } else if (*ptr.cast::<TOKEN_GROUPS>()).GroupCount != 0 {
                    return Err(denied());
                }
            }
        }
        Ok(())
    }
}

// A failed Servo bootstrap can block the host inside accept until its watchdog
// aborts. Reap the image when the process dies, independent of IPC progress.
pub(crate) struct Cleanup(Option<std::thread::JoinHandle<()>>);
impl Drop for Cleanup {
    fn drop(&mut self) {
        // ContentProcess drops the kill-on-close job before this field.
        if let Some(thread) = self.0.take() {
            let _ = thread.join();
        }
    }
}
impl Image {
    pub fn reap_after_exit(self, process: &OwnedHandle) -> io::Result<Cleanup> {
        use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, INFINITE, WaitForSingleObject,
        };
        let watcher = process.try_clone()?;
        let Self {
            directory, profile, ..
        } = self;
        let thread = std::thread::Builder::new()
            .name("urn-container-cleanup".into())
            .spawn(move || {
                // SAFETY: this trusted thread owns a reference to the exact process.
                unsafe {
                    if WaitForSingleObject(watcher.as_raw_handle(), INFINITE) == WAIT_OBJECT_0 {
                        let mut code = 0;
                        if GetExitCodeProcess(watcher.as_raw_handle(), &mut code) != 0 && code != 0
                        {
                            eprintln!("URN AppContainer child exit: {code:#x}");
                        }
                    }
                }
                drop(watcher);
                drop(profile);
                if let Err(e) = directory.close() {
                    eprintln!("URN: disposable image cleanup failed: {:?}", e.kind());
                }
            })?;
        Ok(Cleanup(Some(thread)))
    }
}
