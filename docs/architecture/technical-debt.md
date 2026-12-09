# Technical debt and Phase 2 priorities

| Priority | Issue | Next acceptance check |
| --- | --- | --- |
| P0 | Navigation IDs identify host submissions. Servo's terminal events carry view state. Stop is unavailable. | Add a pinned upstream path for stop and request correlation, then test overlapping launches and traversal. [Session API](../../crates/urn-engine/src/api.rs) |
| P0 | CSS mask composition leaves an opaque fill where the three mask fixtures require transparency. | Cover SVG resources and fragments, alpha and luminance masks and gradient layers with a Servo-side mask implementation. Require changed mask pixels, unchanged SVG and clipping controls, and relevant upstream WPT results. [Icon fixture](../../tests/fixtures/rendering/icons.html) · [Cross-engine evidence](rendering-compatibility.md) |
| P0 | Unknown redirect targets force a blanket denial when the host deny list is configured. | Adapt Servo's Fetch metadata to expose each target and require successful safe redirects and zero requests to denied destinations. [Network policy](../security/network-policy.md) |
| P0 | Renderer is in-process and three dependency advisories remain. | Establish a Windows launcher and explicit broker resource contract. Preserve origin and TLS behavior while updating the affected upstream dependencies. [Process model](process-model.md) · [Advisories](../security/dependency-audit.md) |
| P1 | The development binary uses unoptimized Rust and debug symbols. | Repeat the same loopback workload on an optimized build. Report comparable startup, frame and memory metrics. [Performance plan](../performance/optimization-plan.md) |
| P1 | Input and accessibility verification is incomplete. | Exercise keyboard, clipboard, IME, resizing and mixed-DPI transitions with the native reference host, then add accessibility event and focused-node assertions. [Host](../../apps/urn-engine-demo/src/windows.rs) |
| P1 | The offscreen integration verifies software readback. GPU readback and per-view frame timing need independent coverage. | Trace frame readiness, presentation and screenshot completion separately. Verify stable clipping and pixel output on the native ANGLE path during resize. [Servo screenshot state machine](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/paint/screenshot.rs) |
| P1 | Persistent profiles, downloads and the media pipeline lack end-to-end evidence. | Establish profile ownership, introduce a file broker and use synthetic fixtures for persistence and media capability tests. [Component contracts](component-contracts.md) |

Phase 2 starts with measured compatibility gaps. A successful first load, an inherited implementation or an upstream test result alone is insufficient to close an Urn compatibility gate.
