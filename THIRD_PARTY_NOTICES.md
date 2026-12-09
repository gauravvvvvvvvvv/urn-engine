# Third-party components

Urn Engine uses Servo v0.8.0, copyright The Servo Project Developers, under MPL-2.0. Urn's lockfile identifies the components used by the build. [Servo license](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/LICENSE)

The rendering foundation includes Stylo, WebRender, SpiderMonkey through mozjs, ANGLE, FreeType and native Windows SDK bindings. Their respective upstream licenses and notices apply. [SpiderMonkey bindings](https://github.com/servo/mozjs) · [ANGLE notices](https://chromium.googlesource.com/angle/angle/+/refs/heads/main/LICENSE) · [FreeType license](https://freetype.org/license.html)

GStreamer applies to the full upstream media configuration. Urn's initial embedding build uses Servo's dummy media backend. Build and verify the full distribution inventory before preview packaging.
