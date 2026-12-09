# Phase 1 progress

The target is `0.1.0-dev` for controlled development with trusted test content.

| Milestone | Status | Acceptance evidence or pending gate |
| --- | --- | --- |
| E01 Repository foundation | Verified | Both repositories acquired, original scaffold audited, Rust 1.99.1 pinned. Windows formatting, Clippy and default workspace checks passed. |
| E02 Servo baseline | Build reproduced | Unmodified Windows x64 servoshell built in 26m 33s. Headless rendering and a DOM WPT smoke test passed. Native upstream interaction and matched measurements remain open. |
| E03 Public embedding API | In progress | Public Rust contract compiles independently of Servo. Viewport and policy tests pass. Complete lifecycle and event conformance remains open. |
| E04 Servo runtime | Native smoke verified | The Windows native demo compiled, ran a loopback DOM/CSS/JavaScript fixture and exited cleanly. Full integration remains open. |
| E05 Graphics | Partial verification | The Win32 viewport filled the client area below the toolbar, without caption or resize frame. Offscreen readback verified page and SVG control pixels. Cross-monitor DPI and visual painting regressions require separate checks. |
| E06 Input | In progress | Native keyboard, pointer, wheel and IME translation written. Verify focus, forms, selection and clipboard. |
| E07 Navigation | In progress | Load, reload and traversal connected. The pinned API lacks a host stop command and correlated terminal load IDs. |
| E08 Multiple WebViews | Partial verification | Ten views, switching, hide and input gating, and destruction passed. The short stress run completed 500 create/destroy cycles. Resource recovery and longer endurance require measurement. |
| E09 Network policy | Partial verification | Loopback counters verify the allowed Fetch and redirect responses and zero traffic to the denied destination. HTTPS and broader request-path coverage remain open. |
| E10 Storage and permissions | Partial verification | Cross-origin DOM and `localStorage` isolation passed across two loopback origins. Separate permission and profile lifecycle fixtures remain open. |
| E11 IPC and process lifecycle | In progress | The probe rejected malformed traffic and terminated a stalled worker. General renderer supervision and crash recovery remain open. |
| E12 Windows sandbox | Prototype verified | Real AppContainer child returned Windows access denied for the synthetic file. Renderer integration, resource brokering and broader restrictions remain open. |
| E13 Reference embedder | Partial verification | Standalone Windows executable opened the local performance page and reached the script's ready marker. End-to-end native input remains open. |
| E14 Compatibility | Partial verification | Pinned Servo passed 80 DOM subtests and a clip-path reftest. Urn, pinned Servo and the 2026-12-08 Servo nightly reproduced three mask failures that Chrome, Firefox and WebKit rendered correctly. An Urn WPT comparison and exact MDN attribution remain open. |
| E15 Performance | Partial verification | Three runs per build compare debug Urn, optimized Urn and pinned servoshell on the same fixture. Short navigation, view and resize stress passed. Frame timing, cold starts and endurance remain open. |
| E16 Local verification and packaging | Partial verification | The local report passed environment, formatting, unit, sandbox probe, native build, engine integration and full Clippy checks. The dependency audit failed on three inherited advisories. Preview packaging remains open. |
| E17 Documentation and audit | In progress | Architecture, baseline and security documented. Final evidence and release audit remain pending. |

## Initial audit

- `urn-engine` started clean on `main` at `d0ca8006ff835aeef26c95d8d794f08f1241febf` with seven tracked files and seven commits. The Rust 2024 crate exposed an API version, a provisional navigation trait and an explicit backend-unavailable error. The architecture document previously proposed a Gecko baseline.
- `urn` started clean on `main` at `91b1f69` with six tracked files and seven commits. Its binary prints scaffold status and uses the pinned Git dependency on `urn-engine`. Both original licenses are MPL-2.0.
- Original `cargo test --workspace` passed with one test for the engine scaffold and zero tests for the browser scaffold. The audit found no rendering code or engine integration in either checkout.
- Host inventory and upstream pin details are in the [Servo baseline report](../development/servo-baseline.md).
- A separate engine checkout owned by the offline sandbox account exists within the browser directory at `urn/urn-engine`. Phase 1 changes here use the designated sibling checkout at `Documents/urn-engine`.

