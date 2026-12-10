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
| Release audit | engineering/release-audit | 652-item tracker and inventory generator; two synthetic Python tests passed in Linux (blob f101ad9ebc476b21866c0f2c8a5dd2d8479910ea) |

The [capability tracker](../architecture/capability-tracker.csv) preserves 167 historical entries and now adds 485 detailed targets. Component-level references are not assertions of implementation or complete file-level source review. The new acceptance status cells distinguish unassessed, implemented, test-written, previously verified and actually executed synthetic tests. No individual added target is credited as Windows-verified.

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


## Further engineering batch — December 10, 2026

The existing Muse baseline run was not interrupted. New source branches deliberately avoid modifying main or the earlier acceptance branches. The new split and diagnostics branches are stacked; the signed update verifier and endurance runner remain independent. No current Windows execution evidence has been received.

| Workstream | Implemented | Compiled / tested | Windows-verified | Release-ready |
|---|---|---|---|---|
| [Auxiliary rendering surfaces](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/auxiliary-surfaces) | Separate Servo rendering contexts, ownership, visibility, presentation and focus | Rust acceptance written; not compiled or executed | No | No |
| [Split pane](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/split-pane) | Native second child, own address, independent input/IME and resize | Geometry test and native smoke written; not compiled or executed | No | No |
| [Request diagnostics](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/request-diagnostics) | Opt-in origin-only request metadata; pinned Servo cache/cookie/Web Storage management | Redaction and loopback storage tests written; not compiled or executed | No | No |
| [Settings/temporary process](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/settings-diagnostics) | Native settings panel, destructive-action confirmation, bounded request transcript, separate temporary host | Native smoke and isolation checks written; not executed | No | No |
| [Signed update verification](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/signed-update-verification/scripts/verify-update.py) | Offline Ed25519 manifest verification, pinned SPKI fingerprint, size/hash, channel/platform and supplied sequence check | Three synthetic cryptographic tests actually passed in Linux; OpenSSL 3.5.5 | No | No |
| [Endurance runner](scripts/run-endurance.py) | Foreground DOM/render heartbeat, per-process CPU/private/RSS telemetry, graceful close and observed child cleanup | Two synthetic protocol/accounting tests actually passed in Linux | No real browser soak | No |

Exact tested Git blobs:
- verify-update.py: 26bb352510d1772925f752918ec60c6164501c45 — 3/3 synthetic tests passed, using ephemeral test keys only; keys were not committed.
- run-endurance.py: a7543c196e6629e08d9f37fb68bc41b443baa7cf — 2/2 synthetic tests passed.

No Rust compiler or Windows runtime was available in this environment. The Python tests are not browser behavior evidence. No new real-site, rendering, sandbox, WPT, multimedia or performance result is claimed.

### New acceptance commands (after the existing Muse run)

Preserve local modifications and previously applied IPC overrides. Use a reviewed integration branch/worktree rather than replacing or resetting the active working directory. The stacked engine branches descend from the native-preview baseline; the profile-indexeddb, optional media and broker branches are separate and have not been merged. Do not lose their local fixes when integrating.

For the engine diagnostics branch (which includes auxiliary surfaces):

```powershell
. ./scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
cargo fmt --all
cargo xtask test --features "servo-multiprocess,brave-content-blocking" --test offscreen -- --nocapture
```

Expected additional markers are URN_AUXILIARY_SURFACES=PASS (distinct live views at 320x240 and 180x120, separate colors, hide and destruction) and URN_REQUEST_DIAGNOSTICS_AND_WEB_STORAGE_CLEAR=PASS (real resource observation, disabled recording, synthetic cookie/localStorage/sessionStorage deletion). The test intentionally requires actual pixels, not two static snapshots fabricated by the host. A context creation failure or mismatch is a failing acceptance, not a completed split implementation.

For the settings-diagnostics browser (which includes split-pane and workspace-tabs):

```powershell
. ../urn-engine/scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python scripts/build-preview.py --test
python scripts/verify-native-browser.py --exe "<exact staged urn-browser.exe>"
```

The engine checkout must contain the browser engine.lock minimum revision and the new engine tests. Additional expected native smoke names:
- native_split_independent_navigation_and_close
- native_settings_request_diagnostics
- native_temporary_host_does_not_restore_or_write_normal_browser_state

The native fixture verifies secondary requests and primary identity, not GPU pixels; the engine offscreen test verifies independent pixel contexts. Windows native dual-ANGLE-surface presentation, physical focus/keyboard/mouse/IME, accessibility, repeated split open/close and multi-monitor DPI require separate actual acceptance. The right pane is a companion view, not part of the tab/workspace session; no tab transfer, adjustable divider, or independent full toolbar. The native UI remains development chrome.

The settings panel explicitly confirms clearing the HTTP cache or known-site cookies/local/session Web Storage. Pinned source: [Servo network manager](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/network_manager.rs), [site data manager](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/site_data_manager.rs), [web resource request](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/shared/embedder/lib.rs). Clearing is requested, not claimed complete; IndexedDB, Cache API, HSTS, auth cache, disk backups and secure erasure are not covered. Request metadata contains origin and method/redirect/main-frame/host-policy flags only. It does not report response status, bytes, actual network timings or all requests, and must not be treated as a full network inspector. Closing the console disables observation and clears transcripts.

Temporary window starts a separate host with no normal session/library files and no history recording. Its engine branch currently uses temporary storage only; it is not merged with the persistent profile engine. It is not a complete private browsing implementation, site isolation, anonymity or a sandbox. Test only synthetic data. Private profile disposal, OS traces, crash cleanup and persistent-profile branch integration remain unresolved.

### Endurance evidence

On Windows x64 in a foreground controlled environment with a reviewed psutil installation, run:

```powershell
python scripts/run-endurance.py --self-test
python -c "import psutil; print(psutil.__version__)"
python scripts/run-endurance.py --exe "<exact baseline staged exe>" --seconds 1800 --interval 5 --max-gap 15 --mode multi --output "<new baseline-soak.json>"
python scripts/run-endurance.py --exe "<exact candidate staged exe>" --seconds 1800 --interval 5 --max-gap 15 --mode multi --output "<new candidate-soak.json>"
```

Keep machine, power state, viewport, actual selected process mode and foreground condition matched. The loopback page rebuilds 256 DOM nodes, crosses two animation frames, and sends a checked sequential heartbeat. The runner records cumulative CPU times, private bytes when available, and per-process RSS (summed RSS is not unique memory). A successful run requires continuing heartbeats, graceful exit and no surviving observed descendants. Sampling may miss short-lived processes; process count does not certify renderer isolation. Missing private bytes remain null. No measured resource or battery optimization is claimed. Repeat matched runs and separately measure GPU/battery, idle and background tab behavior.

### Signed update preparation

On a trusted local machine with OpenSSL 3:

```powershell
python scripts/verify-update.py --self-test
python scripts/verify-update.py --manifest "<canonical signed JSON>" --signature "<64-byte detached signature>" --key "<approved publisher public PEM>" --key-sha256 "<independently trusted SPKI SHA-256>" --installed-sequence <trusted-installed-sequence> --channel preview --package "<exact candidate ZIP>" --output "<new verification.json>"
```

The verifier accepts a canonical JSON manifest with format, channel, platform, sequence, version, filename, size and sha256. It checks an independently supplied Ed25519 public-key fingerprint, the actual signature and exact package content, rejects rollback relative to the trusted supplied sequence, and does not install anything. The key fingerprint and sequence must come from protected trusted configuration, not the downloaded manifest. An isolated verifier is not a complete updater; trusted persistent anti-rollback state, expiry/freeze protection, key rotation/revocation, OS package trust, atomic install/rollback, TOCTOU-safe handoff, installer/uninstaller UX, publishing pipeline and distribution approval are still required. No production certificate/key, signature or publication was made.

### Remaining priorities and no-go

- Phase 1: No actual OS handle broker or restricted renderer launch was added in this batch. The earlier routed policy is not transport authentication. Real crash isolation, bootstrap timeout recovery, resource lease cleanup, authenticated attachment ownership, OS token/ACL sandbox and same-site/cross-site process boundaries remain open.
- Phase 2: CSS mask compositor implementation, broader WPT execution, codecs, actual multimedia/WebRTC/GPU compatibility remain unresolved. No masking patch is claimed. Prior fixture and WPT comparison tooling remain available.
- Phase 3: Limited clear-data controls and a separate temporary host are implemented at source level, not complete private profiles or site isolation. Persistent IndexedDB verification is still pending. Servo's pinned WebResourceLoad interception is a pre-response replacement API; InterceptedWebResourceLoad sends an alternate body into Servo, not the original response out of it. Do not miswire it as a download callback or re-fetch authenticated downloads with a separate client. Real response-stream integration, consent/destination selection, cancellation, Mark-of-the-Web/quarantine and operational downloads are still unfinished.
- Phase 4: Split surface and settings/diagnostics implementations require compile and Windows acceptance. Full custom chrome, tab transfer and resizable divider, secure autofill bridge, password UI, DOM and full network/JS inspectors, complete preferences and accessible controls remain open. The earlier vault stays test-only.
- Phase 5: New endurance and signature-verification tools passed synthetic tests only. Real matched resource/performance runs, battery optimization, production installer, signed update deployment, publication and full license/advisory review remain open.

**NO-GO remains the release decision.** The 633-row tracker records evidence level, not percentage completion. No untrusted browsing or production publication approval is implied.


## Further integration batch — December 10, 2026

The existing Muse run remains independent; no current Windows evidence has been received. New branch heads retain the previous development baseline and separate unverified experiments. Main was not modified.

| Workstream | Implementation evidence | Compilation / test execution | Windows-verified / release-ready |
|---|---|---|---|
| [DOM outline engine](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/dom-outline) | Fixed Servo evaluation callback, bounded tag-only outline and host validation, correlated request IDs | Rust unit and actual Servo acceptance written, not compiled/run | No / No |
| [Inspector and layout browser](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/inspector-and-layout) | Native DOM outline command, 25–75% adjustable pane geometry, copy active URL to right | Rust/native tests written, not executed | No / No |
| [Profile/DOM integration](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/profile-dom-integration) and [profile inspector browser](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/profile-inspector) | Ported persistent profile storage API/guarded override/test and engine zoom support onto combined source, normal-host selection, temporary host refuses normal profile, dedicated TEMP/TMP root | Rust and native cleanup acceptance written; no integrated build | No / No |
| [Typed autofill coordinator](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/credential-vault) | Test-only vault-to-typed-port control flow, exact origin, document/form/field IDs, explicit consent and repeated checks | Mock-port tests written; no compilation or actual form mutation | No / No |
| [Download stream receiver](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/download-stream-receiver) | Test-only original-response stream receiver, ordered offset/byte/stream caps, cancel and trusted EOF, Windows zone marker before hard-link publication | Rust and Windows ADS tests written; no actual response connection | No / No |
| [Mask reference](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/mask-reference) | Test-only coverage/composition arithmetic; opt-in real compositor fixture/pixel gate | Rust tests written; no actual GPU/compositor execution | No / No |
| [Signed preview installation](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/signed-update-verification) | Existing signature verification integrated with checksum installer, exclusive lock, persisted sequence reservation and no activation | 3 synthetic Python/OpenSSL tests executed and passed in Linux | No / No |

The exact tested signed-installer blob is 96ee1464f5a13a1102aa21e59088a3f53c02d265. Its dependency files matched the previously tested blobs: pack-preview.py dee7c34e7e278eefdc0608107efca5f0ed2da202; install-preview.py f6a8b06c9f00581a2c3474f00e41fc4c4f08634d; verify-update.py 26bb352510d1772925f752918ec60c6164501c45. Synthetic private keys existed only in temporary test directories and were not committed. Rust compiler and Windows runtime are unavailable in this session. No new real browser result, compilation, performance improvement or security certification is claimed.

### New local acceptance

Preserve the existing working trees, local IPC overrides and warm target. The profile-dom-integration branch carries forward profile-indexeddb source changes without merging its original commit ancestry; compare the ported files against existing local changes. Do not reapply an already installed vendor patch or overwrite a dirty tree. The browser build helper checks the sibling engine revision and vendor paths, but the browser root Cargo manifest also needs a reviewed servo-storage patch pointing to the same local vendor directory. Inspect its Cargo.lock delta, and only use --refresh-lock if reconciliation is required. No hosted CI is needed.

Engine profile and inspector acceptance (in a compatible reviewed engine checkout):

```powershell
. ./scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python upstream/patches/profile-isolation/apply.py --repo .
# Only if the dry run confirms the storage override is absent and correct:
python upstream/patches/profile-isolation/apply.py --repo . --apply
cargo fmt --all
cargo xtask test --features "persistent-profile,servo-multiprocess,brave-content-blocking" --test offscreen -- --nocapture
cargo xtask test --features "persistent-profile,servo-multiprocess,brave-content-blocking" --test profile_persistence -- --nocapture
```

Expected extra marker: URN_DOM_OUTLINE=PASS, in addition to prior auxiliary surface and Web Storage tests. The profile test requires committed cookies, localStorage and IndexedDB across independent host processes, and temporary reset. Browser profile-inspector requires the corresponding engine minimum revision from engine.lock.

```powershell
. ../urn-engine/scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python scripts/build-preview.py --persistent-profile --test
python scripts/verify-native-browser.py --exe "<exact staged urn-browser.exe>"
```

Use only a new synthetic dedicated profile directory for manual normal-profile navigation. The temporary-host fixture creates an isolated parent directory, supplies TEMP/TMP, and requires it to be empty after graceful exit. The new host sets its own TEMP/TMP before Servo initializes and removes only the root it created. This does not guarantee all storage is located inside the root, cleanup after a crash, secure erasure, or anonymity. The cleanup returns failure if the root cannot be removed. Site isolation and protected OS profile boundaries are not established. The normal profile feature requires the storage override to preserve separate public/private service directories.

The DOM outline calls pinned [WebView::evaluate_javascript](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/webview.rs) with fixed source. The result is limited and validated; page-controlled JavaScript can spoof it, delay it or otherwise interfere. It is not a privileged DOM actor and never serves as trusted autofill metadata. No network response inspector or JS debugger was implemented. Split controls change the left width in five-percentage-point steps and copy the selected tab URL; they do not drag a divider or move a live WebView, its navigation history, form contents or renderer state.

### Credential delivery and original-response downloads

Run the isolated tests on their own compatible browser branches. Do not enable real credentials or real external downloads in the current preview.

```powershell
# credential-vault branch
cargo test -p urn-browser --locked fill_coordinator_tests -- --nocapture
# download-stream-receiver branch
cargo test -p urn-browser --locked download_receiver -- --nocapture
cargo test -p urn-browser --locked download_sink -- --nocapture
```

