// SPDX-License-Identifier: MPL-2.0
//! Opt-in Windows process mitigations on actual content children.
//! Not a restricted token, handle broker or renderer confinement proof.
use std::io;
use std::mem::size_of;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Threading::*;

// Documented 64-bit creation-policy values (processthreadsapi.h).
// Do not disable dynamic code: SpiderMonkey uses JIT memory. Do not block
// all non-Microsoft images: the renderer requires legitimate runtime DLLs.
const DISABLE_EXTENSION_POINTS: u64 = 1 << 32;
const NO_REMOTE_IMAGES: u64 = 1 << 52;
const NO_LOW_LABEL_IMAGES: u64 = 1 << 56;
static POLICY: u64 = DISABLE_EXTENSION_POINTS | NO_REMOTE_IMAGES | NO_LOW_LABEL_IMAGES;

pub(crate) fn requested() -> io::Result<bool> {
    match std::env::var("URN_RENDERER_HARDENING") {
        Ok(value) if value == "1" => Ok(true),
        Ok(value) if value == "0" => Ok(false),
        Err(std::env::VarError::NotPresent) => Ok(false),
        _ => Err(io::Error::new(io::ErrorKind::InvalidInput, "URN_RENDERER_HARDENING must be 0 or 1")),
    }
}

fn ok(value: i32) -> io::Result<()> {
    if value == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

pub(crate) struct Attributes {
    // Pointer-aligned backing allocation; Win32 list metadata lives here.
    storage: Vec<usize>,
}

impl Attributes {
    pub(crate) fn new(container: bool) -> io::Result<Self> {
        let count = if container { 2 } else { 1 };
        let mut size = 0usize;
        // SAFETY: First call requests the required allocation size.
        unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &mut size) };
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut storage = vec![0; size.div_ceil(size_of::<usize>())];
        // SAFETY: Aligned allocation has at least the returned byte capacity.
        ok(unsafe { InitializeProcThreadAttributeList(storage.as_mut_ptr().cast(), count, 0, &mut size) })?;
        let mut result = Self { storage };
        // SAFETY: The initialized list and static policy outlive CreateProcessW.
        // Drop releases the attribute list if UpdateProcThreadAttribute fails.
        ok(unsafe {
            UpdateProcThreadAttribute(result.ptr(), 0, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY as usize,
                (&POLICY as *const u64).cast(), size_of::<u64>(), null_mut(), null_mut())
        })?;
        Ok(result)
    }

    pub(crate) fn ptr(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.storage.as_mut_ptr().cast()
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: Self exists only after successful initialization.
        unsafe { DeleteProcThreadAttributeList(self.ptr()) };
    }
}

fn flags(process: HANDLE, policy: PROCESS_MITIGATION_POLICY) -> io::Result<u32> {
    let mut bits = 0u32;
    // SAFETY: Both selected Win32 policy structures contain a single DWORD
    // flags union. The supplied process is the retained, suspended child.
    ok(unsafe {
        GetProcessMitigationPolicy(process, policy, (&mut bits as *mut u32).cast(), size_of::<u32>())
    })?;
    Ok(bits)
}

pub(crate) fn verify(process: HANDLE) -> io::Result<()> {
    let extension = flags(process, ProcessExtensionPointDisablePolicy)?;
    let image = flags(process, ProcessImageLoadPolicy)?;
    // ExtensionPointDisable.DisableExtensionPoints = bit 0;
    // ImageLoad.NoRemoteImages = bit 0, NoLowMandatoryLabelImages = bit 1.
    if extension & 1 != 1 || image & 3 != 3 {
        return Err(io::Error::other("requested renderer mitigation policy not active"));
    }
    Ok(())
}
