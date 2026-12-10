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