The credential coordinator invokes a native-host-supplied confirmation function, validates exact HTTPS origin and form/field identities before reading, rechecks after reading, and delivers a typed secret to a trusted port that must atomically revalidate at mutation. Only a synthetic port is implemented. Actual Servo trusted document/field IDs, a confined transport, typed form mutation and real native user-consent integration remain missing. A filled normal input is visible to authorized page script; the safety claim is that credentials are not interpolated into executable page source, logged or exposed to unrelated origins. Renderer confinement remains a prerequisite.

The download receiver is implemented on a separate test-only branch. It accepts only host-approved streams, rejects partial HTTP 206 until range resume is deliberately implemented, verifies sequential offsets, chunk size, declared decoded length (when known), trusted EOF and byte budget, cancels failed streams, and marks the staged file with the Internet-zone ADS before no-replace publication. Actual NTFS hard-link/ADS behavior, Windows Attachment Manager policy, scanning and file-picker consent remain unverified.

Exact pinned Servo API boundary: [WebResourceLoad / InterceptedWebResourceLoad](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/webview_delegate.rs) can replace the incoming response; it does not expose the original response body. The original fetch task uses [FetchTaskTarget and FetchResponseMsg](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/shared/net/lib.rs) with process_response, process_response_chunk and process_response_eof. The required upstream change is a trusted navigation/attachment decision at response headers, routing the SAME original fetch task to a bounded host-approved consumer instead of its normal content consumer, propagating cancellation and trusted EOF, with resource IDs bound to a committed view and no renderer-selected paths. Do not treat InterceptedWebResourceLoad.send_body_data as received bytes or re-fetch authenticated requests through a separate HTTP client. This batch supplies the host consumer but does not patch the upstream routing.

### CSS mask reference and real compositor acceptance

On the mask-reference branch after the guarded storage override is verified:

```powershell
cargo test --locked -p urn-engine mask_reference --lib -- --nocapture
$env:URN_REQUIRE_MASK_COMPOSITOR = "1"
cargo xtask test --features "persistent-profile,servo-multiprocess,brave-content-blocking" --test offscreen -- --nocapture
Remove-Item Env:URN_REQUIRE_MASK_COMPOSITOR
```

Reference code evaluates alpha/luminance coverage and directional Porter-Duff layer operations, applying mask coverage once to a premultiplied isolated group. It does not resolve actual CSS images, tiling, SVG, color spaces, layout or GPU resources. The new opt-in pixel gate checks distinct alpha/luminance behavior, add/subtract/intersect/exclude and group opacity using real rendered content. Expected marker for a complete implementation is URN_MASK_COMPOSITOR=PASS; current baseline is expected to fail because the compositor integration is absent. Do not weaken the gate or count reference arithmetic as a browser implementation.

### Signed installation and ceremony

Use the [update trust and key ceremony notes](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/signed-update-verification/docs/update-key-ceremony.md). Three synthetic tests were executed locally. The installer takes a previously approved publisher fingerprint, verifies the preview channel signature and package, reserves a monotonic sequence in the trusted install directory, then rechecks the archive during side-by-side installation. Existing locks block; failed extraction burns the sequence intentionally. It does not launch a binary, update the active version, install stable, or supply a production key. Protected Windows state/ACL, crash durability, metadata expiry/freeze resistance, root rotation/revocation, signed production installer and publishing require independent review. No production key ceremony was executed.

### Release decision

**NO-GO.** The tracker now contains 641 acceptance targets. Source-level improvements and three executed synthetic installer tests do not establish daily-driver readiness. Actual Windows confinement, authenticated OS handle brokering, site process isolation and real crash recovery remain open. The integrated download and autofill endpoints, privileged DOM/network debugger, true drag divider/tab transfer, actual CSS mask compositor, verified WPT/media/codec compatibility, Windows profile cleanup, real performance/endurance results and production installer/publication remain unresolved. No untrusted browsing or public release is approved.


## Native divider, cleanup supervision and broker leases — December 10, 2026

The existing Windows acceptance run is not interrupted. Main is unchanged. No new Windows results have been received. Source-level changes are on independent engineering branches.

| Workstream | Source implementation | Compiled / executed | Windows-verified | Release-ready |
|---|---|---|---|---|
| [Native mouse divider](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/divider-drag) | Dedicated native gutter with mouse capture, resize cursor and clamped physical-coordinate geometry | Rust geometry test written; not compiled or run | No | No |
| [Temporary-session supervisor](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/divider-drag/crates/urn-browser/src/temporary_root.rs) | Independent outer scratch owner, child status and cleanup after host exit | Windows crash-cleanup acceptance written; not executed | No | No |
| [OS handle leases](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/os-handle-leases) | Register the previously unregistered routed-policy module, retain exact launcher-owned process handles, broker-opened read-only files and explicit-rights DuplicateHandle, kernel named-pipe client identity binding | Rust and synthetic same-process Windows tests written; not compiled or run | No | No |
| [Installer snapshot hardening](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/signed-update-verification/scripts/install-preview.py) | Copy-and-hash bounded archive snapshot; extract verified bytes; strict duplicate-field parsing and direct symlink/reparse rejection | Four direct installer and three signed installer tests actually passed on Linux | No | No |

Tested installer Git blob: 08f3691b9ea9815803477c6b890149592833d3e4. The seven tests include the source mutation after snapshot check, input size cap, duplicate manifest fields, symlink rejection, normal install, traversal rejection, signed installation and rollback/failure checks. The signed installer still trusts its dedicated local state directory; this is not a hostile-local-user boundary. Archive snapshotting requires extra disk space (maximum compressed archive snapshot 8 GiB + 16 MiB) and is not power-loss or ACL certification. The previous seven-test count refers to executions in this batch, not seven newly authored test cases.

### Windows acceptance commands

Browser branch engineering/divider-drag extends profile-inspector and uses the same reviewed sibling engine and storage override. Preserve all local overrides; do not reset or overwrite the existing working trees.

```powershell
. ../urn-engine/scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python scripts/build-preview.py --persistent-profile --test
python scripts/verify-native-browser.py --exe "<exact staged urn-browser.exe>"
python scripts/verify-temporary-supervisor.py --exe "<exact staged urn-browser.exe>"
```

The supervisor test needs a reviewed psutil installation and an isolated Windows test environment. It starts the exact staged executable with --temporary-supervisor, verifies its direct temporary-window child and nested scratch root, writes a synthetic marker, terminates only that child, requires nonzero supervisor exit and an empty scratch parent, and verifies that inherited normal-state sentinels were untouched. Expected marker: URN_TEMPORARY_SUPERVISOR_CRASH_CLEANUP=PASS with executable SHA-256. The test deliberately disables multiprocess mode to isolate host cleanup. It does not establish cleanup after simultaneous supervisor crash or surviving renderer descendants, complete private browsing, secure erasure, or site isolation.

Manual mouse acceptance: open a split pane on two trusted local pages, drag the gutter left and right, check 25–75% bounds, verify both live views remain visible and interactive, release outside the gutter, close during drag, reopen, test DPI scaling and compare with width buttons. Geometry regression test: drag_coordinate_is_bounded_and_dpi_independent. No native visual result or actual tab transfer is claimed.

Engine branch engineering/os-handle-leases:

```powershell
. ./scripts/enter-windows-dev.ps1
cargo test --locked -p urn-engine-sandbox --lib -- --nocapture
```

Expected: existing policy tests, routed frame tests, actual_readonly_handle_and_one_use_ticket, non_pipe_handles_cannot_authenticate. The OS test uses two logical peers in the same process, duplicates a synthetic read-only regular file, verifies reads work and writes fail, and rejects unauthorized rights and replay. It does not demonstrate cross-process or sandbox isolation. The broker uses the process handle from ContentProcess, not a renderer-supplied PID; a connected pipe's kernel-reported client PID is compared to the retained live process object before dispatch. Pipe creation with restrictive ACL and PIPE_REJECT_REMOTE_CLIENTS, actual authenticated reads/replies and backpressure, separate-process test, pipe/section object support, failure-triggered job termination, lifecycle revocation and restricted renderer launch are still open. Never connect a renderer to this prototype by granting it unrestricted PROCESS_DUP_HANDLE or trusting an arbitrary HANDLE number.

Signed preview branch:

```powershell
python scripts/install-preview.py --self-test
python scripts/install-signed-preview.py --self-test
```

Expected: 4 direct installer tests and 3 signed integration tests. No production key, active-version change, signing or publication. Windows root ancestry/reparse races, filesystem permissions, transaction durability and production installer/uninstaller remain open.

### Unresolved upstream interfaces

Pinned Servo revision 4e136d8ef31b7c4748fbfac606ca463f3efd7537 was inspected again. [Fetch implementation](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/fetch/methods.rs) calls FetchTaskTarget::process_response, process_response_chunk and process_response_eof on the original fetch target. [Resource-thread dispatch](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/resource_thread.rs) supplies a FetchChannels::ResponseMsg callback, while pre-response interception cannot take ownership of original response bytes. A real download implementation must route the original navigation response through a trusted attachment/consent decision and a bounded consumer, including cancellation and decoded-length semantics; this batch did not change the upstream routing.

The pinned [DevTools server](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/devtools/lib.rs) already has DOM, debugger, source, breakpoint and network-event actors. It listens on TCP, accepts a short token as a permission-prompt bypass, and traces complete control messages that may include sensitive data. It must not be enabled as a shortcut on the unsandboxed browser. A reviewed local-only authenticated/consented transport, metadata redaction and bounded response handling are prerequisites. The existing DOM outline remains page-derived diagnostics, not trusted document identity. No new debugger or network response UI is claimed.

The credential coordinator still lacks a trustworthy native typed form mutation endpoint; the page-script evaluator cannot safely substitute for a trusted committed-document service. CSS mask arithmetic is still only a test reference; no display-list/WebRender mask resource integration was made. Site-process isolation, live WebView dragging and complete private profile disposal remain open.

**Release decision: NO-GO.** 646 tracked targets are not a completion percentage. No new browser-level Windows evidence, actual renderer confinement, cross-process broker certification, integrated downloads, secure form fill, CSS masking, full devtools, WPT/media compatibility or production release is claimed.


## Original-response diagnostics and profile reuse boundary — December 10, 2026

Existing Muse acceptance remains independent. No new Windows results were received. The following branches contain actual pinned upstream source transformations and host integration, rather than a new substitute network stack.

| Workstream | Implementation | Compiled / tests executed | Windows verified / release ready |
|---|---|---|---|
| [Original fetch response metadata](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/response-metadata) | Guarded patch inserts an opt-in bounded metadata collector at both actual FetchTaskTarget EOF call sites; Session exposes drain and enable APIs | Three unique anchors verified against pinned source; two synthetic installer tests passed; Rust uncompiled | No / No |
| [Native response inspector](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/response-inspector) | Separate labeled process-wide response transcript, bounded host log, existing opt-in network toggle and clearing on close; feature-aware build/staged acceptance | Native 200-status test and engine 404-status/redaction fixture written; not compiled or executed | No / No |
| [Profile-aware event-loop boundary](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/profile-loop-boundary) | Patch records profile class on EventLoop; partitions existing domain reuse key by private flag, checks inherited loop profile, preserves private flag on crash replacement | Sixteen anchors verified against pinned source; two synthetic installer tests passed; Rust uncompiled | No / No |

Four Python patch-installer tests passed locally. Exact committed Git blobs: response-metadata/apply.py 54311cae2df7dd5109dadd9c86f241c80f72874c; profile-loop-boundary/apply.py fa1c454da3f233c46d50f1fa41d90fa3425691e5. The initial response installer test fixture had overlapping synthetic anchors; corrected before commit and both tests rerun successfully. Neither patch was compiled or applied to Muse's local vendor. Anchor verification is not Rust execution or security validation.

The response collector stores origin (up to 512 characters), numeric status, decoded-body byte count if already available, and completion flag. It never copies response bodies, request headers, response headers, URL path, query, user information or status message. It holds at most 256 entries, reports dropped old entries, and the browser keeps a bounded separate transcript. Diagnostics are process-wide and can include background requests and completions from requests initiated before recording was enabled; this is deliberately not per-tab attribution. The implementation observes the existing final response object rather than diverting bytes. It does not expose a DevTools TCP listener, capture authenticated download bytes or change request delivery. Review the lock scope around the existing response body and run the actual completion gate before use. Recording is disabled by default and not offered in the temporary UI.

The existing constellation groups same registered-domain event loops within a browsing-context group, in part for legacy document.domain semantics. This patch adds a separate private/public key and checks the retained event loop's profile before reusing it on the selected new-pipeline and inherited about:blank/srcdoc paths. Crash replacement reads the existing context's private flag. This is not origin-bound OS process allocation: already-spawned pipelines, auxiliary contexts, workers, redirects and committed-origin transitions still require comprehensive review and test coverage. Do not claim the private WebView or site-isolation feature is complete.

### New acceptance commands after current baseline

Keep the existing guarded servo-net and servo-constellation overrides and all local IPC changes. Use a reviewed isolated integration worktree with the response-metadata or profile-loop-boundary engine branch; the latter descends from response-metadata. Apply the existing profile-storage patch only if it is absent and its own preflight passes. Do not automatically replace vendor trees or reset local edits. Both new patch scripts default to dry-run, reject missing/ambiguous anchors, preserve unrelated source, and write backups when applying. A failed preflight is a blocker requiring review, not permission to loosen the anchors.

```powershell
. ./scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python upstream/patches/response-metadata/apply.py --self-test
python upstream/patches/response-metadata/apply.py --repo .
# Only after reviewed successful dry-run:
python upstream/patches/response-metadata/apply.py --repo . --apply
python upstream/patches/profile-loop-boundary/apply.py --self-test
python upstream/patches/profile-loop-boundary/apply.py --repo .
# Only when using profile-loop-boundary and after reviewing both files:
python upstream/patches/profile-loop-boundary/apply.py --repo . --apply
cargo xtask test --features "persistent-profile,servo-multiprocess,brave-content-blocking,response-metadata" --test offscreen -- --nocapture
cargo xtask test --features "persistent-profile,servo-multiprocess,brave-content-blocking,response-metadata" --test profile_persistence -- --nocapture
```

The expected new engine marker is URN_RESPONSE_METADATA=PASS: actual loopback 404 response completion, 14 decoded bytes, origin-only output and no retained diagnostics after disabling. It is not a real browser test result yet. Run the existing origin and multiprocess acceptance as well. The current profile fixture does not exercise an actual mixed public/private WebView or private crash replacement; those gates remain outstanding.

Browser branch engineering/response-inspector:
```powershell
. ../urn-engine/scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python scripts/build-preview.py --persistent-profile --response-metadata --test
python scripts/verify-native-browser.py --exe "<exact staged urn-browser.exe>"
```
The staged feature manifest must include response-metadata. Expected new native smoke result: native_response_metadata. The fixture checks a real 200 response, explicit process-wide label, no URL path and clearing when recording is disabled. No network response body or secret should be exposed in the browser transcript.

