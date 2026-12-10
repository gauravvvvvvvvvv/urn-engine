# Actual renderer process mitigation experiment

The Windows ContentProcess launcher now optionally requests three creation-time policies:
disable legacy extension points, reject remote executable images and reject images
with a low mandatory label. The host reads the actual suspended child's policy
flags before resuming it. Failure aborts child creation; no unmitigated fallback.
The existing one-process Job Object remains in effect.

Reference: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute
and https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocessmitigationpolicy.

On the Windows acceptance host, after installing the guarded IPC overrides:

```powershell
$env:URN_RENDERER_HARDENING = '1'
cargo xtask test --features "servo-multiprocess,brave-content-blocking" --test multiprocess -- --nocapture
```

The native browser suite must also be run with the variable present. A passing
real renderer workload must show the verified policy message and actual JS,
pixels and cleanup. Repeat with hardening unset to compare regressions.

No dynamic-code restriction (SpiderMonkey JIT) or broad DLL-signature restriction
is enabled. These are exploit mitigations, not an AppContainer token, IPC
handle authorization or a filesystem/network isolation guarantee. The
actual-renderer confinement gate and broker integration remain mandatory.
Do not report the mitigations as runtime verified until the Windows run passes.
