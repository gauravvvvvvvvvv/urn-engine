# URN release readiness — engineering audit, 2026-12-10

**Decision: NO-GO for untrusted browsing, production publication, or a daily-driver claim.** This is a source-level development batch on independent engineering branches, not a combined Windows build. Historical Windows evidence applies only to the previously tested revisions and installed local patches.

## Verified source branches and maturity

| Workstream | Branch | Evidence |
|---|---|---|
| Native engine baseline | engineering/phase1-native-preview | Historical Windows fixture evidence; current remote source and local applied patches must be reconciled |
| Resume without rebuilding | engineering/native-verification-resume | Source implementation; selected existing binary provenance remains unknown |
| Multimedia and GPU | engineering/optional-web-features | Pinned upstream feature forwarding and fixture written; lock resolution/runtime pending |
| Site profiles and layout zoom | engineering/profile-zoom | Source implementation and guarded local vendor patch; cross-process acceptance harness written, not executed |
| Actual renderer gate | engineering/renderer-confinement-gate | Real content-child negative OS fixture written; expected to fail on baseline |
| Broker policy | engineering/renderer-broker-policy | Bounded authorization ledger and regression tests; not wired to OS handle duplication |
| Native browser | urn: engineering/native-browser | Native host port, tabs, URL session, bookmarks/history, file-sink primitive, tests; no new Windows compile |
| Profile browser | urn: engineering/profile-controls | Experimental site profile and page zoom wiring, requires profile engine ancestry/override |
| Release audit | engineering/release-audit | 625-item tracker and inventory generator; two synthetic Python tests passed in Linux (blob f101ad9ebc476b21866c0f2c8a5dd2d8479910ea) |

The [capability tracker](../architecture/capability-tracker.csv) preserves 167 historical entries and now adds 458 detailed targets. Component-level references are not assertions of implementation or complete file-level source review. The new acceptance status cells distinguish unassessed, implemented, test-written, previously verified and actually executed synthetic tests. No individual added target is credited as Windows-verified.

## Required Muse / Windows execution sequence

The existing user's engine directory contains local modifications not available in the remote source view. Preserve them first. Inspect both working trees and current executable processes. Do not clean, force-reset, overwrite a dirty checkout, terminate unrelated processes, or install hosted CI. Keep the existing compiler shell and warm Cargo target. Record the exact working directories, revision and dirty status, Rust/LLVM versions, free disk, and local patch status in the evidence. Do not upload private browsing records or credentials.

From existing engine checkout:

```powershell
git --no-pager status --short
git --no-pager diff --stat
git --no-pager log -1 --format='%H %s'
git fetch origin
. ./scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
cargo xtask doctor
python upstream/patches/phase1-acceptance/verify.py --repo . --stress --audit --native-preview
```

Capture each command's exit code and output plus the generated report.json. Expect engine tests, stress counters and native controls to pass only if actual local changes match the known evidence. CSS masking, actual confinement and advisory failures remain explicit. If the native executable is locked, use the resume branch's `python scripts/verify-native-preview.py --existing-exe "<actual urn-engine-demo.exe>"` after incorporating its verifier change. That verifies only the selected executable, not its current source provenance. Do not replace an existing locked binary unnecessarily.

Integrate source branches into separate locally preserved engineering worktrees/branches, reviewing conflict diffs. The profile branch's engine ancestry must be preserved for the browser build helper, so use a reviewed merge rather than a different-SHA cherry-pick for that integration. Do not merge into main before acceptance. The source branches may conflict in Cargo.toml because they are deliberately independent; reconcile feature declarations and retain the existing local IPC overrides.

### Actual renderer gate and broker policy

Use the broker-policy branch changes with the existing fully applied IPC patches:

```powershell
cargo fmt --all
cargo test --locked -p urn-engine-sandbox broker_policy -- --nocapture
cargo xtask test --features "renderer-confinement-gate,brave-content-blocking" --test renderer_confinement -- --nocapture
```