### Still outstanding

The current metadata observer is not a response-stream download implementation. Original navigation response ownership, trusted attachment decision, bounded byte transfer and cancellation to the existing receiver remain missing. A secure autofill implementation still needs trusted committed-document/field identity and typed mutation in a confined process, not arbitrary evaluation. DevTools actor transport is not implemented; the existing listener remains disabled. CSS masking is not integrated into display-list or WebRender, live WebView reassignment is not implemented, and site-process isolation and physical renderer confinement remain unresolved. None of these gates are waived by the metadata or profile changes.

**Release decision: NO-GO.** The tracker contains 650 acceptance targets, not 650 completed features. No Windows or production release certification was obtained in this batch.


## Local actor transport and exact WPT coverage — December 10, 2026

The existing Windows acceptance run was not interrupted. No new Windows result was received. The following work is committed independently of main.

| Workstream | Implementation | Compiled / tested | Windows verified / release-ready |
|---|---|---|---|
| [Local actor transport](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/local-actor-transport) | Actual pinned upstream source transformations for existing Servo actor dispatcher, in-process bounded bidirectional capability channels, consent gate, revocation and builder endpoint; no TCP listener in local path | 25 unique source anchors checked against pinned revision; 3 Python patch-installer tests actually passed; Rust uncompiled and actor tests unexecuted | No / No |
| [WPT exact shard coverage](scripts/wpt-shards.py) | Deterministic enabled-test shards from list-tests-json; explicit disabled counts; exact coverage aggregation and configuration matching | 3 Python tests actually passed; no actual WPT browser execution | No / No |

Executed locally in the Linux container using Python 3.13.5. The tested source blobs were verified after commit:
- local-actor-transport/apply.py: 2bde7ec4eae4b6cd778db6fa23122fed1026b95a — 3 tests passed.
- scripts/wpt-shards.py: 787923a87c6bce8f84e66139fb2f0fe116740598 — 3 tests passed.

No rustc or cargo executable was available in the current container. The Python tests are synthetic tooling evidence, not browser or actor execution evidence. No performance or multimedia claim was added.

### Local actor transport scope and acceptance

The patch adapts pinned [DevTools protocol](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/devtools/protocol.rs), [actor dispatcher](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/devtools/actor.rs), [server instance](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/devtools/lib.rs) and [Servo builder](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/servo.rs). The local endpoint is a process-local capability pair; neither side has a public socket address, neither queue accepts arbitrary renderer IPC, and the frontend is non-cloneable and non-serializable. The trusted embedder must obtain explicit consent before creating the pair. Each direction is bounded to eight packets of at most 1 MiB; serialization is bounded while writing. Queue exhaustion or disconnected peer revokes the capability. Raw protocol packet, control-message and malformed dispatcher-request logging is removed at the patched boundaries. The local path skips TcpListener creation and rejects TCP AddClient messages. The normal upstream remote path remains in the patch for compatibility; URN must continue to leave its remote listener disabled.

The patch does not implement the native consent prompt or frontend in URN, target-scoped authority, in-flight operation cancellation, process confinement, or complete actor/source/network retention cleanup. Debugger actor data can contain page secrets, and upstream actors may still log or retain sensitive data at other locations. Treat this as an isolated synthetic-debugging experiment only. Do not connect it to real accounts or private profiles. It must not be represented as a production-safe debugger. The existing URN Cargo.lock does not include servo-devtools or servo-devtools-traits; the actual dependency graph and source overrides must be reviewed before opting in. No automatic lock regeneration was performed.

Use a separate pinned Servo upstream checkout, not the existing Muse engine vendor trees, for the initial compile gate. The installer checks the exact Git revision and five upstream Git blobs, validates every anchor before any write, backs up changed files and refuses unexpected modifications. Review any checkout line-ending transformations; use a worktree preserving exact upstream LF bytes. Run in the existing prepared Rust toolchain where available:

```powershell
python "<urn-engine>/upstream/patches/local-actor-transport/apply.py" --self-test
python "<urn-engine>/upstream/patches/local-actor-transport/apply.py" --source "<isolated pinned Servo checkout>"
# Only after successful preflight:
python "<urn-engine>/upstream/patches/local-actor-transport/apply.py" --source "<isolated pinned Servo checkout>" --apply
Set-Location "<isolated pinned Servo checkout>"
cargo test -p servo-devtools --lib urn_local -- --nocapture
cargo check -p servo --features devtools
```

Expected Rust tests include consent_round_trip_revocation_and_no_socket, bounded_queues_and_packet_schema, and local_transport_dispatches_real_root_actor. The latter sends listTabs through the real RootActor registry and checks the reply. These tests are written, not executed. A successful root actor test does not prove debugger pause/resume, breakpoint support, actor teardown, or native Windows UI behavior. Those remain separate acceptance gates. Do not enable the remote preference to circumvent an integration failure.

### WPT coverage execution preparation

The pinned runner supports --list-tests-json and --include-file (URL prefixes), as verified in wptrunner.py and wptcommandline.py. The new tool parses the runner's nested subsuite/test-type/test-ID listing, requires one subsuite, separates disabled IDs, sorts and round-robins enabled IDs into at most 256 deterministic shards. Each shard's exact observed IDs are checked against its plan because include-file entries are interpreted as prefixes and can select extra tests. Every report must carry the same complete run_info, including revision and OS. Missing/extra/skipped IDs block coverage acceptance; FAIL/CRASH/TIMEOUT remain real outcomes rather than disappearing from the merged report. Disabled tests remain counted separately and are not deemed executed.

Use the same pinned runner and matched WPT-compatible binaries and configuration, not the ordinary URN native GUI executable unless its WPT/WebDriver integration is actually supported. First obtain clean JSON from the runner's --list-tests-json output (retain the original output and logs separately). Use the revision value that the runner records in run_info; do not substitute the engine commit if it is different. Keep a common selection for baseline and candidate and record exact executable hashes outside the report. Example with two shards:

```powershell
python scripts/wpt-shards.py --self-test
python scripts/wpt-shards.py plan --listing "<clean listing.json>" --revision "<WPT run_info revision>" --shards 2 --output-dir "<new plan directory>"
# In the pinned Servo checkout, repeat for each include file and each matched binary:
python mach test-wpt --bin "<WPT-compatible binary>" --include-file "<plan>/shard-001.txt" --log-wptreport "<new shard-001.json>"
python mach test-wpt --bin "<WPT-compatible binary>" --include-file "<plan>/shard-002.txt" --log-wptreport "<new shard-002.json>"
# Back in URN's engine checkout:
python scripts/wpt-shards.py aggregate --plan "<plan>/plan.json" --report "<shard-001.json>" --report "<shard-002.json>" --output "<new aggregate.json>"
```

Check the pinned runner's actual --help and use the same explicit profile, headless/multiprocess and test-type options for listing and execution. The aggregate output is compatible with compare-wpt.py for the selected tests; run it separately on complete baseline and candidate aggregates. A successful coverage gate only means every selected enabled test was reported as executed, not that they passed. No actual WPT selection or result was executed here. WPT runner setup, URN harness compatibility, disabled-suite review, repeated runs and real multimedia/codec verification remain open.

### Outstanding release gates

Trusted document-bound typed autofill mutation, original-response byte ownership and download handoff, actual CSS masking display-list/WebRender integration, origin-aware renderer confinement and site-process isolation, live WebView reparenting and native tab dragging remain unfinished. The local actor transport is source-level upstream adaptation, not an integrated native debugger. Multimedia, actual endurance and matched performance measurements, production installer and publication are not certified. The existing signed-preview installation and update ceremony documentation remain available; no production key or release was created.

**Release decision: NO-GO.** 652 tracked targets are not a completion percentage. Six Python tests passed in this batch; none of the new browser source was compiled or Windows-verified.


## Original-fetch mirror and WPT execution provenance — December 10, 2026

No new Windows acceptance was received. Existing Muse acceptance remains independent. Main was not changed.

| Workstream | Implementation | Compiled / tested | Windows verified / release-ready |
|---|---|---|---|
| [Original fetch stream](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/original-fetch-stream) | Guarded pinned upstream patch wraps ResourceManager.fetch's actual FetchTaskTarget and mirrors an explicitly preapproved attachment's headers, chunks and validated EOF | Two upstream replacement anchors checked; 2 Python patch installer tests passed; Rust not compiled or run | No / No |
| [Host original-fetch consumer](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/original-fetch-consumer) | Optional host file worker consumes the new typed channel and delegates to existing DownloadReceiver, including offset validation, cleanup and Windows zone marking | Two Rust synthetic consumer tests written; no compilation or Windows execution | No / No |
| [WPT shard execution](scripts/run-wpt-shard.py) | Executes one explicit planned shard using mach test-wpt; records source, binary, include, plan, report and log provenance and checks exact reported coverage | 3 Python subprocess fixture tests passed, including complete failure report, missing report coverage, binary mutation and dirty/wrong source rejection | Tooling only / No |

Exact tested Git blobs, verified after commit:
- upstream/patches/original-fetch-stream/apply.py: ff2177bcc0c91ed306c5d8cbe53739a84ddc21b0 — 2 tests passed.
- scripts/run-wpt-shard.py: 230ed2f30dfd49639b177b2508a02c85b3faa050 — 3 tests passed.

The original-fetch patch is deliberately experimental. It consumes a one-shot registration matching the exact request ID, pipeline, GET navigation document and URL, rejects redirect/replay, requires status 200 and one attachment Content-Disposition, and sends at most 64 KiB per copied chunk through a bounded nonblocking channel. EOF requires the actual decoded body length and successful response state. Failure or overflow drops the mirror, which prevents the host consumer from publishing without validated EOF. The normal fetch consumer continues to receive the original response: this is a mirror, not attachment diversion or download ownership. No new request is issued. No renderer selects a file path.

The browser feature original-fetch-consumer is off by default. Its host worker must run off the UI thread and requires an already approved destination, exact original-response channel, byte budget and deadline. The trusted navigation registration caller and real native Save As consent have not been implemented. Registration is not authenticated against a confined renderer and must not be exposed to renderer IPC. The receiver is not invoked by normal navigation. The Cargo.lock dependency entry was not regenerated; both source trees require review and integration. Existing browser and engine branches were intentionally not merged. Do not enable this path for real account traffic until security and end-to-end acceptance are complete.

Use a separate pristine checkout of the exact pinned Servo revision for initial patch validation; the installer refuses unexpected source blobs and existing new-file paths, so do not run it against already modified Muse vendor files. Example:

```powershell
python "<urn-engine>/upstream/patches/original-fetch-stream/apply.py" --self-test
python "<urn-engine>/upstream/patches/original-fetch-stream/apply.py" --source "<isolated pinned Servo checkout>"
# Only after successful dry run and review:
python "<urn-engine>/upstream/patches/original-fetch-stream/apply.py" --source "<isolated pinned Servo checkout>" --apply
Set-Location "<isolated pinned Servo checkout>"
cargo test -p servo-net --lib urn_original_stream -- --nocapture
```

After separately reconciling the patched net source with existing content blocking/response metadata overrides and reviewing the Cargo dependency lock, build the engineering/original-fetch-consumer browser branch and execute:

```powershell
cargo test -p urn-browser --features original-fetch-consumer original_fetch_consumer -- --nocapture
```

Expected test names are exact_original_callback_body_and_eof, wrong_identity_missing_attachment_and_overflow_fail_closed, validated_eof_publishes_original_bytes_with_zone_marker, and incomplete_and_malformed_streams_never_publish. These are written tests, not passed runtime results. Actual loopback HTTP attachment, no-refetch verification, approved navigation registration, ownership, cancellation/backpressure, authenticated identity, Windows file publication and zone-marking acceptance remain separate gates.

### WPT shard execution

Use a prepared, committed Servo WPT runner checkout and WPT-compatible executable; not an ordinary GUI executable unless its runner integration is verified. The new runner requires an exact checkout revision and no tracked modifications; it records unchanged input hashes and preserves the original runner log and report. Its fixture tests execute synthetic subprocesses, not Servo. The runner uses the pinned mach test-wpt defaults plus the explicit include and report arguments; match the listing configuration to those defaults. Untracked files, external dependencies and surviving descendant processes after timeout are not fully attested or cleaned by this tool. Review those in the prepared test environment.

```powershell
python scripts/run-wpt-shard.py --self-test
python scripts/run-wpt-shard.py --source "<pinned committed runner checkout>" --revision "<runner git HEAD>" --binary "<WPT-compatible exe>" --plan "<plan>/plan.json" --shard 1 --output "<new baseline shard 1 directory>"
python scripts/run-wpt-shard.py --source "<pinned committed runner checkout>" --revision "<runner git HEAD>" --binary "<WPT-compatible exe>" --plan "<plan>/plan.json" --shard 2 --output "<new baseline shard 2 directory>"
python scripts/wpt-shards.py aggregate --plan "<plan>/plan.json" --report "<baseline shard 1>/report.json" --report "<baseline shard 2>/report.json" --output "<new baseline aggregate.json>"
```

Repeat with the matched candidate binary, verify each evidence.json and usable_for_comparison, aggregate candidate reports using the same plan, then compare complete reports. A complete report containing FAIL remains a failure report even if usable_for_comparison is true. No actual WPT browser result or conformance score is claimed.

### Remaining gates

Native debugger frontend, breakpoints and actual pause/resume/step verification; trusted document-bound autofill; original attachment takeover; actual CSS mask display-list/WebRender integration; origin-aware OS-enforced site-process isolation; live WebView reassignment and tab dragging; real WPT results; production installer and publication remain unfinished. Existing release signing work was not changed in this batch.

**Release decision: NO-GO.** 655 tracked acceptance targets, not a completion percentage. Five Python tests passed in this batch. New Rust source is uncompiled and Windows runtime verification remains absent.


## Live active-tab pane swapping and install-root hardening — December 10, 2026

No new Muse Windows acceptance output was received in this batch. Existing acceptance work remains independent. Main was not changed.

| Workstream | Source implementation | Compilation and test execution | Windows verified / release-ready |
|---|---|---|---|
| [Live pane swap](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/live-pane-swap) | Native Swap sides command and active-tab drag exchange existing native child placements and resize each bound view without destroying the WebView or recreating its painter | Rust geometry test and native HWND/no-refetch acceptance written; not compiled or executed | No / No |
| [Install ancestry preflight](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/signed-update-verification/scripts/install-preview.py) | Check every existing directory component for symlink/reparse aliases and reject parent traversal before resolution; signed installer checks the same path before reserving sequence | 5 direct installer tests and 5 signed installer tests executed and passed locally in Linux | No / No |
| [Strict rollback state](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/signed-update-verification/scripts/install-signed-preview.py) | Reject nonregular or reparse state, duplicate JSON fields, noncanonical encoding and wrong channel; fail closed rather than resetting corrupt state | Included in the 5 signed integration tests above, including new corrupt-state rejection | No / No |

