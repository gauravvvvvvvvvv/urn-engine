# Optimization plan

The separate `dev-optimized` profile uses optimization level 1, keeps dev incremental behavior and debug assertions, and omits debug symbols. Its distinct artifact directory preserves the ordinary dev cache. It will compile the dependency graph once, including the native graphics stack. Rough capacity allowance is 15–30 GiB beyond the existing cache. The workstation had 73.28 GiB free on C: before initiating the build.

The first local Windows x64 build completed in 47m 21s using `cargo xtask build --profile dev-optimized --offline -j 4`. The build staged ANGLE with the executable under `target/dev-optimized`.

```powershell
. ./scripts/enter-windows-dev.ps1
cargo xtask build --profile dev-optimized
python -m http.server 8000 --bind 127.0.0.1 --directory tests/fixtures
```

From another shell, run the same fixture against each executable.

```powershell
./scripts/profile-browser.ps1 -Label dev
./scripts/profile-browser.ps1 -Executable target/dev-optimized/urn-engine-demo.exe -Label dev-optimized
```

Add `-SampleGpu` to collect Windows process graphics memory and the busiest matching engine's utilization during a separate idle interval. Page timing fields are present only when the fixture obtains an entry, and can be null on engines without the required paint or navigation timing data.

Keep identical viewport, fixture, CPU/GPU hardware and process environment across runs. Repeat cold and warm measurements alongside pinned servoshell. Measure render timings before touching WebRender scheduling. Profile wake volume and idle CPU before coalescing events. Measure link time and portable cache reuse before switching linkers. Evaluate selective crate optimization, LTO and PGO after the first comparison. Measure resource recovery after closing views and record the longer soak separately from short smoke runs.
