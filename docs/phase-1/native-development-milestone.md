# Phase 1 native development milestone

## Already observed on Windows

The consolidated local batch at source revision b7d731f (with installed source adaptations) passed malformed IPC validation, bootstrap and registry tests, the full workspace integration including multiprocess Brave and redirect counters, the AppContainer synthetic-file probe, and the native debug build. The 1,000 navigation loop measured 17.3707 ms median and 19.8283 ms p95; 500 view lifecycle cycles took 326.4053 ms and 1,000 resize cycles took 5.7112445 s. Those are local debug fixtures, not real-world website benchmarks. The CSS mask gate failed. Actual content tokens are unsandboxed. The subsequent live-crash correction has not yet been verified.

## New native reference-host batch

- Existing native edit and combo controls now show sanitized page titles and independent tab state, disable unavailable history actions, preserve a focused address edit, and support standard browser accelerators in native controls and page input.
- Existing rust-url and RequestPolicy handle address entry: implicit HTTPS for recognizable hosts, explicit HTTP for fixtures, no implicit search provider and no local files or privileged URL schemes.
- Coalesce host wake events with a shared atomic flag. This removes duplicate queued wakeups, but performance impact needs a matched benchmark.
- Unit tests cover address normalization and rejection, bounded tab labels and command mapping.
- A Windows-only local preview verifier builds with both existing optional features, stages a fresh directory with the executable and ANGLE DLLs, checks hashes, and launches that copy from the staged directory with actual subprocess execution. It exercises address submission, back/forward, tab labels and selection, closing a tab, privileged address rejection, reload and clean host shutdown through the real native control message route. It is not a substitute for physical pointer, keyboard, clipboard, IME or cross-monitor DPI testing.

Run in the existing compiler shell:
```powershell
cargo fmt --all
python upstream/patches/phase1-acceptance/verify.py --repo . --stress --native-preview
```

For a manual native input check, open the fixture directory using a loopback HTTP server:
```powershell
python -m http.server 8000 --bind 127.0.0.1 --directory tests/fixtures
```
Then open http://127.0.0.1:8000/native-browser.html in the development executable. Check Ctrl+L, Ctrl+T/W, Ctrl+Tab/Shift+Tab, F5, click count, input echo, selection/copy/paste, IME commit and wheel scroll. No credentials or untrusted pages. Native preview is a local artifact, not a complete distribution or an assertion of safety.

## Gates still open

| Gate | State |
|---|---|
| Abnormal renderer exit / fresh-view recovery | Correction staged, local evidence pending |
| Actual renderer token confinement and authenticated handle brokering | Blocked |
| CSS masking and broader WPT compatibility | Blocked |
| Physical native input, cross-monitor DPI | Pending |
| Dependency advisories and full third-party distribution inventory | Pending |
| Matched performance and extended endurance | Pending |
| Media playback | Dummy backend; optional GStreamer integration not yet resolved |
| Phase 1 final release | Not approved |

The new source is not Windows-compiled here. No dependency additions or changes to the existing lock graph, no hosted CI, no publication. Source provenance: pinned [Servo desktop GUI](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/ports/servoshell/desktop/gui.rs), Windows native controls and the existing rust-url dependency. The native test checks the actual Urn host, not a new browser engine.

### Rendering follow-up

The pinned layout engine already reuses Stylo and WebRender, but the CSS mask-image paint path is absent. WebRender exposes an image-mask clipping API; adding a compliant path requires the computed mask layers, resource and SVG resolution, mask geometry and alpha/luminance compositing. Do not treat ordinary rectangular clipping or a changed screenshot expectation as CSS masking support. Continue with a targeted upstream-compatible layout patch after the native verification.

The consolidated verifier now distinguishes the fresh-view crash-recovery result from same-tab recovery, and native preview controls from physical input and complete release packaging. Use `--audit` to include the existing dependency audit; its failures remain visible. The new changes are not yet compiled or tested on the user's workstation.