Exact tested files were compared to their committed Git blobs:
- scripts/install-preview.py: b92dead90a14405bfe301f0e58c75bfae61432f4 — 5 tests passed.
- scripts/install-signed-preview.py: 52cfe4d6c92bf57dacfb5f0becb16eadbaf6bbd2 — 5 tests passed.

Three new regression cases were added; ten tests executed in total (not ten newly authored cases). The tests use synthetic preview packages and temporary Ed25519 keys. No production keys were generated. The filesystem check is a preflight, not an OS-enforced boundary against a hostile local process changing directories concurrently. Windows junction, ACL, crash durability and filesystem behavior remain unverified.

### Live pane movement scope

In the pinned Servo revision, WebView identity embeds its painter ID. Arbitrary reassignment of an existing WebView to a different painter is not implemented by a public WebView setter. The native URN shell already has independently owned child windows and rendering surfaces. This branch exchanges their physical placement rather than changing painter identity. It keeps normal tab membership, active selection, the secondary view's identity and role-specific address/input routing. The split percentage always describes the physical left side. The visible tab can be dragged onto the other live pane, or the Swap sides button can perform the same exchange. Inactive tabs are not silently loaded or transferred. The ordinary button continues to own capture and click handling. The host checks the stable active tab command and workspace before applying a drop. This is not arbitrary tab reparenting, a background-tab move, or a new graphics-context migration API.

Use a separate compatible browser worktree at engineering/live-pane-swap and the previously reviewed response-metadata engine/override combination. Preserve all existing local patches.

```powershell
. ../urn-engine/scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python scripts/build-preview.py --persistent-profile --response-metadata --test
python scripts/verify-native-browser.py --exe "<exact staged urn-browser.exe>"
```

New automated gate: native_live_pane_swap_without_refetch. The acceptance script sets 40/60 physical pane widths, records both visible child HWNDs and screen rectangles, invokes Swap sides, verifies the same HWNDs exchange positions and sizes, verifies unchanged role-bound addresses and tab membership, swaps back, and checks no new document requests in the bounded observation window. The native command gate is not proof of actual physical mouse input or all state retention.

Manual acceptance: navigate two distinct trusted loopback documents, enter unsaved text and set scroll position in each, drag the active tab's strip button onto the opposite rendered pane, verify both pages retain text/scroll/history and respond to pointer and keyboard input, repeat in the reverse direction, cancel capture, close and reopen split, test asymmetric widths at 100% and 150% DPI, and confirm inactive-tab drag does not change the active selection or replace a pane. Test IME focus and crash recovery separately. Until these gates execute, do not count active drag or full live state retention as Windows-verified.

Signed preview regression commands (in the signed-update-verification checkout):

```powershell
python scripts/install-preview.py --self-test
python scripts/install-signed-preview.py --self-test
```

Expected: 5 direct and 5 signed integration tests. Test real NTFS junction ancestry and protected state with a dedicated synthetic install root. Existing sequence files written by the canonical reservation implementation remain compatible. A corrupt or noncanonical state is now a deliberate hard failure; do not silently recreate it or reduce the high-water mark. No active-version switching, production installer, stable metadata signing, or publication was performed.

### Remaining release gates

Trusted download registration, native Save As consent and exclusive attachment takeover remain missing; the earlier original-response mirror and host worker are experimental. The local actor transport still lacks an integrated native debugger frontend and actual breakpoint/pause/resume/step execution. Typed committed-document autofill mutation, actual CSS mask display-list/WebRender integration and OS-enforced site isolation remain incomplete. Arbitrary background-tab transfer/painter reassignment remains open even though active-pane side movement is now implemented. Actual WPT execution requires the prepared pinned runner and compatible baseline/candidate executable; no WPT browser run or score is claimed. Production release trust, Windows installer acceptance and publication remain outstanding.

**Release decision: NO-GO.** 658 tracked acceptance targets, not a completion percentage. Ten installer tests executed and passed in this batch; no new Rust build or browser-level Windows evidence was obtained.


## Native download consent and WPT receipt aggregation — December 10, 2026

No new Muse Windows results were supplied. The existing acceptance baseline was not changed.

| Workstream | Implementation | Compilation / tests executed | Windows verified / release-ready |
|---|---|---|---|
| [Native download consent](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/native-download-consent) | Native owned GetSaveFileNameW dialog with origin-only title and fixed suggested filename; validates destination and hands approved selection to an original-fetch registration callback and off-UI worker | Two Windows Rust validation tests written, uncompiled and unexecuted | No / No |
| [WPT receipt aggregation](../scripts/aggregate-wpt-evidence.py) | Verify all shard receipts against common plan, browser binary and source revision; hash original include/report/log; independently check actual report coverage | Four synthetic Python regression tests executed and passed locally | Tooling only / No |

The executed Python source matches committed Git blob fb07d40e0361d837d36a403902178098bd62e8d1. Its tested wpt-shards.py dependency matches blob 787923a87c6bce8f84e66139fb2f0fe116740598. Tests verify preservation of FAIL outcomes, order independence, mixed binary and duplicate shard rejection, report mutation, unusable receipts and actual missing coverage despite a matching hash. No actual Servo browser test or WPT conformance score was obtained.

### Native Save As scope and acceptance

The browser branch extends original-fetch-consumer. It enables the Win32 common dialog API and adds download_consent behind the same nondefault experimental feature. Its owned Save As dialog displays the canonical HTTP(S) origin, rejects URL credentials and fragments, uses a fixed suggested filename instead of a remote header, and does not create or launch a file. It restricts selected paths to local drive paths, rejects reserved names, existing destinations, traversal and reparse-point directory ancestors. This is a preflight under a trusted local filesystem, not protection against a concurrent malicious local filesystem actor. The sink still refuses overwrite.

approve_and_start calls the supplied trusted registration callback only after successful destination consent, then transfers the original-response channel and selected destination into an off-UI worker with a bounded deadline. If starting the worker fails it calls the supplied revocation callback. The eventual host must limit concurrent jobs, retain the worker handle, provide actual trusted request identity and revoke on navigation changes. There is no normal navigation caller, no authenticated committed navigation registration, and no exclusive response diversion in this branch. A boolean passed to the existing receiver is not a replacement for trusted request authentication. Do not register arbitrary renderer-provided request IDs or initiate a second HTTP request. This does not expose a user-facing Save As command in the default browser.

Use a separate compatible Windows worktree and reconcile the exact existing servo-net original-fetch patch and lockfile as described in the earlier report before building:

```powershell
. ../urn-engine/scripts/enter-windows-dev.ps1
cargo test -p urn-browser --features original-fetch-consumer download_consent -- --nocapture
cargo test -p urn-browser --features original-fetch-consumer original_fetch_consumer -- --nocapture
```

Expected new written tests: rejects_non_http_and_url_credentials and path_and_existing_file_rejected_without_creating_anything. Actual dialog acceptance requires a trusted UI-thread invocation with a live owner window; the normal navigation caller is not yet implemented. Exercise cancellation, valid local new file, existing destination, unsupported network paths, junction ancestry, worker launch failure and real original loopback attachment only after wiring that caller. No actual Windows dialog test, compiler result, or browser download is claimed.

### WPT matched evidence workflow

After running all shards of a prepared pinned Servo runner against a WPT-compatible baseline binary, use the stricter aggregate tool instead of accepting bare reports:

```powershell
python scripts/aggregate-wpt-evidence.py --self-test
python scripts/aggregate-wpt-evidence.py --plan "<plan>/plan.json" --shard-dir "<baseline shard 1>" --shard-dir "<baseline shard 2>" --output "<new baseline aggregate.json>"
python scripts/aggregate-wpt-evidence.py --plan "<plan>/plan.json" --shard-dir "<candidate shard 1>" --shard-dir "<candidate shard 2>" --output "<new candidate aggregate.json>"
```

Repeat the --shard-dir option for every planned shard. The script checks existing local runner receipts and content hashes; they are not independently signed execution attestations. Preserve the build provenance and actual runner logs and check matched configurations before comparing aggregates. No prepared Servo WPT runner or compatible built browser is available in this session.

### Outstanding release gates

Arbitrary background-tab/painter migration remains blocked by the pinned painter-bound WebView identity; previous active-surface side swapping is a separate feature. Native debugger UI and breakpoint/pause/resume/step verification, trusted document-bound typed autofill, actual CSS mask display-list/WebRender integration, origin-aware OS-enforced site isolation, and exclusive original download response ownership remain unfinished. Production distribution, actual WPT execution and Windows acceptance remain outstanding. No production key was generated, no release was published, and main remains unchanged.

**Release decision: NO-GO.** 660 acceptance targets, not completed capabilities. Four Python tooling tests passed in this batch; no new Rust build or Windows runtime evidence was obtained.


## Local debugger frontend and WPT pipeline composition — December 10, 2026

No new Muse Windows acceptance evidence was supplied. The earlier acceptance baseline remains independent; main was not changed.

| Workstream | Implementation | Compilation / test execution | Windows verified / release-ready |
|---|---|---|---|
| [Typed local debugger client](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/local-debugger-client) | Engine feature forwards Servo devtools, consumes the prior local endpoint, discovers tab/target/watcher/breakpoint actors, enumerates sources, sends typed breakpoint/interrupt/resume/step messages and tracks final replies/deadlines | Two Rust frontend tests written; Rust not compiled or executed | No / No |
| [Native synthetic debugger](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/native-debugger-fixture) | Separate Win32 example with explicit consent, fixed loopback page and native buttons for debugger operations; heartbeat and event status; actual script acceptance code | Rust example and actual breakpoint, step, interrupt and resume gate written, not compiled/run | No / No |
| [WPT full evidence pipeline](../scripts/test-wpt-pipeline.py) | Run all four existing CLI stages using a synthetic committed runner and two distinct synthetic binaries; verify coverage, improvement reporting, rejection of mixed and tampered receipts | One new integration test passed; twelve individual existing regression tests rerun and passed | Tooling only / No |

Thirteen Python tests were executed in Linux in this batch (one new integration test and twelve existing tests). The exact tested Git blobs were verified against the release-audit branch:
- wpt-shards.py: 787923a87c6bce8f84e66139fb2f0fe116740598 (3 tests)
- run-wpt-shard.py: 230ed2f30dfd49639b177b2508a02c85b3faa050 (3 tests)
- aggregate-wpt-evidence.py: fb07d40e0361d837d36a403902178098bd62e8d1 (4 tests)
- compare-wpt.py: 93b6c759b85f074bea98018ed8e852e735572266 (2 tests)
- test-wpt-pipeline.py: 3c53b5fa943f2bff9333d32da1a7b2f1f6ff5329 (1 test).

The comparison script was absent from release-audit when checking the actual pipeline; the previously tested implementation was copied onto this branch and its blob verified. The test launches the actual four Python CLIs and a synthetic mach subprocess with synthetic output; no Servo or URN executable is used. No WPT pass rate or performance improvement is claimed.

### Local debugger integration

The engine local-debugger feature is nondefault. It requires the previously reviewed local-actor-transport changes in the exact Servo and servo-devtools sources. The engine now selects the local builder endpoint only upon trusted embedder confirmation, explicitly disables the remote preference, refuses persistent-profile or multiprocess mode in this experiment, exposes typed operations and nonblocking packet polling, and revokes on error/deadline. Actor IDs are obtained from the existing root/tab/watcher discovery replies rather than renderer-supplied parameters. Breakpoints must use an enumerated source URL and positive line. Final command acknowledgements are tracked separately from event packets. The frontend is only a single-tab synthetic experiment: actor identity/lifecycle across navigation, paused script shutdown, residual privileged data retention, and production target authorization remain unverified. The engine API can expose privileged actor content to its trusted caller; do not log it or enable this feature for arbitrary web pages.

The browser example is separate from normal browsing. It accepts no arbitrary URL or real profile. Interactive mode displays a native confirmation before constructing the local actor pair, then opens a standalone native controls window over an offscreen fixture that serves a fixed script on a random loopback HTTP port. The HTTP fixture is not a debugger socket. Its --self-test mode is explicitly synthetic and does not display the interactive consent prompt. It requests actual source discovery, attach, a breakpoint on script.js line 3, real breakpoint pause and stopped JavaScript heartbeat, step over with an actual step-pause event, breakpoint removal, resume heartbeat progression, interrupt and another stopped/resumed heartbeat. The test deliberately rejects mere attach pseudo-pause and resume acknowledgements. The marker URN_LOCAL_DEBUGGER_ACTUAL_PAUSE_STEP_RESUME=PASS is expected only after actual execution; it has never been observed. The precise upstream step and breakpoint event shapes, timing, actor initialization and paused-session teardown require runtime verification. Step in and step out have typed controls but no separate real execution acceptance in this batch. Native controls are not integrated into the normal browser.

### Acceptance commands

Do not change the active Muse worktree or silently regenerate dependencies. The current Cargo.lock does not include the complete devtools graph, and the local Servo override must point to the reviewed patched servo and servo-devtools crates. Reconcile source overrides with the prior profile, IPC and network changes in an isolated integration worktree. First apply and compile the local-actor-transport patch against the pristine pinned checkout as in the earlier report. Use the resulting reviewed overrides in both engine and browser manifests, review the lock delta, then run:

```powershell
# engine engineering/local-debugger-client
. ./scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
cargo test -p urn-engine --features local-debugger --lib debugger -- --nocapture
# browser engineering/native-debugger-fixture, sibling engine at least a7adb1b1addddf56ad340ceb6ab801a78e100299
. ../urn-engine/scripts/enter-windows-dev.ps1
cargo build -p urn-browser --features local-debugger --example local_debugger
# Run exact built example in a disposable synthetic Windows test environment with an external process timeout.
& "<exact built local_debugger.exe>" --self-test
# Only after successful synthetic gate, manually exercise the native controls:
& "<exact built local_debugger.exe>"
```

Do not fall back to the upstream TCP listener. A hung paused script on teardown is a failing gate; terminate only the disposable test process using the external timeout and record the failure. Do not use accounts or untrusted pages. No Rust compiler or prepared Windows toolchain was available in this session, so compilation and all native/actor tests remain pending.

WPT tooling regression command:

```powershell
python scripts/test-wpt-pipeline.py
```

For the real WPT run use the previously documented pinned runner and WPT-compatible baseline/candidate executables; the plan must be common and every receipt must be verified. Preserve exact binary hashes and matched runner configuration. The test fixture deliberately simulates an improvement and must not be treated as a real result.

