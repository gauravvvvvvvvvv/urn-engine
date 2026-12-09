# Third-party components

Urn Engine uses Servo v0.8.0, copyright The Servo Project Developers, under MPL-2.0. Urn's lockfile identifies the components used by the build. [Servo license](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/LICENSE)

The rendering foundation includes Stylo, WebRender, SpiderMonkey through mozjs, ANGLE, FreeType and native Windows SDK bindings. Their respective upstream licenses and notices apply. [SpiderMonkey bindings](https://github.com/servo/mozjs) · [ANGLE notices](https://chromium.googlesource.com/angle/angle/+/refs/heads/main/LICENSE) · [FreeType license](https://freetype.org/license.html)

GStreamer applies to the full upstream media configuration. Urn's initial embedding build uses Servo's dummy media backend. Build and verify the full distribution inventory before preview packaging.

Optional network content filtering uses [Brave adblock-rust v0.13.6](https://github.com/brave/adblock-rust/tree/v0.13.6), MPL-2.0. See [license](https://github.com/brave/adblock-rust/blob/v0.13.6/LICENSE) and docs/architecture/brave-content-blocking.md. User-supplied filter lists have their own licenses and are not bundled.

The Windows IPC transport is adapted from [Servo ipc-channel 0.23.1](https://github.com/servo/ipc-channel/commit/7448f0ef5cf2754043518f40eacdc9c3eb00c728), MIT OR Apache-2.0. Preserve the upstream license files in the vendored source and development distribution inventory. Native controls use Windows and winit; browser command conventions follow the pinned Servo reference host ([gui.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/ports/servoshell/desktop/gui.rs)). No proprietary browser code is included.
