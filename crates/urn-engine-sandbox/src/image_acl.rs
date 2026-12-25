// SPDX-License-Identifier: MPL-2.0
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{GENERIC_EXECUTE, GENERIC_READ, LocalFree};
use windows_sys::Win32::Security::Authorization::*;
use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, PSID};

fn winerror(value: u32) -> io::Result<()> {
    if value == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(value as i32))
    }
}

struct Allocation(*mut std::ffi::c_void);

impl Drop for Allocation {
    fn drop(&mut self) {
        // SAFETY: The buffer was allocated by an ACL API using LocalAlloc.
        unsafe { LocalFree(self.0) };
    }
}

pub(crate) fn grant_read_execute(path: &Path, sid: PSID) -> io::Result<()> {
    let path: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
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