### Exact painter-migration blocker

Pinned source inspected again: components/servo/webview.rs WebView::new calls Paint::register_rendering_context and constructs WebViewId::new(painter_id); WebViewInner also stores the rendering context. components/shared/base/id.rs defines WebViewId(PainterId, BrowsingContextId), serialized and used for routing. components/paint/paint.rs registers a painter by Rc::ptr_eq of context, allocates per-painter surfman connection/adapter details and routes GenerateFrame, UpdateImages, fonts and font instances by PainterId. remove_painter clears painter-specific WebGL resources before dropping the painter. Simply changing the stored Rc or fabricating another WebViewId cannot migrate the browsing context safely. Existing active pane swapping keeps these identities stable; no arbitrary migration was implemented in this batch.

A host-side workaround worth testing is one stable painter/context per tab with bounded resource ownership and native surface relocation (rather than arbitrary painter reassignment), but the current primary tabs share a painter and auxiliary capacity is one. Changing existing shared-painter tabs requires an upstream transaction that separates stable browsing-context identity from painter routing, quiesces generation/presentation, migrates or recreates painter-specific WebRender documents, image/font namespaces and WebGL external resources, remaps pending messages and acknowledges atomic surface association before releasing the old context. This is a design boundary, not a completed patch. GPU/WebGL preservation, input, IME, history, JS state and repeated transfer need real tests; do not claim preservation merely from retaining the URL.

### Outstanding gates

Exclusive original download ownership and authenticated trusted navigation registration remain missing. The native consent and original-stream mirror branches were not modified in this batch. Trusted autofill mutation, CSS mask display-list/WebRender integration, OS-enforced site-process isolation, arbitrary WebView migration, actual WPT conformance, production distribution and Windows acceptance remain incomplete. No production key, release or hosted CI was created.

**Release decision: NO-GO.** 663 tracked acceptance targets, not completed features. Thirteen tooling tests executed, zero new Rust or actual browser tests executed. The normal browser debugger remains disabled.


## Independent stable tab surfaces and staged installation — December 10, 2026

No new Windows acceptance results have been supplied. Main and Muse's existing acceptance baseline were left unchanged.

