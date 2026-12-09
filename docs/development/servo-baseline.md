# Servo baseline on Windows x64

The [upstream pin](../../upstream/servo.lock) points to the Servo v0.8.0 release commit. The [release](https://github.com/servo/servo/releases/tag/v0.8.0) includes upstream Windows x64 binaries, giving us a concrete platform release to reproduce. Servo's published `servo 0.8.0` package identifies the same commit in `.cargo_vcs_info.json`. Use a clean source checkout for servoshell and WPT comparisons. Use exact versions of the published Servo crates from that release and the Urn workspace lockfile for embedding.

## Host

| Component | Observed |
| --- | --- |
| OS | Windows 11 Home, x64, build 26300 |
| CPU and memory | 8 logical processors, approximately 16 GB RAM |
| Graphics | Intel Iris Xe Graphics, driver 32.0.101.7092 |
| Disk | Approximately 124 GiB free on C: at audit |
| Rust | Default Rust and Cargo 1.100.0. Release toolchain `rustc 1.99.1 (58cf8f9c3)`, `cargo 1.99.1 (5f94df478)`, x64 MSVC. |
| Native tooling | Visual Studio 2026 Build Tools with MSVC 14.52.37025 and Windows SDK 10.0.26100.0. The Visual Studio inventory did not report a C++ ATL component. |
| Other tools | Git 2.56.0.windows.3, PowerShell 7.7.0, Python 3.11.9, uv 0.11.27, WinGet 1.29.380 |

## Reproducing the build

Follow the [Servo Windows build guide](https://book.servo.org/building/windows.html) for MSVC, C++ ATL, Windows SDK and upstream bootstrap. Keep the checkout independent from the Urn source tree.

```powershell
git -c core.longpaths=true clone --depth 1 --branch v0.8.0 https://github.com/servo/servo.git servo-baseline
Set-Location servo-baseline
if ((git rev-parse HEAD) -ne '4e136d8ef31b7c4748fbfac606ca463f3efd7537') { throw 'Unexpected Servo revision' }
.\mach.ps1 bootstrap
.\mach.ps1 build -d --locked
```

`--media-stack dummy` is the upstream switch for a no-media build. Use it consistently across a comparison and record the flags. The default upstream media build uses GStreamer 1.22.8 on Windows. The pinned release config uses `clang-cl.exe` and `lld-link.exe`. The Windows bootstrap supplies moztools 4.0 and pulls LLVM, CMake, Ninja and WiX through its WinGet manifest. SpiderMonkey (`mozjs 0.26.13`), FreeType and ANGLE are native components in this release. WiX serves installer packaging.

On MSVC 14.52, use Clang 22 or newer. The Visual Studio 2026 STL rejects Clang 20 with `STL1000` during `glslopt` compilation. The upstream project's own reference build configuration uses Clang 20.1 with a different MSVC installation. Set `LIBCLANG_PATH` to the corresponding x64 LLVM directory and confirm `clang-cl --version` before running Cargo. Check the compiler's resource path with `clang-cl /clang:-print-resource-dir`. Its bundled `include/xmmintrin.h` must be present. A portable Clang installation without these headers left unresolved SSE symbols when linking WebRender.

The pinned `aws-lc-sys 0.46.0` build supports a crate-local C compiler override. If newer clang-cl rejects the HRSS vector intrinsics, select the Visual Studio C compiler for AWS-LC from an x64 developer shell.

```powershell
$env:AWS_LC_SYS_CC = (Get-Command cl.exe).Source
```

Keep LLVM available for the other Servo native dependencies. This override preserves the pinned AWS-LC source and default TLS validation.

The Windows [SpiderMonkey release](https://github.com/servo/mozjs/releases/tag/mozjs-sys-v153.6.0-1) archive was downloaded and checked against the SHA-256 in the upstream pin. Set `MOZJS_ARCHIVE` to the verified local file to let both builds use the same native library without repeating the download.

`cargo xtask build` stages the two ANGLE runtime DLLs beside the debug demo executable. `cargo xtask package` builds the release profile and stages the executable, DLLs, license, notices, lockfile and SHA-256 checksums under a fresh timestamped directory in `target/preview`. Compatibility, performance and security reports remain separate release gates.

## Verification

An unmodified Windows x64 checkout at `4e136d8ef31b7c4748fbfac606ca463f3efd7537` built servoshell in 26m 33s using `cargo build --locked -p servoshell --no-default-features --features default_base` with `CARGO_PROFILE_DEV_DEBUG=0`. Clang 20.1.8 hit `STL1000` under MSVC 14.52. Clang 22.1.8 with matching resource headers and the MSVC override for AWS-LC resolved the native build failures. This records the `default_base` build configuration.

Pinned servoshell rendered the local icon fixture headlessly with its ANGLE DLL directory on `PATH`. The upstream command `uv run --frozen python mach test-wpt -d --processes 1 --log-raw servo-wpt.jsonl tests/wpt/tests/dom/historical.html` reported one test ending `OK`, 80 `PASS` subtests and zero unexpected statuses. A separate run of `tests/wpt/tests/css/css-masking/clip-path/clip-path-circle-001.html` reported `PASS` with the existing fuzzy tolerance and zero unexpected statuses. These WPT workloads do not exercise TLS failure handling. The native baseline also reached the performance fixture's readiness title and exited. Interactive upstream smoke, wider WPT coverage, an Urn WPT comparison and matched upstream performance measurements remain open. [Rendering comparison](../architecture/rendering-compatibility.md) · [Progress](../phase-1/progress.md) · [Local verification](local-verification.md)
