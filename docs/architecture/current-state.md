# Current engine state

Urn Engine is a Rust 2024 Windows x64 workspace. The engine library owns the public `Session` interface and the Servo adapter. The demo owns native input and presentation. The sandbox binary independently verifies a limited AppContainer scenario. The local `xtask` builds, tests, stages and inventories binaries. [Workspace](../../Cargo.toml) · [Engine API](../../crates/urn-engine/src/api.rs) · [Native host](../../apps/urn-engine-demo/src/windows.rs) · [Local tooling](../../xtask/src/main.rs)

Servo v0.8.0 supplies the document, Stylo, layout, SpiderMonkey, networking and compositing stacks. The Windows path uses Surfman and ANGLE as selected by `no-wgl`. WebGL, WebGPU and GStreamer are outside the current Urn feature selection. [Manifest](../../crates/urn-engine/Cargo.toml) · [Source and binary pins](../../upstream/servo.lock)

The unmodified pinned servoshell build produced a Windows executable. Urn also produced its native demo from the existing dependency cache. The reported browser sessions on Wikipedia, MDN, Hacker News and YouTube belong to the prior local milestone. The current work uses trusted loopback fixtures. [Baseline](../development/servo-baseline.md) · [Verification](../phase-1/progress.md)

| Boundary | Current behavior | Evidence |
| --- | --- | --- |
| Navigation | Host-validated HTTP and HTTPS, one replaceable initial pending URL per view, history traversal, typed unsupported stop | [Servo adapter](../../crates/urn-engine/src/servo_backend.rs) |
| Window | Winit parent, Win32 controls, clipped borderless page child, native DPI conversion, separate software context | [Host](../../apps/urn-engine-demo/src/windows.rs) · [Toolbar](../../apps/urn-engine-demo/src/toolbar.rs) |
| Request policy | Canonical exact-host rules and fail-closed redirect handling when the destination is unavailable | [Request policy](../security/network-policy.md) |
| Isolation | AppContainer probe verifies a synthetic read denial, protocol validation and termination. Servo runs in the host process. | [Isolation evidence](../security/windows-isolation.md) |
| Tooling | Verified SpiderMonkey archive, staged ANGLE DLLs, separate local proof and candidate packaging | [Local verification](../development/local-verification.md) |

The [component inventory](component-inventory.md) covers 167 capabilities and requirements. [Technical debt](technical-debt.md) records release blockers and the order in which to resolve them.