| Workstream | Source implementation | Compilation and test execution | Windows verified / release-ready |
|---|---|---|---|
| [Independent painter budget](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/stable-tab-surfaces) | Configurable 1–8 independent auxiliary contexts; default remains one; hidden views count against the limit | Optional actual Servo three-view JS-state retention gate written, not compiled/run | No / No |
| [Native independent-tab host](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/independent-tab-host) | Separate native example owns three stable WebViews and native child windows, any tab can take either physical pane; background surfaces retained; host pointer routing by actual window identity | Two Python loopback fixture/count tests passed; Rust role-model and native HWND/JS acceptance unexecuted | No / No |
| [Staged preview publication](https://github.com/gauravvvvvvvvvv/urn/blob/engineering/signed-update-verification/scripts/install-preview.py) | Extract into unique same-root staging path, verify and flush files, publish final directory by rename under exclusive cooperating per-digest lock | Seven direct installer and five signed installation tests executed and passed on Linux | No / No |

Fourteen Python tests passed locally (four newly authored tests and ten rerun existing tests). Exact committed source blobs verified:
- independent-tab-host/scripts/verify-independent-tabs.py: cfd7fa22d9cff71d4d551bb57bc46ce27f2a4981 (2 tests).
- signed-update-verification/scripts/install-preview.py: 6b6a7d17fea0d5756a716f29a8fa781982b205a8 (7 tests).
- signed-update-verification/scripts/install-signed-preview.py: 52cfe4d6c92bf57dacfb5f0becb16eadbaf6bbd2 (5 tests; unchanged dependency verified previously).

### Stable per-tab painter workaround

The pinned WebViewId includes PainterId, and WebView creation registers its rendering context before allocating the ID. Existing shared-painter views therefore cannot be moved to a different painter by changing an Rc. This experiment avoids that migration entirely: each new experimental tab receives its own stable context and window from creation onward. A bounded engine configuration raises the one-auxiliary limit to an explicitly selected maximum of eight; no change to normal default behavior. A standalone native host uses three independent contexts and swaps their physical roles via MoveWindow, resize, hide and show without navigation or destruction. One background tab can replace either visible side, and assigning a currently visible tab to the other side exchanges the roles rather than duplicating the tab. The example intentionally omits normal browser persistence, full keyboard/IME, tabs/workspaces chrome and native drag; Ctrl+number / Ctrl+Shift+number selects the left/right role. It is not the production browser host and does not migrate preexisting shared-painter views. It restricts its startup URL to a specified trusted local loopback fixture and must not be used for arbitrary websites. It does not enforce origin confinement on subsequent network requests.

The optional engine integration test creates three independent software views, loads a synthetic click-counter page into each, hides and resizes them, clicks twice through successive visibility cycles and verifies independent state counters and budget reclamation after destruction. The native fixture's --self-test rotates all three through both roles, checks persistent WebView ID and HWND pairs and nonoverlapping rectangles, and requires counter state to persist. The external Python gate additionally verifies exact executable checksum before/after and one document request per tab, with no-store response headers and a bounded process timeout. Python fixture tests actually exercised its HTTP routes and duplicate/missing request checks. They did not run Servo or native Windows code. The native gate uses engine-level pointer input; physical mouse/drag and IME acceptance are separate. Initial hidden-window GPU creation, Windows sizing, resource lifetime, memory overhead and teardown remain unverified.

Acceptance after reconciling existing local vendor patches in a separate integration worktree:

```powershell
# urn-engine branch engineering/stable-tab-surfaces
. ./scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
$env:URN_STABLE_SURFACE_TEST = "1"
cargo test -p urn-engine --features servo-backend --test offscreen -- --nocapture
Remove-Item Env:URN_STABLE_SURFACE_TEST
# urn branch engineering/independent-tab-host, sibling engine >= 5b0227e5e89ac2d0d2ad7d49a5127754f009fe1b
. ../urn-engine/scripts/enter-windows-dev.ps1
cargo test -p urn-browser --example independent_tabs
cargo build -p urn-browser --example independent_tabs
python scripts/verify-independent-tabs.py --self-test
python scripts/verify-independent-tabs.py --exe "<exact built independent_tabs.exe>" --output "<new evidence directory>"
```

Expected engine marker URN_STABLE_TAB_SURFACES=PASS; native log marker URN_NATIVE_STABLE_TAB_ROTATION=PASS; external marker URN_NATIVE_STABLE_TAB_NO_REFETCH=PASS and exact executable SHA-256. None of those native/engine markers has been observed here. The existing engine branch includes the prior experimental debugger source but its feature remains disabled by default; no devtools overrides should be required solely for this fixture. Resolve and review any lock delta rather than replacing Muse's baseline. For manual use supply a trusted local fixture with /tab/1, /tab/2 and /tab/3. Full integration into the existing normal browser shell and resource/performance assessment remain next gates.

### Staged install publication

Earlier extraction wrote directly into the final visible preview directory. A process crash could leave a partially extracted directory with the final name. The new installer acquires an exclusive per-digest lock, creates a unique hidden staging directory on the same volume, extracts and fsyncs files there, revalidates the complete staged package, checks that the final path still does not exist and renames the staging directory to the final name. Ordinary failures clean the staging path and release the lock. Existing empty destinations, aliases and stale locks are not overwritten. On abrupt termination a stale lock or staging directory can remain; fail closed and inspect manually, rather than automatically deleting another process's work. This assumes a trusted cooperating directory; POSIX rename can replace an empty destination in a hostile concurrent local race, while Windows behavior must be verified. No active-version activation or power-loss durability certification is claimed.

```powershell
python scripts/install-preview.py --self-test
python scripts/install-signed-preview.py --self-test
```

Expected seven direct and five signed tests. Windows NTFS publication, locks, ACL, crash recovery and signed update release policy remain pending. No production keys or distribution were created.

### Remaining critical gates

Trusted document-bound typed autofill, actual CSS mask display-list/WebRender integration, OS-enforced site isolation, exclusive download ownership and trusted registration, normal-browser debugger integration and actual breakpoint execution, actual WPT baseline/candidate execution, production distribution and full Windows acceptance remain unresolved. The stable-painter experiment advances host-side background-tab movement without implementing arbitrary migration of existing shared-painter WebViews. The existing standalone debugger fixture has not been connected to normal browsing; production consent and target identity, cross-navigation teardown, and actual actor execution remain security gates. No real WPT-compatible binaries or prepared runner were available here. Do not count tooling or source patches as executed browser tests.

**Release decision: NO-GO.** 666 acceptance targets, not completed features. Fourteen Python tests executed and passed; zero new Rust or native runtime tests executed.


## Exclusive original-response callback diversion — December 10, 2026

Engine branch [engineering/exclusive-download-callback](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/exclusive-download-callback), commit 3dd4a0db672190d58cee70104d3f23a1f0fc7012. The original-fetch patch now offers a separate opt-in exclusive registration; the default mirror remains unchanged. Eligible attachment headers latch diversion, the ordinary target receives synthetic LoadCancelled headers and terminal status instead of real headers/body, and receiver failure or overflow cannot fall back to ordinary body delivery after the latch. Three Rust spy tests were authored; the source was retrieved after the push, but no Rust compilation or execution was performed.

This is only exclusive at the callback boundary. It does not isolate HTTP cache bytes, authenticate navigation identity, propagate upstream fetch cancellation, or connect the native Save As workflow. Callback ordering and real navigation behavior must be verified. Keep this experiment disabled for real traffic.

Use a separate pristine checkout of pinned Servo 4e136d8ef31b7c4748fbfac606ca463f3efd7537 and the exclusive-download-callback engine worktree:
```powershell
python "<urn-engine>/upstream/patches/original-fetch-stream/apply.py" --self-test
python "<urn-engine>/upstream/patches/original-fetch-stream/apply.py" --source "<pristine pinned Servo checkout>"
# Only after successful preflight:
python "<urn-engine>/upstream/patches/original-fetch-stream/apply.py" --source "<pristine pinned Servo checkout>" --apply
Set-Location "<pristine pinned Servo checkout>"
cargo test -p servo-net --lib urn_original_stream -- --nocapture
```
Expected additional tests: exclusive_attachment_never_reaches_original_consumer, exclusive_overflow_and_receiver_death_never_fall_back, exclusive_non_attachment_and_legacy_mirror_keep_normal_delivery. These are written tests, not observed passes. Do not apply the patch over previously modified vendor files.

**Release decision: NO-GO.** 667 tracked targets; zero new runtime tests passed in this batch. All prior critical gates and Windows acceptance remain outstanding. Main unchanged.


## Native document-bound form mutation primitive — December 10, 2026

Branch [engineering/document-bound-autofill](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/document-bound-autofill), commits 7ef8eaf874eed47ff40794fc93ee6e8a48a311bf and 2c716e6870381bcbfee763abb478cafb04384491. The source patch adds a crate-internal script-thread primitive in the pinned HTMLInputElement implementation. It accepts rooted DOM references and an expected page/action, checks fully active top-level document, exact page URL, immutable HTTPS tuple origin and no domain relaxation, exact form action, connected light-DOM ownership, distinct empty text/password fields with correct form owners and mutability, and bounded nonempty values without line breaks or NUL. It calls native SetValue, not JS evaluation or submission. No synchronous input/change dispatch is requested. The strict initial scope excludes email input and nonempty fields. It does not prevent the authorized page from reading or later transmitting its own input values.

The primitive has no trusted caller yet: rooted one-shot target registration, document-bound transport and native consent/confinement integration are missing. Native setters are sequential; atomicity and reentrancy are not certified. Do not expose real vault data. The upstream blob 2f785e759798c364476030e9814097242245a6f5 and exactly one replacement anchor matched the fetched pinned source. Two Python synthetic fixture tests executed and passed; exact tested installer blob 7ac578bb64010b765467862096426111c299cfd5 matches GitHub. Two Rust policy tests were written, not executed. Actual DOM mutation, stale or replaced node, changed base/action, cross-frame, sandboxed origin, disabled/readonly and event behavior need integration tests.

Separate pristine pinned Servo checkout (do not overwrite Muse's existing patches):
```powershell
python "<urn-engine>/upstream/patches/document-bound-autofill/apply.py" --self-test
python "<urn-engine>/upstream/patches/document-bound-autofill/apply.py" --source "<pristine pinned Servo checkout>"
# Only after successful preflight:
python "<urn-engine>/upstream/patches/document-bound-autofill/apply.py" --source "<pristine pinned Servo checkout>" --apply
Set-Location "<pristine pinned Servo checkout>"
cargo test -p servo-script --lib urn_fill_policy_tests -- --nocapture
cargo check -p servo-script
```
No observed Rust or Windows pass. **Release decision: NO-GO.** 668 tracked acceptance targets, not completed capabilities. Both main branches unchanged.


## Native WebRender PNG alpha-mask experiment — December 10, 2026

Branch [engineering/webrender-alpha-mask](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/webrender-alpha-mask), commits 676dd65fa5e5926bc640ea6e98cc338394499a36, 7767cbda3d736682572078d8ccc6b9433ac74253, 171d752a655a25db372b3f54e2e7a6b141ab92ad and 0265bc64bd6c9a06633d31411e66596f55ee5be9. The pinned Servo layout patch adds non-none mask stacking-context/flattening decisions and a narrow path in DisplayListBuilder that resolves an embedded PNG alpha image via the existing image resolver, adds an actual WebRender image mask to the existing clip chain, and forces isolation. Pending or failed supported image resolution adds zero-opacity filtering; unsupported values are not claimed to render correctly. Initial support is restricted to a single data:image/png;base64 source under 1 MiB URL length, explicit alpha, no repeat, 100% 100% size, zero-percent positioning, border-box origin/clip, non-root box without a new reference frame. Network sources are excluded because the background image request path has not been validated for CSS mask CORS. No gradient, SVG, luminance, multilayer operation, rounded geometry, transformed/fragmented box or hit-testing conformance is claimed. The mask reference arithmetic branch remains separate.

Six unique replacement anchors matched the fetched pinned blobs c95b023f459eb91f117eea20a3378084ba26a235 (style_ext.rs) and b95c6a378bce2a10564fd59cf77e0943aeb3be8b (display_list/mod.rs). WebRender API 0.70.0 image-mask and forced-isolation signatures were inspected. Three synthetic Python installer tests passed in the Linux container (exact Git blob 42bb6bc0574409b3f3ac3d75b995cf10e5246786). Rust compilation and actual pixel rendering were not executed. The opt-in Windows software-rendering test navigates a loopback fixture, then samples transparent, half-alpha overlapping opaque children, opaque, unmasked-control and failed-image pixels. It must fail on an unmasked or blank entire page.

Use separate pristine pinned Servo checkout and review source before applying; do not overwrite Muse's existing source:
```powershell
python "<urn-engine>/upstream/patches/webrender-alpha-mask/apply.py" --self-test
python "<urn-engine>/upstream/patches/webrender-alpha-mask/apply.py" --source "<pristine pinned Servo checkout>"
python "<urn-engine>/upstream/patches/webrender-alpha-mask/apply.py" --source "<pristine pinned Servo checkout>" --apply
Set-Location "<pristine pinned Servo checkout>"
cargo check -p servo-layout
```
Then reconcile the patched layout crate into the URN dependency override graph in a separate integration worktree, verify cargo metadata selects that source, and execute from the webrender-alpha-mask engine branch using the existing prepared Windows toolchain:
```powershell
$env:URN_ALPHA_MASK_TEST = "1"
cargo test -p urn-engine --features servo-backend --test offscreen -- --nocapture
Remove-Item Env:URN_ALPHA_MASK_TEST
```
Expected marker URN_WEBRENDER_ALPHA_MASK_GROUP=PASS is not observed evidence. Actual GPU and software pixels, invalidation after decode, geometry and WPT remain gates. Direct Git cloning failed DNS resolution here and Cargo/rustc are not installed; connector commits succeeded. **Release decision: NO-GO.** 669 tracked targets, not a percentage; three Python tests executed and passed, zero browser/runtime tests executed. Main unchanged.


## Synthetic native autofill response transport — December 10, 2026

Branch [engineering/synthetic-autofill-transport](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/synthetic-autofill-transport), commits 9a2bd4d30b3fc42e956e7f1ed8e6fd74fa8968f0, 948f58d75aed6f32690f324bb6ea13a04edf5bb6, and ada5589c640b53ec948f2729d50feb5b29d1f3d3. Combined patch includes the preceding native input mutation primitive and extends the existing ContextMenu response channel. A native context menu on an eligible password field roots the exact document, form and unique empty text/password inputs; the original embedder control ID binds WebView, pipeline and per-document menu index. Explicit host confirmation consumes the ContextMenu object. Script removes the stored control before dispatch, checks a 15-second monotonic expiry, rediscovers the unique current pair, verifies rooted identity, and invokes the native mutation primitive. Superseded menus are removed by the existing context-menu lifecycle.

This is a synthetic transport experiment, not a production trust boundary: only the fixed https://urn-fill.invalid/login and /submit fixture are eligible, and the reply carries no arbitrary username/password data. The fixed synthetic values are set by script. The host return value means the reply was queued, not that fields were mutated. The integration test uses the native WebResourceLoad interception path to serve a fixed HTTPS-origin fixture; it does not assert actual TLS certificate validation. No real credential read, host vault integration, authenticated renderer authority or real native confirmation UI is enabled. Tests for declined consent, replaced inputs, changed action, superseded menu, successful fill, nonempty input rejection and unrelated documents are written, not executed. Native setter reentrancy, acknowledgement, hostile renderer security and cross-navigation tests remain gates.

All six pinned upstream Git blob identities and 16 unique replacement anchors were checked against the combined manifest. Three synthetic Python installer tests actually passed; committed installer blob 09a9d2df69a05f5c1b8a8e80a94773eb96263062 matched the local executed file. Separate pristine pinned Servo checkout (this combined patch includes the primitive; do not apply both installers to the same files):
```powershell
python "<urn-engine>/upstream/patches/synthetic-autofill-transport/apply.py" --self-test
python "<urn-engine>/upstream/patches/synthetic-autofill-transport/apply.py" --source "<pristine pinned Servo checkout>"
python "<urn-engine>/upstream/patches/synthetic-autofill-transport/apply.py" --source "<pristine pinned Servo checkout>" --apply
Set-Location "<pristine pinned Servo checkout>"
cargo check -p servo
cargo test -p servo-script --lib urn_fill_policy_tests -- --nocapture
cargo test -p servo --test context_menu urn_synthetic_fill -- --nocapture
```
Use the existing prepared Windows toolchain. No new browser or Rust test was executed. **Release decision: NO-GO.** 670 tracked targets, not a completion percentage. Across the mask and autofill transport batches six Python tests passed; zero actual rendering or native autofill tests passed. Both main branches unchanged.


## Exact requested-origin allocation experiment — December 10, 2026

Branch [engineering/requested-origin-allocation](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/requested-origin-allocation), commits 9b0f420cf23f0158996e40674d2a3d101001c62a and 3831863665876e87e32dfab8fe0b525951b55187. Combined exact-source patch preserves the profile-aware loop partition and changes the actual constellation new-pipeline reuse map to a typed key. Default build retains registered-domain reuse; opt-in build uses exact HTTP(S) requested origin (scheme, host, normalized port) and private/public profile class. Non-network URL-derived keys are not shared in strict mode; existing about:blank/srcdoc inherited creator/parent logic remains subject to the existing private-class check. The opt-in build rejects document.domain relaxation. Unit tests cover requested-origin key equality and inequality and legacy site reuse. Existing EventLoop::spawn creates a content process only in multiprocess mode; this patch does not itself impose any OS token or AppContainer restriction.

Three pinned upstream file identities and 23 sequential replacement anchors verified. Three synthetic installer tests executed and passed; committed installer blob 9851212040f4b10ebaddc97ff012a7f2c6ee39c8 matched the executed file. Rust unit tests written, not executed. The patch does NOT lock the committed origin: SetFinalUrl presently updates pipeline URL without migration after redirects. Cross-origin redirect migration/denial before document delivery, inherited and opaque origin semantics, frame and worker allocation, process identity and handle authority, process limits, renderer token/AppContainer confinement and OS evidence remain blockers. Do not enable this experiment for general browsing or credential delivery. It is a source-level change to initial allocation, not a security boundary.

Use a separate pristine pinned Servo checkout; combined patch includes profile-loop changes, so do not apply both to the same checkout:
```powershell
python "<urn-engine>/upstream/patches/requested-origin-allocation/apply.py" --self-test
python "<urn-engine>/upstream/patches/requested-origin-allocation/apply.py" --source "<pristine pinned Servo checkout>"
python "<urn-engine>/upstream/patches/requested-origin-allocation/apply.py" --source "<pristine pinned Servo checkout>" --apply
Set-Location "<pristine pinned Servo checkout>"
$env:URN_EXPERIMENTAL_ORIGIN_ALLOCATION = "1"
cargo check -p servo-constellation -p servo-script
cargo test -p servo-constellation urn_origin_allocation_tests -- --nocapture
Remove-Item Env:URN_EXPERIMENTAL_ORIGIN_ALLOCATION
```
Package and feature resolution must be checked against the prepared pinned workspace. Rebuild both script and constellation consistently; the flag is compile-time. Do not treat the key tests as process-isolation tests. **Release decision: NO-GO.** 671 tracked targets, not a completion percentage. Across this continuation nine synthetic Python patch-installer tests passed; zero new Rust/native/browser tests were executed. No main branch changed.


## Requested-origin navigation response rejection — December 10, 2026

Branch [engineering/navigation-origin-guard](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/navigation-origin-guard), commits 3b8d4ce1505be2de5c4ffd22d974f712451eb862, 0845328725ad1ccb118b75beda514cc756d9d8f5 and 9780b214db9e0b1b92553d615c89059e76072e94. Combined patch extends the requested-origin allocation experiment at ScriptThread::handle_navigation_response, before redirect continuation or parser/document creation. In the opt-in build, compare the original requested URL with the response final URL and any HTTP(S) redirect target; exact HTTP(S) tuple origin is required, while non-network URLs must match exactly. On mismatch, remove the in-progress load, terminate its fetch controller, remove the provisional parser context, and send AbortLoadUrl through the existing constellation path. This denies navigation rather than migrating/replaying a request and intentionally breaks cross-origin redirects. This is a cooperative script-side guard, not a privileged committed-origin lock: a compromised renderer can bypass it, and final response metadata may already have reached the renderer. Direct network/worker/storage origin checks, authenticated IPC, opaque/inherited origins, redirect handling in the privileged network layer and Windows confinement remain mandatory.

The new script-thread source blob 0519cea753e6ab2a872a21aee66606abfe1ba222 and three new anchors were checked; combined manifest includes the earlier allocation patch. Three synthetic Python installer tests executed successfully; the tested Git blob cc48553731411c5f191064a986a37c002f6a6bd1 exactly matches the commit. Rust key tests and optional engine offscreen acceptance were written, not run. Offscreen fixture demonstrates same-host/different-port reachability and same-origin redirect positive controls; requires zero target requests within a bounded observation window after the cross-origin redirect is served and a subsequent successful navigation. This is not a process identity or proof of all redirect races.

Separate pristine pinned Servo checkout; do not apply overlapping origin-allocation/profile patches:
```powershell
python "<urn-engine>/upstream/patches/navigation-origin-guard/apply.py" --self-test
python "<urn-engine>/upstream/patches/navigation-origin-guard/apply.py" --source "<pristine pinned Servo checkout>"
python "<urn-engine>/upstream/patches/navigation-origin-guard/apply.py" --source "<pristine pinned Servo checkout>" --apply
Set-Location "<pristine pinned Servo checkout>"
$env:URN_EXPERIMENTAL_ORIGIN_ALLOCATION = "1"
cargo check -p servo-constellation -p servo-script
cargo test -p servo-script --lib urn_navigation_origin_tests -- --nocapture
```
Then reconcile both patched crates into the URN resolved dependency graph (confirm cargo metadata), keep the compile-time flag set, and run from the navigation-origin-guard engine branch in the prepared Windows environment:
```powershell
$env:URN_ORIGIN_GUARD_TEST = "1"
cargo test -p urn-engine --features servo-backend --test offscreen -- --nocapture
Remove-Item Env:URN_ORIGIN_GUARD_TEST
Remove-Item Env:URN_EXPERIMENTAL_ORIGIN_ALLOCATION
```
Expected marker URN_REQUESTED_ORIGIN_REDIRECT_GUARD=PASS is not observed. **Release decision: NO-GO.** 672 tracked targets. No new Rust or Windows execution.


## Owned attachment lifecycle and explicit host download — December 10, 2026

Engine branch [engineering/owned-download-lifecycle](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/owned-download-lifecycle) (tip ca166821da5a3937df6d5bbec0467b0717d5291b), browser branch [engineering/owned-download-host](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/owned-download-host) (tip 5b5d8421dfa4c3b1267b7b06ad1688925f0892cd). Engine commits implement OwnedDownload, active CancellationListener binding, one-shot registry/receiver ownership, independently latched ordinary-response suppression, bounded queues, explicit terminal-message receipt, and atomic cancellation-vs-publication arbitration. Claimed owned requests set NoStore, ServiceWorkersMode::None and RedirectMode::Error before fetch. Cancellation before claim is retained until claim or registration expiry; cancellation after claim signals the actual fetch listener. This is cooperative cancellation, not a guaranteed immediate OS socket close. No normal consumer receives the claimed owned body even on early failure. Existing mirror/exclusive APIs are not promoted to authenticated navigation grants.

The explicit host-created attachment route calls a patched Servo NetworkManager through urn-engine Session, validates the URL against host request policy, creates a new RequestBuilder/UUID on the host, selects the volatile private resource thread, omits cookies/auth credentials and referrer, and dispatches exactly once with a discard-only ordinary callback. No renderer-supplied request ID or filesystem path. It is a new explicitly requested download, NOT a re-fetch or automatic interception of an in-flight navigation; automatic trusted navigation registration is still outstanding. Strictly accepts HTTP(S) GET with one attachment disposition and status 200, exact URL and validated decoded EOF. No redirected or authenticated downloads. The legacy Prefetch channel variant is used only to select DiscardFetch; NoStore is set on the builder even if a grant expires before claim. The network body may still be retained upstream; bounded callback copies do not prove bounded total memory. Cache bypass is not comprehensive profile/network state isolation.

Browser opt-in feature owned-download adds address-bar Ctrl+Shift+Enter to open native Save As for the explicitly typed URL, before dispatch, and Ctrl+Shift+Backspace to request cancellation. Only one job, 64 MiB cap, ten-minute deadline, no auto-open. Worker checks cancellation at most every 100ms while waiting, validates sequence/count, then claims publication before calling existing NTFS ADS/no-replace sink. Job joins on normal host teardown; OS file I/O can block and crash cleanup or hostile-local path races remain unverified. Real vault or renderer isolation claims are unrelated and not granted. Browser completion and cancel status do not expose source URLs or paths.

New Rust tests cover cancellation before/after claim, active listener state, publication arbitration, nonattachment rejection without renderer fallback, two real loopback transfers verifying exact body, request count, absent credential/referrer headers, no HTTP cache entry, and a browser worker test using native engine, NTFS zone marker, active partial-response cancellation and no staged file remaining. These tests were written, NOT compiled or executed. Two original-fetch and three host API Python synthetic patch installer tests actually passed, exact Git blobs ff2177bcc0c91ed306c5d8cbe53739a84ddc21b0 and 218e6d1e0183c563e46ef22dcc27ec2af46331af verified. Four exact pinned source blobs and replacement anchors checked. Rust workspace lockfiles were not regenerated.

Separate pristine pinned Servo checkout; apply both disjoint patch installers (do not apply the earlier original-fetch installer on these same files):
```powershell
python "<urn-engine>/upstream/patches/original-fetch-stream/apply.py" --self-test
python "<urn-engine>/upstream/patches/host-download-api/apply.py" --self-test
python "<urn-engine>/upstream/patches/original-fetch-stream/apply.py" --source "<pristine pinned Servo checkout>"
python "<urn-engine>/upstream/patches/host-download-api/apply.py" --source "<pristine pinned Servo checkout>"
python "<urn-engine>/upstream/patches/original-fetch-stream/apply.py" --source "<pristine pinned Servo checkout>" --apply
python "<urn-engine>/upstream/patches/host-download-api/apply.py" --source "<pristine pinned Servo checkout>" --apply
Set-Location "<pristine pinned Servo checkout>"
cargo check -p servo-net -p servo
cargo test -p servo-net --lib urn_original_stream -- --nocapture --test-threads=1
cargo test -p servo --test network_manager urn_direct_attachment -- --nocapture --test-threads=1
```
Reconcile net and libservo patched sources with existing content-blocking/redirect/profile overrides in the engine and browser integration worktrees; confirm cargo metadata resolves the same servo-net package identity for browser, engine and libservo. Exact installers intentionally refuse already-edited vendor files. From browser owned-download-host branch with sibling engine owned-download-lifecycle and prepared Windows toolchain:
```powershell
cargo test -p urn-browser --features owned-download owned_direct_attachment_native_engine_to_quarantined_sink -- --nocapture --test-threads=1
cargo build -p urn-browser --features owned-download
```
Expected marker URN_OWNED_ATTACHMENT_NATIVE_SINK=PASS has not been observed. Run manual native Save As with controlled attachment endpoint; dismiss before dispatch (zero endpoint requests), approve new local NTFS filename, verify exact bytes/ADS, cancel stalled response, verify no published or staged file, reject existing filename and test normal shutdown. Repeat with a cacheable attachment URL and check cache inventory, verify no unexpected credential header. Do not ship the experimental feature by default. Remaining release gates: trusted automatic navigation identity/consent, full cache and backpressure behavior, actual socket cancellation, hostile renderer/OS confinement, native file/path race security, abnormal-process cleanup, licensing and merged release runtime. **Release decision: NO-GO.** 675 tracked targets. Eight Python installer tests passed in this continuation including the navigation guard; zero new Rust/Windows tests executed. No main changes.


## Batch 98 — document-bound restricted native inspection

Engine branch [engineering/document-source-inspector](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/document-source-inspector), browser branch [engineering/document-source-inspector](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/document-source-inspector). Engine tip afa16c8; browser tip 86575a4. The new local capability bypasses reusable generic actor dispatch, identifies a committed top-level pipeline plus generation, and exposes a bounded non-worker source list only after explicit bind. A navigation start or subsequent commit invalidates the prior generation. Host-side typed frontend redacts credentials, queries and fragments from displayed HTTP(S) URLs, drains cancelled outstanding replies, and refuses a second outstanding request. Native preview requires URN_DOCUMENT_INSPECTOR=1 and affirmative native consent; persistent site/session/library and experimental multiprocess modes are rejected. Focus the primary address bar and press Ctrl+Shift+I after a page has loaded. Panel contents are ephemeral and cleared on navigation/switch/other chrome actions. No arbitrary actor dispatch, execution control, source contents or debugger listener in this mode.

**Evidence:** verified all five pinned upstream blob identities and 33 unique sequential replacement anchors against revision 4e136d8ef31b7c4748fbfac606ca463f3efd7537 (manifest blob 9a3831e7a7fa8eb3294129c5d2da3fbf660e3696). Three exact installer self-tests executed locally and passed, installer blob 2bde7ec4eae4b6cd778db6fa23122fed1026b95a. Rust regression tests written but not compiled/run. Source ownership includes pipeline-indexed non-worker registrations; real event ordering and destruction/closure handling still require runtime checks. Same-URL generation revocation is tested in Rust source, not observed in a live browser.

### Windows acceptance (prepared toolchain and matching branches)

```powershell
python "<urn-engine>/upstream/patches/local-actor-transport/apply.py" --self-test
python "<urn-engine>/upstream/patches/local-actor-transport/apply.py" --source "<pristine pinned Servo checkout>"
python "<urn-engine>/upstream/patches/local-actor-transport/apply.py" --source "<pristine pinned Servo checkout>" --apply
Set-Location "<pristine pinned Servo checkout>"
cargo check -p servo-devtools -p servo
cargo test -p servo-devtools --lib urn_document_tests -- --nocapture --test-threads=1
Set-Location "<urn-engine>"
cargo test -p urn-engine --features local-debugger document_inspector -- --nocapture
Set-Location "<urn>"
cargo build -p urn-browser --features local-debugger
$env:URN_DOCUMENT_INSPECTOR="1"
cargo run -p urn-browser --features local-debugger -- "http://127.0.0.1:<fixture-port>/"
```

Reconcile local overrides with previous patches first; no blind replacement of modified vendor source. Serve distinct scripts from controlled fixture pages in two tabs; inspect each separately, reload same URL, navigate before a reply, restore history, close target, switch tabs during inspection, and reject consent. Verify only bound document sources are visible and cancelled/stale results are absent; verify no listening debugger port. Try worker scripts and a URL with query/fragment and check omission/redaction. Confirm persistent/multiprocess combinations refuse startup. Full normal-browser debugger remains **PARTIAL**: Servo interrupt/resume operate at script-event-loop scope; document-scoped breakpoints, stepping, pause/resume and trusted renderer boundary require further real implementation and testing. Do not promote to release-ready. **NO-GO.** 677 tracked targets; 3 additional installer tests passed; zero additional Rust/Windows executions. No main changes.


## Batch 99 — typed raster mask geometry

Branch [engineering/mask-position-size](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/mask-position-size), tip 5dd09629a58289253bea515dc9b7b2156fa0c0aa. Source patch 83447cd45b197ccf5400c098d7ffa4687893a6f7 extends the isolated WebRender alpha mask slice. It resolves computed CSS BackgroundSize (explicit size, auto dimensions, contain, cover) against the mask positioning area and decoded intrinsic raster dimensions. Typed LengthPercentage positions use remaining space after sizing. Border/padding/content positioning and painting areas are separate. The full texture rectangle is retained even if it extends beyond the painting area; the WebRender clip chain adds an independent rectangular area clip. Empty/nonintersecting or failed supported masks remain transparent. Embedded PNG, JPEG and WebP data URLs are eligible for raster decode; external URLs, SVG, gradients, luminance, repeat and multi-layer operators remain unsupported. A union of repeated mask tiles cannot be implemented by intersecting ordinary WebRender clip nodes. External mask fetches require a real mask-specific CORS/taint policy; do not reuse a permissive background-image request as a security shortcut. Border radii and reference-frame transforms remain unresolved.

Evidence: 7 unique replacement anchors and both pinned upstream blob identities checked. Three Python installer self-tests actually rerun and passed (exact Git blob 42bb6bc0574409b3f3ac3d75b995cf10e5246786). Both fixture pages now embed an independently decoded deterministic three-band PNG; fetched exact PNG bytes were decoded locally and 14 expected geometry/alpha sample coordinates were independently checked against the fixture geometry, not browser output. Two Rust geometry tests plus actual offscreen pixel gate were written, not compiled or executed. No JPEG/WebP runtime claim. Existing old group pixel gate is preserved. 

```powershell
python "<urn-engine>/upstream/patches/webrender-alpha-mask/apply.py" --self-test
python "<urn-engine>/upstream/patches/webrender-alpha-mask/apply.py" --source "<pristine pinned Servo checkout>"
python "<urn-engine>/upstream/patches/webrender-alpha-mask/apply.py" --source "<pristine pinned Servo checkout>" --apply
Set-Location "<pristine pinned Servo checkout>"
cargo check -p servo-layout
cargo test -p servo-layout --lib urn_mask_geometry_tests -- --nocapture
Set-Location "<urn-engine>"
$env:URN_ALPHA_MASK_TEST="1"
$env:URN_MASK_GEOMETRY_TEST="1"
cargo test -p urn-engine --features servo-backend --test offscreen -- --nocapture
Remove-Item Env:URN_ALPHA_MASK_TEST
Remove-Item Env:URN_MASK_GEOMETRY_TEST
```

Reconcile the patched layout crate and its dependencies into the resolved engine graph before running the native test. Expected URN_WEBRENDER_ALPHA_MASK_GROUP=PASS and URN_WEBRENDER_MASK_GEOMETRY=PASS are not observed evidence. Verify software and GPU independently, including pending decode invalidation. Full execution-control debugger remains blocked: pinned script thread's nested debugger pause loop blocks waiting on debugger IPC and unscoped Interrupt/Resume affect the event loop; document-bound read-only transport must not dispatch these controls until script-side realm ownership and bounded disconnect recovery exist. Automatic attachment takeover, vault delivery, repeat/external masks, OS-enforced isolation, production painter host integration, actual matched WPT execution, distribution and consolidation remain open. Cargo/rustc and DNS for direct clone unavailable in this environment. **NO-GO.** 678 tracked targets; zero new Rust or Windows test executions. No main changes.


## Batch 100 — stable independent native painters in normal shell

Browser branch [engineering/stable-normal-host](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/stable-normal-host), commits 6194295a6a66d50d0f0b7687616eb8d923fea6f8, cd1c0258b4f166e0c29d316d7307d38b8dcb4c68 and 22fe7102370f9abe7232f10575030f93be28e2d0. Matching engine branch engineering/stable-tab-surfaces. With URN_STABLE_TAB_HOST=1, the existing normal window/tab/workspace/session shell creates a dedicated native child window and independent auxiliary painter per newly created tab. The original base child remains hidden and retained by the engine. Winit's existing ActiveEventLoop is passed through actual tab creation, reopen, workspace, recovery and command paths; there is no reused free-window pool. Selection places the new native child before exposing it, uses the engine auxiliary visibility APIs, hides the prior child, updates the actual page WindowId used for routing, and clears old input/IME state. Existing normal mode is unchanged; temporary mode does not inherit this experiment. Six normal tabs plus one separate split pane and one recovery slot fit the existing maximum eight auxiliary contexts. Restored sessions exceeding capacity are rejected, not silently truncated. Recovery creates a fresh native surface rather than reusing an existing failed painter, with best-effort rollback if destroying the failed view errors.

The old split pane remains a separately created view (not an existing tab role). Existing active-pane geometry swap remains available, but arbitrary background-tab transfer into the secondary pane and tab strip/metadata ownership for both pane roles are not implemented here. Visibility/layout transition failure rollback, actual focus and IME cancellation semantics, GPU context retention/release, HWND lifetime and resource cost require native acceptance. This is an opt-in preview integration, not a production-ready default or OS process-isolation boundary.

Native acceptance driver verify-native-browser.py gains --stable-tabs, asserts distinct HWNDs for two loaded tabs, original child survival while hidden, exact original HWND on reselection, unchanged loopback document counts over a bounded selection observation, and closed child destruction. It still exercises the normal shell's existing session, workspace, split and native toolbar checks. Actual Rust compile and native script not run here. The verifier assumes the existing staged manifest and local controlled HTTP fixture; Win32 control messages are not physical input tests.

```powershell
# Browser stable-normal-host with sibling engine stable-tab-surfaces; prepared toolchain/ANGLE.
cargo check -p urn-browser
cargo build -p urn-browser
$env:URN_STABLE_TAB_HOST="1"
cargo run -p urn-browser -- "http://127.0.0.1:<controlled-port>/"
Remove-Item Env:URN_STABLE_TAB_HOST
# Use the normal existing staging procedure, then the exact staged executable.
python scripts/verify-native-browser.py --exe "<staged-preview>/urn-browser.exe" --stable-tabs
```

Verify native-results.json contains stable_normal_host_distinct_retained_hwnds_no_refetch and stable_normal_host_child_release in addition to existing suite gates. Neither marker has been observed. Manual tests: six retained tabs, seventh rejected, split remains usable, close/reopen, restore, minimize/restore, monitor DPI, physical keyboard/IME, renderer crash recovery while split is open, resource release, repeated selection and endurance. No native execution or performance measurements in this batch. **NO-GO.** 679 tracked acceptance targets. No main changes.


## Batch 101 — retained background tab as secondary pane

Browser [engineering/retained-split-tabs](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/retained-split-tabs), commits 0a810ddf7670df0a7fc1c2fbb26e55d1ac709bbb and 9f515b53696c4b65c94bd9cf5846e57bc802e172. With URN_STABLE_TAB_HOST=1 and an open split, dropping a loaded same-workspace background tab onto the secondary surface borrows the tab's existing view/native HWND/painter. The new role is placed, resized and shown before the old role is released. The anonymous secondary view is destroyed on replacement; a previously borrowed tab is hidden, not destroyed. The tab's title, history, URL, crash status and session data continue through the normal event model. Selecting the borrowed tab as primary or moving across workspaces releases the secondary role, then performs ordinary selection. This is an explicit design choice rather than automatic primary/secondary swapping. Closing the split leaves a borrowed tab alive. Content close requests on a borrowed view release its role instead of deleting a pinned or ordinary tab. Unvisited lazy restores, incomplete/crashed tabs and cross-workspace drops are rejected; no navigation is performed during assignment. Existing active-tab drag still swaps physical sides.

Native driver extends --stable-tabs with actual tab subclass press/release and cursor placement, distinct retained HWND identity, old anonymous pane destruction, unchanged tab membership and bounded no-refetch checks after drag and role release. The interactive desktop must be unlocked; cursor position is restored. This is not physical input certification. No Rust compilation or Windows execution performed. Current environment has git and Python, but no cargo/rustc and direct GitHub clone fails DNS. Matching engine engineering/stable-tab-surfaces (also inherited by mask-position-size).
```powershell
cargo check -p urn-browser
cargo build -p urn-browser
# Stage with the existing preview packaging procedure, then:
python scripts/verify-native-browser.py --exe "<staged-preview>/urn-browser.exe" --stable-tabs
```
Expected additional result stable_normal_host_retained_split_assignment_no_refetch is not observed. Manual acceptance: replace borrowed secondary with a third loaded tab; close split; reselect old borrowed tab; swap sides; navigate secondary and check original tab's history; cross-workspace release; drag invalid/unvisited tabs; renderer crash, focus, IME, failure rollback, DPI and GPU endurance. **NO-GO.** 680 tracked targets; source only for this batch. No main changes.


## Batch 102 — actual engineering branch consolidation

Integration branch [engineering/consolidation-candidate](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/consolidation-candidate). Two real multi-parent Git commits were created and the new engineering ref was published without force:
- 01a5f7251ca5387cfe6d1787c135ab86d59c7ce3 merges mask-position-size tip 5dd09629a58289253bea515dc9b7b2156fa0c0aa (which contains stable-tab-surfaces) with release-audit snapshot 2c7ce8825af75262594eb86019d807fe56ac3995. Three-way recursive tree comparison found no conflicting file entries; all 196 merged leaf entries were independently read back and matched.
- d61a7ffc6f868c3bc1056f6b87aafe37f8a243b2 merges navigation-origin-guard tip 9780b214db9e0b1b92553d615c89059e76072e94 into that candidate. The additive offscreen fixture routes were retained, and the optional redirect acceptance block was relocated to a fresh view after the existing history assertions, so its extra navigations do not alter the preexisting back/forward test. All 200 merged leaf entries and both ordered parents verified. The ref was updated non-forced with its prior SHA as the expected head, and the current head was read back.

Nine Python installer regression tests rerun locally and passed, three each from mask-position-size, navigation-origin-guard and document-source-inspector. Local scripts' Git blob identities matched repository blobs 42bb6bc0574409b3f3ac3d75b995cf10e5246786, cc48553731411c5f191064a986a37c002f6a6bd1 and 2bde7ec4eae4b6cd778db6fa23122fed1026b95a respectively. The last is a separate branch and is not included in the integration candidate yet. These synthetic installer regressions do not exercise the merged Servo engine or native browser. The owned-download merge attempt encountered shared Cargo/source context differences; a second manual conflict-resolution attempt exhausted the connector script call budget before publication. The candidate ref was verified unchanged at d61a7ffc6f868c3bc1056f6b87aafe37f8a243b2. No owned-download merge commit is claimed.

Candidate is a source integration checkpoint, not a unified dependency build. Alternative patch manifests coexist and must not all be applied to the same upstream files. In particular select navigation-origin-guard over requested-origin-allocation and profile-loop-boundary for overlapping constellation/script files. Existing response metadata and other vendor overrides need reconciliation against exact source and resolved package identities. Audit records on release-audit are newer than the snapshot in the candidate. Normal-shell retained-split-tabs remains a separate browser integration branch. Before combined Windows acceptance, reconcile all selected upstream patches into a committed pinned Servo checkout, confirm cargo metadata and lockfile resolution, and run the existing individual engine and browser gates before combined execution. Do not interpret a verified Git tree as a successful Rust build.

Still outstanding: owned-download and document-source-inspector source merges, automatic attachment takeover, real vault delivery, document-scoped execution control and disconnect recovery, repeat/multilayer/network CSS masks, OS-enforced isolation, native retained-pane validation, real matched WPT runs, performance/endurance evidence, installer/signing/publication, and the final production browser/engine integration. No compatible prepared WPT browser binaries or Rust/Windows execution available here. **NO-GO.** 681 tracked targets; nine installer tests rerun, zero new Rust/native/WPT results. Main untouched.


## Batches 103–104 — engine and native browser consolidation

Engine integration [engineering/consolidation-candidate](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/consolidation-candidate) advanced non-forced through three actual two-parent merges:
- 176b7de45136b8fa50f12312172bf72824802b3d, owned-download-lifecycle (ca166821da5a3937df6d5bbec0467b0717d5291b). Shared Cargo.toml, api.rs and servo_backend.rs were resolved using exact additive source segments verified against their ancestor. 204 leaf entries verified.
- 52b96b6d25dc9bb1cf26fb1b777518975ff8746a, document-source-inspector (afa16c8d59a4dc9453ba91c316f313a06cfa7c40). Original diff replay verified against the ancestor and reapplied with unique context where the stable-painter source had diverged. 205 leaf entries verified.
- 9eadd00240b6b204be8c9653e8eee31c3198df2e, synthetic-autofill-transport (ada5589c640b53ec948f2729d50feb5b29d1f3d3). Clean tree merge preserving all prior files; 209 leaf entries verified. Read-back confirmed the published branch tip.

Browser integration [engineering/consolidation-candidate](https://github.com/gauravvvvvvvvvv/urn/tree/engineering/consolidation-candidate) created at 0257fcbe41045c46317ec1f9bb262837f9185ed8, merging retained-split-tabs (9f515b53696c4b65c94bd9cf5846e57bc802e172) and credential-vault (8b784ccefea2f7f7788989afeca21110cbba1e06). The vault remains compiled only in isolated Windows tests. 32 leaf entries verified. Advanced to 3236479a0e10f94d074d1973f68be55e520030d4 with owned-download-host (5b5d8421dfa4c3b1267b7b06ad1688925f0892cd). Resolved four source conflicts; command IDs 29/30 collided with existing split controls, so download commands use 44/45 (43 reserved by document inspector). Native shortcut dispatch uses the live SubclassState proxy rather than an incompatible old pointer cast. Explicit download commands refuse temporary preview mode. A connector failure was recovered by separate tree creation, read-back, commit creation and non-forced ref update. All 35 leaf entries verified and ref read back.

Evidence: ran six actual local Python installer suites (17/17 passed) against exact Git blob identities in engine candidate 9eadd00: local-actor-transport 2bde7ec4eae4b6cd778db6fa23122fed1026b95a (3), original-fetch-stream ff2177bcc0c91ed306c5d8cbe53739a84ddc21b0 (2), synthetic-autofill-transport 09a9d2df69a05f5c1b8a8e80a94773eb96263062 (3), host-download-api 218e6d1e0183c563e46ef22dcc27ec2af46331af (3), webrender-alpha-mask 42bb6bc0574409b3f3ac3d75b995cf10e5246786 (3), navigation-origin-guard cc48553731411c5f191064a986a37c002f6a6bd1 (3). These tests do not exercise the actual merged upstream Rust patches or dependency resolution. Local git ls-remote failed DNS resolution; cargo/rustc unavailable. No native/WPT execution.

The browser inspector integration has not yet been merged; engine.lock still points to the earlier minimum revision. Do not use these branches as a unified release build without reconciling the remaining browser source and dependency overrides. Keep real vault delivery disabled until confinement and trusted credential transport are proven. Actual automatic attachment takeover, document-scoped execution controls and bounded disconnect recovery, external/repeated/multilayer masks, OS-enforced site isolation, lazy retained split restoration, native evidence, WPT, distribution and signing remain outstanding. **NO-GO.** 683 tracked targets; five published merge commits plus audit; no main changes.


## Batches 105–107 — integrated browser, combined Servo source preparation and lazy retained tabs

Engine candidate [62c703b](https://github.com/gauravvvvvvvvvv/urn-engine/commit/62c703bc7c48e8577f279db0e63b34be10b73e53), browser candidate [c32df38](https://github.com/gauravvvvvvvvvv/urn/commit/c32df383c4441b9762b65d8d9be246b39477cf5b). Browser merge 645e92d88dc2c232cdc795e5fb7e04eea35b326e integrates document-source-inspector 86575a4 with the previous browser candidate 3236479. All 36 resulting leaf entries and ordered parents verified. Conflicts in Cargo.toml, toolbar.rs, windows.rs and engine.lock reconciled. Preserve command IDs 43/44/45 and existing live subclass proxy. Adapt inspector polling to ActiveEventLoop; retain native confirmation, no persistent site/session/library mode, and no multiprocess debugging. Browser minimum engine revision updated to 62c703bc7c48e8577f279db0e63b34be10b73e53.

Engine candidate adds scripts/apply-candidate.py (b46ccbf), scripts/candidate-patches.json (11df367) and scripts/candidate-cargo.py (9aa1ada). Select seven manifests (host-download-api, local-actor-transport, navigation-origin-guard, original-fetch-stream, response-metadata, synthetic-autofill-transport, webrender-alpha-mask). Do not apply superseded profile-loop-boundary, requested-origin-allocation or document-bound-autofill separately. Source composition retains the existing reviewed vendored net content-blocking and constellation process/sandbox Rust edits, then applies selected replacements. Three Cargo anchors add the content-blocking feature and sandbox path dependency to the pinned Servo workspace manifests. The complete plan comprises 28 modified upstream files plus 2 new files (30 paths). It verifies exact Git blobs, relative paths, duplicate targets, new-file collisions and all replacements before submitting one Git diff to git apply --check; apply rechecks inputs. No mutation of the existing engine vendor source or user working trees. Candidate-cargo.py generates a new external Cargo configuration from pinned workspace dependency declarations and checks a full Cargo metadata graph for one local resolved identity per Servo package (including shared traits), rejecting registry copies, duplicate identities and missing required packages. Does not itself run Cargo. Preserve/reconcile the previously guarded IPC override; storage profile override is not covered by this combined plan. Do not enable persistent-profile until its source and dependency reconciliation is complete.

Local evidence in this continuation: six actual Python tests (three per new script) passed. Exact Git blobs of executed scripts match ebb3849681d80635344f22a2dff6882fd23cc4fe and f2c2fdd2f34abb7bf97fdba12d55400bb6ce0fe7. Tests cover overlay preservation and new-file application, duplicate/collision rejection without source modification, changed vendor and unsafe path rejection, config rendering and local identity acceptance, duplicate/registry/missing package rejection and escaped source paths. Connector checks read back all 89 replacement anchors across the 22 selected source files at the pinned revision, including applying the net/lib and resource_thread anchors after their existing vendor overlays, checked all seven overlay hashes and corresponding existing upstream hashes, and checked three Cargo anchors. This is source/fixture evidence, NOT a full real-checkout git apply, Rust compilation, or actual Cargo graph verification. Local direct clone still fails DNS and cargo/rustc are absent.

Engine commits 83f9f0e and 62c703b adapt document inspection to explicitly selected visible auxiliary painters and cancel on hide. Host still controls active-tab selection and clears results on role changes; this does not expose generic execution commands. Optional offscreen test exercises visible auxiliary source enumeration/redaction and stale cancellation. Browser commits 2ff89d6 and 8af6f17 allow explicit drop of a lazy restored same-workspace tab into secondary pane, start its saved URL once, prevent initial blank URL from replacing the saved address and collapse borrowed split on workspace change. If immediate navigation errors, hide new surface and retain prior role; if old-role release fails after accepted navigation, do not reset lazy flag or replay request. Native acceptance extends the staged browser verifier to assert one initial request, original HWND retained after close/select, unchanged primary selection and membership. Both native tests written but not executed.

### Combined acceptance commands (separate clean checkout; same drive; Python 3.11+; prepared Windows toolchain)

```powershell
# Set to absolute paths for the exact engineering candidates above and a separate
# pristine Servo checkout at 4e136d8ef31b7c4748fbfac606ca463f3efd7537.
$engine = "<urn-engine>"
$browser = "<urn>"
$servo = "<pristine Servo checkout>"
$cfg = "<new absolute path>/urn-candidate-config.toml"
python "$engine/scripts/apply-candidate.py" --self-test
python "$engine/scripts/candidate-cargo.py" --self-test
python "$engine/scripts/apply-candidate.py" --source $servo
python "$engine/scripts/apply-candidate.py" --source $servo --apply
python "$engine/scripts/candidate-cargo.py" --source $servo --config $cfg
# Inspect git diff on the separate Servo checkout. Verify existing guarded
# ipc-channel override is installed and selected; do not overwrite local patches.
Set-Location $browser
cargo --config $cfg metadata --format-version 1 --features local-debugger,owned-download,response-metadata | Out-File -Encoding utf8 candidate-metadata.json
python "$engine/scripts/candidate-cargo.py" --source $servo --metadata candidate-metadata.json
# Inspect any Cargo.lock delta. Only proceed if the graph and IPC checks pass.
cargo --config $cfg check -p urn-browser --features local-debugger,owned-download,response-metadata
cargo --config $cfg test -p urn-browser --features local-debugger,owned-download,response-metadata
Set-Location $engine
$env:URN_DOCUMENT_INSPECTOR_TEST="1"
cargo --config $cfg test -p urn-engine --features servo-backend,local-debugger,owned-download,response-metadata --test offscreen -- --nocapture --test-threads=1
Remove-Item Env:URN_DOCUMENT_INSPECTOR_TEST
# After successful native build/staging, run the actual staged browser verifier.
Set-Location $browser
python scripts/verify-native-browser.py --exe "<staged-preview>/urn-browser.exe" --stable-tabs
```

Native expected markers URN_AUXILIARY_DOCUMENT_INSPECTOR=PASS and stable_normal_host_lazy_split_restoration_once have not been observed. Also run previously documented individual native, security, graphics, downloads, WPT and endurance gates. Do not use the experimental origin guard as a production security boundary. **NO-GO.** 687 tracked targets; six new local Python tests passed, no new Rust, Windows or WPT results. Remaining major blockers: true document-scoped execution debugging/disconnect recovery, automatic attachment takeover, real vault delivery, repeat/multilayer/CORS masks, OS-enforced site isolation, storage/IPC override and lockfile reconciliation, native/WPT performance and endurance evidence, installer signing and publication. No main changes.


## Batch 108 — bounded experimental debugger pause recovery

Separate branch [engineering/debugger-pause-recovery](https://github.com/gauravvvvvvvvvv/urn-engine/tree/engineering/debugger-pause-recovery), tip 700c182204046d96a56d00dd62b8378bed5ee9c3. Commits 8777f440a6e64fba6c3af9930fdc59aa896528b8, ebc54c0e2c1ede7f2fcbdb822884986706116b0b and 700c182204046d96a56d00dd62b8378bed5ee9c3. Combined manifest ae9dba922ea9d601c86088d03039e61420b7f872 includes the existing navigation origin guard (do not apply that older manifest separately) plus bounded native script pause recovery. The branch's candidate patch selector points at the combined manifest.

The script pause loop returns a boolean outcome. When built with URN_EXPERIMENTAL_DEBUG_PAUSE_LEASE=1, it waits at most 100ms per receive and checks a hard 30-second deadline and thread shutdown between messages. An ordinary resume returns true; timeout, shutdown, receive error or already-revoked state returns false and disables subsequent unscoped execution commands on that script thread. DebuggerGlobalScope reports a failed/missing native channel as false and propagates the nested-loop result through a boolean WebIDL return. JavaScript terminally marks execution revoked after a failed pause, clears stepping state and prevents later interrupt/resume/set/clear breakpoint listeners and old breakpoint hooks from rearming suspension. The old handlers may remain allocated; cleanup of their actual SpiderMonkey registrations is not established. The timeout is a bound on channel waiting between handlers, not a guarantee against a handler that itself blocks. Without the compile-time flag the legacy wait is not bounded.

**Executed evidence:** three actual Node tests passed against copied exact inserted JS fragments (Git blob 373743125902eac904a758a432e6acec0859133c matched the fragment object derived from committed manifest). Executed test script blob 17291b201103389cbbe6abc326bee20ade2eed71 matched the committed file. Normal resume, terminal revocation/stepping cleanup and four inert execution listener guards exercised under mocked native callbacks, not a real SpiderMonkey runtime. Seven-file combined manifest has 41 replacement anchors; exact pinned source preflight checked. Rust deadline tests written but not compiled/run. No direct per-client disconnect notification is implemented; the shared sender can outlive a disconnected client, which is why the hard lease is necessary as a fallback. This does not bind individual breakpoint, resume, interrupt or step requests to a committed-document generation. Do not enable execution control in normal browsing.

```powershell
# Separate pristine pinned Servo checkout; use engine debugger-pause-recovery branch.
node --test scripts/test-debugger-revocation.mjs
python scripts/apply-candidate.py --source "<pristine Servo checkout>"
python scripts/apply-candidate.py --source "<pristine Servo checkout>" --apply
Set-Location "<pristine Servo checkout>"
$env:URN_EXPERIMENTAL_DEBUG_PAUSE_LEASE="1"
cargo check -p servo-script --features devtools
cargo test -p servo-script --features devtools --lib urn_pause_lease_tests -- --nocapture
```

Rebuild the isolated existing local debugger fixture with the selected source graph and flag; pause a controlled synthetic script, revoke/disconnect the local client without Resume, and verify execution proceeds within the lease when no handler blocks. Repeat with ordinary resume before deadline and thread shutdown. Verify old hooks cannot cause another pause, no exposed listener, and no stale reply presented as a current pause. No such native result has been observed. This branch is not merged into the current engine/browser candidate. **NO-GO.** 688 tracked targets; nine executed local tests in this continuation (six Python and three Node), zero Rust/Windows/WPT executions. No main changes.
