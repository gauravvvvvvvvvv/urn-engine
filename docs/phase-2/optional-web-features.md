# Optional Servo media and graphics integration experiment

Status: source integration only; Windows build, dependency resolution, runtime verification and security review are pending. Do not merge into the locked native-preview baseline until the new graph and acceptance evidence are reviewed.

## Exact upstream source reviewed

- [Servo libservo manifest](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/Cargo.toml): `media-gstreamer` selects the actual GStreamer backend and bindings; `webgl` and `webgpu` forward to script, painting, and constellation dependencies.
- [Servo media initialization](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/servo.rs): on Windows, the GStreamer backend initializes the plugin inventory beside the current executable, then may fall back to installed plugins. With no media feature, Servo selects its dummy backend.
- [Native servoshell manifest](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/ports/servoshell/Cargo.toml): upstream separately forwards the same feature switches.
- [GStreamer plugin selection](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/gstreamer_plugins.rs), [packaging inventory](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/python/servo/gstreamer.py), [Windows staging implementation](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/python/servo/build_commands.py): runtime library and selected plugin names are pinned together. The new staging helper reads the exact Git objects as data rather than importing or executing the upstream Python packaging code.

No new media backend, codec implementation, or GPU abstraction is invented. The feature switches in urn-engine and urn-engine-demo forward to the pinned upstream library. Existing default features remain unchanged.

## Resolve and build locally

This branch intentionally does not include an invented Cargo.lock. The baseline lockfile does not contain the new GStreamer, WebGL, and WebGPU packages. Use the existing Windows MSVC/LLVM shell and already applied local vendor patches. Review the lock graph before proceeding. The old native preview branch is independent.

```powershell
$env:CARGO_BUILD_JOBS = "1"
# Install the pinned GStreamer 1.22.8 x64 MSVC runtime/development SDK
# separately if unavailable, and configure pkg-config according to the pinned Servo Windows build guide.
cargo metadata --format-version 1 --features "urn-engine-demo/media-gstreamer,urn-engine-demo/webgl,urn-engine-demo/webgpu" > $null
git --no-pager diff -- Cargo.lock
cargo xtask build --features "media-gstreamer,webgl,webgpu,servo-multiprocess,brave-content-blocking"
```

Use offline metadata resolution when dependencies are already cached. Do not perform broad cargo update, bypass TLS or overwrite unrelated local changes. Before a full release, review GStreamer and transitive library security advisories and license obligations; the pinned runtime inventory includes legacy libraries. An installed SDK or a successful build is not evidence of playback.

Stage the resulting demo from its actual build path into a fresh local directory:

```powershell
python scripts/stage-gstreamer.py --exe "<actual urn-engine-demo.exe>" --servo-checkout "<pinned Servo checkout>" --gst-root "<trusted x64 MSVC GStreamer root>"
```

The staging helper does not download anything or infer the executable's compile features. It checks the runtime version, preflights the exact upstream library/plugin list, and records hashes. It does not replace the upstream complete distribution packaging or establish release provenance.

## Local capability fixture

Start the existing loopback server:

```powershell
python -m http.server 8000 --bind 127.0.0.1 --directory tests/fixtures
```

Open `http://127.0.0.1:8000/media-graphics.html` using the staged executable. Click the test button. It checks WebGL clear/readback, WebGPU adapter/device/buffer copy and mapped readback, and actual WAV playback timeline/ended events.

To include video, generate a short synthetic WebM using the local FFmpeg installation:

```powershell
ffmpeg -f lavfi -i "testsrc=size=160x120:rate=15:duration=2" -an -c:v libvpx -pix_fmt yuv420p -b:v 100k tests/fixtures/synthetic-video.webm
```

Use `http://127.0.0.1:8000/media-graphics.html?video=1`. Do not commit the generated file. Confirm audible audio and displayed video manually; timeline events alone do not establish correct output. Unsupported, failed and not-run checks remain distinct. Repeat with the unchanged dummy-media baseline, keeping build profile, fixture and hardware constant.

## Remaining acceptance gates

- Real Windows compilation with the revised lockfile and all local IPC patches.
- GStreamer runtime/plugin initialization and playback in both single-process and multiprocess mode.
- Actual decoded video pixels, audio output, format/codec matrix, streaming, WebRTC, hardware decode, permissions and fullscreen.
- GPU correctness, GPU resource isolation and loss handling, upstream WPT comparisons, security review and measured performance.
- Complete third-party distribution inventory and updated security audit. No DRM or proprietary codec licensing claim.
- Renderer token confinement remains absent. Use trusted loopback fixtures only.

## Runtime preference integration

The companion engine explicitly opts into IndexedDB when built with persistent-profile, WebGL2 with webgl, and WebGPU with webgpu. These fields exist in the pinned Servo Preferences type and default to false upstream. A persistent-profile build must run the cross-process profile acceptance test (including temporary and distinct-profile isolation) before any storage release claim. WebGL2 and WebGPU still require real GPU readback tests. WebRTC and service-worker preferences remain disabled until their permission, lifecycle and runtime gates are integrated.
