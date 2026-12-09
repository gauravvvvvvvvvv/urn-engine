# Upstream dependencies and integration

| Component | Selected provenance | Boundary |
| --- | --- | --- |
| Servo | v0.8.0, repository revision and published crate versions in [upstream pin](../../upstream/servo.lock) | Document, layout, script binding, Fetch, storage, graphics and embedder protocols |
| Stylo and WebRender | Resolved graph in [Cargo.lock](../../Cargo.lock) | Rust style traversal and compositor. Coordinate display-list changes with Servo. |
| SpiderMonkey | [mozjs release](https://github.com/servo/mozjs/releases/tag/mozjs-sys-v153.6.0-1), DLL/static library configuration and archive SHA-256 in the upstream pin | Native JS ABI reached through Rust bindings. Build and runtimes must use the compatible archive. |
| ANGLE and Surfman | `mozangle` and `surfman` in the lockfile | Windows GLES/EGL frame surfaces and two staged runtime DLLs |
| Networking | rustls and AWS-LC along with Servo Fetch | Preserve certificate verification, origin policy and partition behavior |
| Native host | Winit and Windows SDK bindings in the lockfile | Thread-affine Win32 HWND, input, event loop and DPI |

For a selective update, record the upstream source/revision, crate and native archive checksums, license, rationale, touched API and expected compatibility delta. Test an untouched baseline on the same local fixture. Manage a required backport through a checked-in source override with regression tests and a path back upstream. Review code generation, ABI and packaging changes in the same validation. [Upstream decision](../adr/0001-servo.md)
