# Windows abnormal renderer exit routing

This patch requires the locally verified Phase 1 batch. Servo v0.8.0 already has a script-panic handler that notifies the embedder, builds a crash-page pipeline and cleans up dead pipelines. Its lifeline process removal previously only waited for the process. URN now associates script process entries with their existing ScriptEventLoopId, checks the Windows process exit code on the retained handle, and routes a nonzero exit to the upstream handler when pipelines remain. During shutdown it removes dead pipelines without requesting a replacement. Clean exit and non-Windows behavior remain unchanged. Service-worker recovery is not implemented here.

The added test starts an isolated test browser host, loads and paints a real page, then signals the original test subprocesses to exit nonzero via a fixture-only control file listing exact PIDs. This is not a new browser API or production child behavior. The same host must emit a Crashed event and create a fresh view that executes JS and paints correct pixels in new subprocesses. No unrelated system processes are killed. The outer harness bounds runtime and checks cleanup. A pass is evidence of new-view recovery after losing content children, not same-tab reload, unrelated-tab survival, site isolation or a complete sandbox.

CSS masking source audit: pinned Servo layout display_list/mod.rs builds WebRender stacking contexts and backgrounds; display_list/stacking_context.rs adds clip-path clips, but neither path handles CSS mask-image. A complete implementation requires actual mask resources, sizing, composition and SVG fragment resolution at the layout/paint boundary, not a fake supports flag or a rectangular clipping substitute. CSS gate remains blocked.

Run:
```powershell
python upstream/patches/windows-live-crash/apply.py --repo .
python upstream/patches/windows-live-crash/apply.py --repo . --apply
cargo fmt --all
cargo xtask test --features servo-multiprocess,brave-content-blocking --test multiprocess -- --nocapture
```
The source is staged, not Windows-compiled. The installer checks local anchors and rolls back on metadata failure. No changes to Cargo resolution, no push or cache cleaning. Actual AppContainer renderer tokens and authenticated per-handle brokering remain open.
