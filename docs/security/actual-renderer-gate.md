# Actual renderer confinement acceptance gate

The existing standalone AppContainer synthetic-file test and job-supervised multiprocess renderer test are separate evidence. Neither proves actual renderer token confinement.

This branch adds a dedicated, opt-in failing acceptance test. It starts a bounded fixture host, proves that the host can read its synthetic file, connect to its separate synthetic socket and launch a harmless child, then requires each real Servo content child to be denied those operations by the OS. A renderer that cannot start is not a pass: the fixture also requires actual page JavaScript and expected pixel output. The test does not access real user data or external hosts.

```powershell
. ./scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
cargo fmt --all
cargo xtask test --features "renderer-confinement-gate,brave-content-blocking" --test renderer_confinement -- --nocapture
```

On the currently unsandboxed launcher this is expected to fail (or abort on renderer startup); capture the exact evidence. A timeout or inability to open the synthetic file because it is missing is a failure, not proof of security. Passing requires an actual OS permission-denied file result, WSAEACCES for the direct socket, denied descendant process creation, real JavaScript and pixels. The gate does not by itself verify token identity, AppContainer capabilities, all ACLs, authenticated IPC attachment ownership, handle rights, broker policy, GPU/font resources, site isolation or compromised-renderer adversarial behavior. Those are additional gates.

Do not enable a restricted token by granting renderers unrestricted host PROCESS_DUP_HANDLE rights. Current transport still serializes raw handle values and target process IDs, and endpoint forwarding is not authenticated. A broker design must remove that authority and enforce rights, type, owner, resource scope and lifetime before token confinement can be enabled. Source reference: [pinned IPC publication](https://github.com/servo/ipc-channel/commit/7448f0ef5cf2754043518f40eacdc9c3eb00c728), [Servo launcher](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/constellation/sandboxing.rs), and [existing URN isolation audit](windows-isolation.md).

This gate remains mandatory for daily-driver promotion; the Windows-tested development preview is not an isolation attestation.

## Windows AppContainer launch experiment

The renderer gate now explicitly requests the experimental launch with
`URN_RENDERER_APPCONTAINER=1`. Normal loopback development remains job-only.
An invalid setting, failed profile creation, missing mitigation or failed
token verification fails the launch. The launcher copies the image and any
adjacent ANGLE DLLs into a disposable directory, grants the per-launch SID
read/execute access there and sets that directory as the working directory.
It limits the environment to Windows startup variables, synthetic gate
inputs and a local IPC namespace flag. No handle inheritance is enabled.
Before resuming the child, the host checks job membership, mitigation bits,
TokenIsAppContainer, the exact SID and an empty capability list.

A cleanup thread retains the process object and disposes the image and
profile on child exit even during a stalled IPC accept. A host crash before
child exit may still leave files or a profile behind.

### Windows verification

- The launcher check observed file denial, descendant prevention, filtered
  environment and denial of PROCESS_DUP_HANDLE on the test host. Run
  `cargo run -p urn-engine-sandbox --example container_check` to reproduce.
  The socket check timed out. The check fails unless Windows returns 10013.
- The real renderer gate observed the expected token and passed the synthetic
  file check, then exited 43 (0x2b) on the socket timeout. Exit 40 means
  connection succeeded, 44 means another socket error. No JS/pixel pass.
- The restricted Slint child exited 101 before fixture navigation. The
  isolated IPC test narrowed startup failure to child pipe creation (51).
  Using the LOCAL namespace for private channel pairs fixed that step.
  The confined test now fails at host connection (52). The unconfined
  positive control exchanged the expected reply. Exits 53 and 54 would
  indicate reply-endpoint transfer and response failure respectively.
- The Windows sandbox crate passed eight library tests and one protocol
  test in an isolated workspace. The standalone AppContainer probe passed
  file denial, malformed IPC and timeout handling.

The host bootstrap still needs a narrow, authenticated transport for channel
and shared-memory attachments. The existing Windows sender duplicates
handles into the peer. A shared pipe ACL alone cannot resolve this. Keep
the renderer isolated from privileged process handles and reject arbitrary
raw handle values. Do not enable public browsing or claim renderer isolation.

[Windows named pipes](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-createnamedpipea)
and [AppContainer isolation](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation).