The policy unit tests should pass if compiled. The confinement gate should fail on the current unrestricted renderer. Do not convert this into a passing test by weakening assertions. Future work requires actual authenticated endpoint and resource ownership, broker-held OS handles, a strictly limited rights table, no raw peer-selected handle/PID authority, token/ACL and job integration, and adversarial resource testing. Passing the policy tests or the synthetic gate alone is not security certification.

### Persistent site profiles and zoom

Use the profile-zoom branch integrated with the existing local IPC overrides:

```powershell
python upstream/patches/profile-isolation/apply.py --repo .
python upstream/patches/profile-isolation/apply.py --repo . --apply
cargo fmt --all
cargo test --locked -p urn-engine --features "persistent-profile,servo-multiprocess" --lib
cargo xtask test --features "persistent-profile,servo-multiprocess,brave-content-blocking" --test profile_persistence -- --nocapture
```

Expected output and failure behavior are in [profile-zoom documentation](https://github.com/gauravvvvvvvvvv/urn-engine/blob/engineering/profile-zoom/docs/phase-3/persistent-profile-zoom.md). The installer must preserve the local lock graph except for its declared package change. Test directories are synthetic. Do not test with an existing personal profile.

### Native browser

From the browser checkout, inspect the local tree, then use the appropriate reviewed branch. The baseline browser needs the original native-preview engine plus existing IPC patches. The profile-controls browser needs the merged profile engine and storage vendor override.

```powershell
git --no-pager status --short
git fetch origin
. ../urn-engine/scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python scripts/build-preview.py --test
python scripts/verify-native-browser.py --exe "<exact staged urn-browser.exe>"
```

Return browser unit test output, staged manifest, and native-results.json. Native checks should include startup, address navigation, back/forward, tab identity, reopening, privileged-address rejection, session persistence, deferred navigation, bookmark toggle and selection, history persistence and clearing. Check physical input, IME, clipboard, native control focus, multi-monitor DPI, and per-tab layout zoom manually on synthetic pages.

### Media and graphics

Use optional-web-features changes in a separate compatible engine build. Follow its [exact SDK, lock resolution and fixture procedure](https://github.com/gauravvvvvvvvvv/urn-engine/blob/engineering/optional-web-features/docs/phase-2/optional-web-features.md). Record actual audio output and decoded video display as well as scripted timeline events and GPU readback. Record unsupported, failure and not-run separately. Preserve the dummy-media baseline for comparison. No DRM or codec redistribution claim.

### Dependency and license inventory

From the release-audit branch integrated with the actual build graph:

```powershell
python scripts/release-inventory.py --self-test
New-Item -ItemType Directory -Path target/verification -Force | Out-Null
cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc --features "urn-engine/servo-multiprocess,urn-engine/brave-content-blocking" | Set-Content -Encoding utf8 target/verification/metadata.json
python scripts/release-inventory.py --metadata target/verification/metadata.json --lock Cargo.lock --output target/verification/license-inventory.json
cargo xtask audit
```

For a profile/media build use its actual feature set instead. The generator reports declared license expressions, local text hashes, package sources, lock checksums and review issues; it does not collect native runtime obligations or provide legal clearance. Review source and license files for all packages; add SpiderMonkey, ANGLE, MSVC redistributables, FreeType, bundled resources, GStreamer and codecs, filter lists, source availability for modified MPL files, any LGPL obligations and signing/update provenance. Re-run vulnerability scanning with the current database. Previously open rsa, libsqlite3-sys and older cookie advisories remain unresolved until independently reviewed or fixed.

### Performance evidence

Historical baseline measurements are documented in [baseline.md](../performance/baseline.md). The prior 1,000 navigation fixture reported 17.37 ms median and 19.83 ms p95; 500 view cycles took 326.4053 ms and 1,000 resize cycles took 5.711 s. These are user-supplied historical debug fixture results, not new measurements or real website benchmarks.

Start a loopback fixture server from the engine checkout:

```powershell
python -m http.server 8000 --bind 127.0.0.1 --directory tests/fixtures
```

In the existing compiler shell, run the current local profiler against exact staged paths. Repeat in alternating order under identical conditions (separate cold/warm groups):

```powershell
./scripts/profile-browser.ps1 -Executable "<baseline exe>" -Label baseline -SampleSeconds 5
./scripts/profile-browser.ps1 -Executable "<candidate exe>" -Label candidate -SampleSeconds 5
```

Capture at least 10 runs per condition, full JSON including executable SHA-256, and note build profile, viewport, process mode and environment. The profiler measures the host process, not total renderer-tree resource usage; collect per-process private bytes and working sets separately. Do not sum shared working sets as unique memory. Null page timing is unavailable, not zero. No new performance superiority claims. Long soak, GPU active workload, input-to-paint, scrolling, sleep/resume, memory pressure and real website compatibility remain pending.

## Complete unresolved release gates by subsystem

- Phase 1: current combined local branch compilation, native input/clipboard/IME/multi-DPI verification, correlated navigation terminal IDs and Stop support; same-tab recovery and unaffected-tab survival; complete authenticated IPC and OS renderer confinement; dependency audit and verified package provenance.
- Phase 2: CSS image/gradient/SVG mask sizing, modes, repetition and composition, broader rendering WPT and cross-engine visual checks; modern HTML, DOM, CSS, forms, accessibility, international text, images, WebGL/WebGPU, JS/Wasm/worker/service-worker/API conformance; real audio/video/streaming, device permission and WebRTC, hardware decode, fullscreen, picture-in-picture; supported format and codec inventory. DRM and proprietary codec availability are unresolved.
- Phase 3: actual Windows token/ACL isolation, per-handle ownership and broker rights/lifetime, resource and network confinement, origin/site isolation; networking matrix (TLS, certificates, DNS, proxies, HTTP versions, WebSocket, cache, auth, CORS/CSP/HSTS/mixed content); reliable permission UI, downloads and uploads; persistent site storage and clear-data semantics, IndexedDB persistence, private contexts, cookie/referrer/fingerprint policies, cosmetic/scriptlet filtering and exceptions; advisory remediation and update trust.
- Phase 4: Windows compile and smoke of actual browser, modern tab strip/vertical tabs/groups/pins/workspaces/search/split views/multiple windows, persistent profiles and crash restoration, richer bookmarks/history management, integrated download manager and MOTW, settings and site permissions, native context menus and file picker, find-in-page, zoom, password manager/vault and autofill, devtools, accessible controls, notifications, fullscreen/PiP, reader mode/sidebar/themes and memory controls.
- Phase 5: matched cold/warm startup, paint/input/scroll/JS/network/CPU/GPU/memory/battery and background-tab performance; endurance, crash and recovery, sleep/resume, network changes, offline, disk/memory pressure, cross-monitor; full licensed runtime inventory, standalone/installer and portable packaging, signed update and executable provenance, reproducible builds and final release review.

No claim of source-level review of all Brave, Vivaldi, Chromium, Gecko, WebKit or proprietary code. Reuse only audited compatible components under their licenses. The tracker is not a completed compatibility audit. The actual renderer and security gates take priority over enabling untrusted websites.


## Follow-up engineering batch — December 10, 2026

No new Windows acceptance results were received in this session. The existing Muse commands remain valid for their original branch heads. Do not interrupt or reset Muse's existing build. The new workstreams are separate except for additive changes on release-audit and renderer-broker-policy.

| Workstream | Source status | Verification status |
|---|---|---|
| [Workspace tabs](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/workspace-tabs) | Native strip with stable IDs, fixed workspaces, move/pin/duplicate, session format v2, history toggle, opt-in native console | Rust and Win32 tests written, not compiled/run here |
| [Credential vault](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/credential-vault) | Windows Credential Manager adapter, exact HTTPS origin and one-use document-bound fill grant; test-only | Synthetic Windows roundtrip and grant tests written; not executed; no production password UI/renderer bridge |
| [Profile IndexedDB](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/profile-indexeddb) | Further pinned source audit shows SQLite path provided through client-storage profile directory; extend actual restart test | Test written, not run; inherited implementation does not prove persistence |
| [Routed broker policy](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/renderer-broker-policy) | Fixed-size request decoder, host-registered directed endpoints, route-bound one-use tickets, revocation | Rust tests written, not run; not an OS broker or a renderer sandbox |
| [Compatibility probe](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/web-compatibility) | Two-origin synthetic CORS, storage, IndexedDB, Wasm, WebGL and WebRTC data-channel fixture | Python HTTP server self-test and JavaScript syntax check passed; browser execution not established |
| [Performance analysis](scripts/compare-performance.py) | Alternating warm-run PowerShell collector, paired comparison and cohort/hash validation | Two synthetic Python tests passed; no Windows timings collected |
| [Preview packaging/installation](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/workspace-tabs/docs/workspace-preview.md) | Deterministic checked ZIP, side-by-side no-overwrite installer, Authenticode verifier | Four synthetic Python tests passed; Windows installer and signature check pending; no certificate or signed artifact |

The four Python source blobs below were checked against the files actually tested in the Linux environment:

- compare-performance.py: 8ac6aaeb0a5654ca880991b810930a2a1f35e431 — 2 tests passed.
- pack-preview.py: dee7c34e7e278eefdc0608107efca5f0ed2da202 — 2 tests passed.
- install-preview.py: f6a8b06c9f00581a2c3474f00e41fc4c4f08634d — 2 tests passed.
- compatibility-probe.py: 278d1a89f66f5d5bee547d9196d7d5b721ff6ab5 — 1 server test passed; Node syntax check passed.

The attempt to load the compatibility fixture in the available Linux Chromium 144 reference browser returned ERR_BLOCKED_BY_ADMINISTRATOR. No browser results were obtained; do not infer compatibility from the server test or change the environment's administrator policy. Rust compiler and Windows runtime are unavailable here. The new source-level Rust tests remain unexecuted. The browser's new duplicate-history and bookmark-state update guards avoid unnecessary native control changes by construction; any CPU, memory or battery benefit is unmeasured.

### Additional local execution after the ongoing baseline run

Use a separate reviewed integration branch or worktree. Retain all original local IPC patches. Do not automatically merge the profile-controls and workspace-tabs branches: each contains edits to the native shell and session model, and conflicts must be reviewed and tested.

Browser workspace and native console:

```powershell
# urn, engineering/workspace-tabs with compatible sibling engine
. ../urn-engine/scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python scripts/build-preview.py --test
python scripts/verify-native-browser.py --exe "<exact staged exe>"
python scripts/pack-preview.py --self-test
python scripts/install-preview.py --self-test
```

Expected new native results: native_workspace_strip_pin_duplicate_and_history_setting, native_workspace_session_snapshot, native_console_capture_isolation_and_clear. Confirm restart restoration using the dedicated v2 synthetic session and manual interaction. The workspace settings are not private browsing.

Credential vault: use the [isolated test instructions](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/credential-vault/docs/credential-vault.md). Run only synthetic credentials; no browser capture or actual autofill.

Profile IndexedDB: merge the follow-up branch into an isolated profile experiment and use the existing guarded storage patch installer only if it is not already applied. Run:

```powershell
cargo xtask test --features "persistent-profile,servo-multiprocess,brave-content-blocking" --test profile_persistence -- --nocapture
```

Expected: PASS: cookie, localStorage and IndexedDB persistence across host restarts, distinct profile isolation, and temporary-storage reset. A same-process database reopen does not establish cross-process durability.

Compatibility (engine web-compatibility branch, with the correct optional-feature build):

```powershell
python scripts/compatibility-probe.py --self-test
python scripts/compatibility-probe.py --exe "<exact staged exe>" --output "<new compatibility.json>"
```

The JSON must report each of seven results individually as PASS, FAIL, or UNSUPPORTED and include the executable SHA-256 and fixture request counts. Any unsupported/failed test is a nonzero exit. This fixture intentionally terminates only the process it launched and is not a graceful shutdown/endurance test. It uses two loopback origins, no external ICE servers, no personal profile, and no real credentials.

Performance (release-audit branch, PowerShell 7):

```powershell
python scripts/compare-performance.py --self-test
./scripts/run-matched-performance.ps1 -Baseline "<baseline exe>" -Candidate "<candidate exe>" -Output "<new samples.json>" -Pairs 10 -Machine "<machine label>" -Viewport "<matched viewport>" -ProcessMode multi
python scripts/compare-performance.py --input "<samples.json>" --output "<new summary.json>"
```

Start the existing loopback performance fixture server first. The runner clears session/library/site-profile/filter environment variables for the duration and restores them afterwards. It alternates order, records hashes and rejects mixed cohorts. Machine, viewport and actual selected process mode require operator verification; this does not measure total renderer-tree resources. Cold-start runs need independently controlled OS caches. The tool preserves null metrics and does not establish a performance win without real data.

Package/installation/signature commands are in the [workspace preview notes](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/workspace-tabs/docs/workspace-preview.md). Use a trusted expected ZIP hash and a fresh installation root. No automatic executable launch, default browser change or signing key provisioning. The native signature verifier is source only; the publisher identity and certificate must be independently authorized.

### Outstanding gates after this batch

The workspace implementation does not provide split view, multiwindow transfer, drag reorder, custom workspace names or the final custom tab chrome. The engine's Session currently uses one active view and one rendering surface; split view requires multiple view/surface ownership, hit testing, coordinate transforms and presentation correctness. A static screenshot of another view is not split rendering. The native console is not a DOM inspector, debugger, network inspector or JavaScript evaluator.

The credential vault remains disabled in the browser because renderer confinement and trusted document identity are prerequisites. Storage work does not establish a complete private browser profile, encrypted site data, cross-site process isolation, migration, crash durability or secure deletion.

The exact Servo layout source still marks mask-image and mask-border-source integration as TODO, and current display-list clip creation only handles rectangles and rounded rectangles. A real mask implementation must integrate resource-backed alpha/luminance masks with stacking-context isolation, coordinate spaces, resource lifetime, compositing and the existing pixel gate. Do not special-case the fixture or replace a mask with clip-path. CSS masking, broader WPT execution, media codecs, hardware GPU/WebRTC verification, real-site compatibility and full conformance remain unresolved.

Routed IPC authorization is not a Windows transport implementation. Remaining security work includes authenticated per-endpoint peer lifetimes, OS handle ownership and least rights, broker-owned resource leases, token/ACL launch, cleanup on crash, and actual renderer tests. No unrestricted PROCESS_DUP_HANDLE grant is acceptable as a workaround.

Production installer/uninstaller UX, signed update chain, dependency/advisory remediation, complete license clearance, real endurance and resource-tree/battery measurements and release certification are all still open.

**Release decision remains NO-GO.** The new code and tests are committed, but the integrated browser has not been compiled or verified on Windows in this session. No feature is marked release-ready merely because a source path or acceptance fixture exists.


### WPT comparison tooling

The web-compatibility branch also contains [compare-wpt.py](https://github.com/gauravvvvvvvvvv/urn-engine/blob/engineering/web-compatibility/scripts/compare-wpt.py), using the WPT runner's `--log-wptreport` result format ([upstream report source](https://github.com/web-platform-tests/wpt/blob/master/tools/runner/report.py), [WPT expectation documentation](https://web-platform-tests.org/tools/wptrunner/docs/expectation.html)). It compares actual per-test and per-subtest status, not expected-failure metadata, and rejects mismatched test revisions/OS and ambiguous duplicate results. Missing and skipped results are not counted as passes or improvements.

```powershell
python scripts/compare-wpt.py --self-test
python scripts/compare-wpt.py --baseline "<baseline wptreport.json>" --candidate "<candidate wptreport.json>" --output "<new comparison.json>"
```

Two synthetic tests passed locally; Git blob 93b6c759b85f074bea98018ed8e852e735572266 matches the tested file. Total for this follow-up batch: nine Python tests passed and one Node JavaScript syntax check passed; no new Windows, URN or WPT browser run. Use a common pinned WPT revision, explicit selection and matched environment; the comparator does not launch WPT or measure flaky results, and unchanged failures are still failures for release acceptance.