## Results

- `cargo xtask check` and locked default workspace tests passed on Windows x64. There were three engine API tests and one IPC protocol test.
- `cargo xtask upstream` confirmed the servoshell source checkout is at the expected revision with no tracked modifications.
- `cargo xtask security` observed `ERROR_ACCESS_DENIED` in the AppContainer, rejected a malformed request and terminated a stalled child. See [Windows isolation](../security/windows-isolation.md).
- Updated five dependencies within compatible version ranges after the RustSec scan. License, source and ban checks passed. Three inherited advisories remain open. See [dependency audit](../security/dependency-audit.md).
- Full integration, broader compatible upstream and Urn results, matched performance comparisons, local full verification and release packaging remain release gates.

## Local-only continuation (2026-12-09)

- Removed the hosted workflow; GitHub is source control only.
- Strengthened the offscreen suite with an independently reachable denied endpoint, successful Fetch control, navigation rejection, reload, forward completion, second-view readiness, hidden input and malformed input checks. Added a real cross-origin iframe/storage fixture with separate loopback servers, plus opt-in navigation, lifecycle and resize stress workloads.
- Added local verification logs, JSON evidence, a manual HTML/CSS/JavaScript smoke fixture and clean timestamped preview staging. Native tests explicitly load the staged ANGLE DLL directory.
- Added the backend-independent cursor event, native cursor mapping and IME commit handling based on the pinned upstream reference host.
- The native window check passed in both development profiles at 120 DPI (125%). It measured a 1,438 × 823 viewport below the 115 px toolbar at startup, an 832 × 438 viewport after resize and a 1,920 × 876 viewport when maximized. Win32 reported focus on the page child after startup. Minimize and restore preserved the resized bounds and closing returned exit code 0. Cross-monitor DPI transitions, keyboard interaction and visual repaint behavior still need dedicated checks.
- The software compositor now paints the active view when Servo signals frame readiness, including the frame that completes an asynchronous screenshot. A separate loopback failure came from Winsock preserving the listener's nonblocking mode on accepted sockets. A delayed-write reproduction returned `WSAEWOULDBLOCK` before switching the accepted socket to blocking mode and read `GET` after the fix. The real integration passed after the repair, then passed ten fresh process runs and the opt-in run covering 1,000 navigations, 500 view lifecycle cycles and 1,000 resizes. [Winsock accept](https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-accept) · [Integration fixture](../../crates/urn-engine/tests/offscreen.rs)
- The local architecture inventory maps 167 capabilities and records adoption decisions at component boundaries. [Current architecture](../architecture/current-state.md) · [Adoption audit](../architecture/cross-engine-reuse-audit.md) · [Phase 2 backlog](../architecture/technical-debt.md)
- Windows setup validated installed LLVM and its resource headers, MSVC, the Windows SDK and the pinned SpiderMonkey archive. [Local verification](../development/local-verification.md) · [Rendering evidence](../architecture/rendering-compatibility.md) · [Performance evidence](../performance/baseline.md)

## Consolidated local evidence (2026-12-09)

The user-supplied Windows verification log for b7d731f plus the applied local source adaptations reports a passing full development suite: IPC metadata/section/pipe validation (four tests), bootstrap authentication, retained process registry, real multiprocess JavaScript and pixels, normal and abrupt host shutdown, Brave filter and redirect counters in the actual multiprocess host, 1,000 navigations, 500 view lifecycle cycles, 1,000 resize cycles, and native build with both optional features. The standalone AppContainer synthetic-file denial probe also passed. The log explicitly records CSS masking FAIL, restricted renderer tokens blocked, authenticated per-handle ownership/broker blocked, and dependency audit not run. The current renderer-exit and native preview changes are staged and await local verification; they are not credited as passed. See [native development milestone](native-development-milestone.md).
