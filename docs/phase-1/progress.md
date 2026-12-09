# Phase 1 progress

The target is `0.1.0-dev` for controlled development with trusted test content.

| Milestone | Status | Acceptance evidence or pending gate |
| --- | --- | --- |
| E01 Repository foundation | Verified | Both repositories acquired, original scaffold audited, Rust 1.99.1 pinned. Windows formatting, Clippy and default workspace checks passed. |
| E02 Servo baseline | In progress | Release and source revision pinned. Unmodified Windows build, rendering, tests and measurements pending. |
| E03 Public embedding API | In progress | Public Rust contract compiles independently of Servo. Viewport and policy tests pass. Complete lifecycle and event conformance remains open. |
| E04 Servo runtime | In progress | Servo builders, callbacks and event loop wired in the optional backend. Native compilation and execution verification pending. |
| E05 Graphics | In progress | Native and software surface code written. Verify GPU frames, resize, DPI, occlusion and screenshots. |
| E06 Input | In progress | Native keyboard, pointer, wheel and IME translation written. Verify focus, forms, selection and clipboard. |
| E07 Navigation | In progress | Load, reload and traversal connected. The pinned API lacks a host stop command and correlated terminal load IDs. |
| E08 Multiple WebViews | In progress | View creation, selection and disposal wired. Run ten-view lifecycle and resource tests. |
| E09 Network policy | In progress | Exact-host and scheme rules tested independently. Verify blocked requests with local destination counters. |
| E10 Storage and permissions | In progress | Temporary storage requested and permission callbacks deny by default. Verify origin boundaries and storage lifecycle in Servo. |
| E11 IPC and process lifecycle | In progress | The probe rejected malformed traffic and terminated a stalled worker. General renderer supervision and crash recovery remain open. |
| E12 Windows sandbox | Prototype verified | Real AppContainer child returned Windows access denied for the synthetic file. Renderer integration, resource brokering and broader restrictions remain open. |
| E13 Reference embedder | In progress | Standalone executable source and native controls written. Compiled rendering and user interaction remain pending. |
| E14 Compatibility | Pending | Compare local fixtures and WPT results with pinned servoshell. |
| E15 Performance | Pending | Record real timings, resources and endurance against upstream. |
| E16 Local verification and packaging | In progress | Hosted CI removed by project decision. Local report runner and preview staging implemented; full local native validation and package smoke run pending. |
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
- The native host, Servo integration suite, upstream WPT, performance comparisons, local full verification and release package need verification before Phase 1 can close.

## Local-only continuation (2026-12-09)

- Removed the hosted workflow; GitHub is source control only.
- Strengthened the offscreen suite with an independently reachable denied endpoint, successful Fetch control, navigation rejection, reload, forward completion, second-view readiness, hidden input and malformed input checks. Added a real cross-origin iframe/storage fixture with separate loopback servers, plus opt-in navigation, lifecycle and resize stress workloads.
- Added local verification logs, JSON evidence, a manual HTML/CSS/JavaScript smoke fixture and clean timestamped preview staging. Native tests explicitly load the staged ANGLE DLL directory.
- Added the backend-independent cursor event, native cursor mapping and IME commit handling based on the pinned upstream reference host.
- These continuation changes are source-reviewed but not compiled or executed on Windows yet. Run the [local verification procedure](../development/local-verification.md). Earlier Windows test results apply to the earlier revision only.
