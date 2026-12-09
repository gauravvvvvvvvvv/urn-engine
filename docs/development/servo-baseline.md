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

On MSVC 14.52, use Clang 22 or newer. The Visual Studio 2026 STL rejects Clang 20 with `STL1000` during `glslopt` compilation. The pinned upstream CI uses Clang 20.1 with a different MSVC installation. Set `LIBCLANG_PATH` to the corresponding x64 LLVM directory and confirm `clang-cl --version` before running Cargo.

## Verification

The source SHA and toolchain pin have been checked. The unmodified servoshell build attempt reached native dependency compilation and failed with `STL1000` under Clang 20.1.8 and MSVC 14.52. A retry requires compatible LLVM and native dependencies. Native window, Servo tests, WPT and baseline measurements require separate observed runs. See [progress](../phase-1/progress.md).
