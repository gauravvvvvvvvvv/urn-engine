# Phase 1 release gates

Use the [progress record](progress.md) for observed results. Close each gate with Windows x64 evidence against the pinned release.

| Gate | Evidence |
| --- | --- |
| Upstream build | Clean pinned checkout, exact toolchain and commands, successful unmodified servoshell build and native smoke run |
| Urn Engine | Locked build and real Servo-backed initialization and shutdown |
| Embedding contract | Consumer imports Urn Engine, with lifecycle, capabilities, typed errors and thread ownership exercised |
| Reference host | Native Windows executable displays a real fixture and reports load status and title |
| Navigation and input | Histories, reload, stop, overlapping loads, keyboard, pointer, scrolling and IME exercised |
| Views and graphics | Ten views, switching, hidden input rejection, resize and DPI, screenshot and lifecycle recovery verified |
| Networking and permissions | Local HTTP and HTTPS outcomes, blocked-server counters, storage and origin boundaries, and default permission denials |
| Windows prototype | Child access and process limits verified, IPC validation and termination exercised, actual renderer gaps recorded |
| Compatibility | Pinned Servo and Urn results with pass, fail, timeout, crash, skip and unexpected outcomes |
| Performance | Matched workloads and measurements for startup, first frame, navigation, idle resources, repeated lifecycle and endurance |
| Local verification and artifacts | Clean local Windows build, recorded command results, standalone executable, native resources, inventory and checksums |
| Security and licenses | Reviewed changes and upstream notices, reproducible security results and resolved critical regressions introduced by Urn |

No hosted CI is required or permitted. A source commit, a skipped test or a successful lightweight check is not evidence of a successful native build. Record the remaining limitations, including unsupported stop and renderer isolation, rather than marking them as complete.
