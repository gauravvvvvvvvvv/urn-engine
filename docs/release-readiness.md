# URN release readiness — engineering audit, 2026-12-09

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
| Release audit | engineering/release-audit | 616-item tracker and inventory generator; two synthetic Python tests passed in Linux (blob f101ad9ebc476b21866c0f2c8a5dd2d8479910ea) |

The [capability tracker](../architecture/capability-tracker.csv) preserves 167 historical entries and adds 449 detailed targets. Component-level references are not assertions of implementation or complete file-level source review. The new acceptance status cells distinguish unassessed, implemented, test-written, previously verified and actually executed synthetic tests. No individual added target is credited as Windows-verified.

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
