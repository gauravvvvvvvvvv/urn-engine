# Process model

The Urn reference browser and the current Servo embedder share one Windows process. Renderer isolation, site isolation and crash containment are open requirements. Web content must stay within controlled local verification and trusted fixtures.

The standalone prototype has a trusted launcher and a child running with an AppContainer token. It validates fixed-length IPC, limits inherited handles and supervises one restricted process. Its IPC has no browser commands or arbitrary filesystem operations. [Probe](../../crates/urn-engine-sandbox/src/app_container.rs) · [Protocol](../../crates/urn-engine-sandbox/src/protocol.rs)

A renderer boundary needs a versioned handshake, process identities and bounded message queues. The privileged process must own permissions, file handles and profile state. Each renderer grant must describe the operation, resource and owner. Test cleanup on crashes and disconnects. Retain upstream same-origin checks across the boundary. [Windows isolation assessment](../security/windows-isolation.md)


## Experimental Servo subprocess mode

The pinned upstream Servo exposes the multiprocess feature, Opts::multiprocess, run_content_process(token), and its own process manager and IPC. URN exposes this path as an opt-in feature and dispatches the same child entry point in the demo and custom test harness. No new IPC or renderer engine. Source-only until Windows tests pass.

Pinned sources:
- https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/servo.rs
- https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/constellation/sandboxing.rs
- https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/tests/multiprocess.rs

Windows upstream explicitly spawns unsandboxed children using Command::spawn and panics if its child sandbox is activated. Therefore renderer_isolated remains false. renderer_out_of_process reports selected mode, not security attestation. No claim of site isolation, compromised-renderer containment, or safe untrusted browsing. The existing Windows AppContainer probe remains a separate prototype. Next: adapt the actual upstream launcher and validate token restrictions, IPC, filesystem/network boundaries, job cleanup, and crash handling. Do not introduce a parallel renderer or fake sandbox.

Local test (trusted loopback only):

```powershell
. ./scripts/enter-windows-dev.ps1
cargo fmt --all
cargo xtask test --features servo-multiprocess,brave-content-blocking --test multiprocess -- --nocapture
```

The test requires a JavaScript-generated title, exact screenshot pixel, an actual content-process child PID, and no remaining content child after normal shutdown. Windows PowerShell CIM is used solely for test evidence, not as a runtime dependency. The harness follows Servo's upstream entry-point convention because libtest cannot accept the child bootstrap argument. Upstream synchronous IPC initialization can hang; if necessary, stop the test and inspect the test process tree. A security sandbox and crash recovery remain separate acceptance gates.

The test tooling compiles the requested configuration with --no-run, reads the ANGLE output directory from Cargo's messages, then runs the same test configuration without a separate demo build. The first multiprocess feature build may still recompile affected dependencies. No caches are deleted. The separate native demo can be built with cargo xtask build --features servo-multiprocess,brave-content-blocking, then launched with URN_EXPERIMENTAL_MULTIPROCESS=1 in its environment for local fixture tests only.

## Rendering evidence clarification

The previously reported offscreen test passed its controls and SVG/clip-path checks, but its printed CSS mask right-side pixels still matched the foreground (including the themed icon). That output is not evidence that CSS masking has been fixed; the fixture must assert the expected masked pixels when the rendering fix lands.
