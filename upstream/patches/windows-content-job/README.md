# Windows content job integration

Source adaptation for Servo v0.8.0, revision 4e136d8ef31b7c4748fbfac606ca463f3efd7537. The launcher uses the existing URN AppContainer probe's Windows Job Object helper. Original Servo source is MPL-2.0. The cached registry archive is verified against Cargo.lock and its checksum before extraction. No downloads or dependency version changes by the installer; no cache deletion.

This is **job supervision, not AppContainer token sandboxing**. The existing Windows IPC transport requires PROCESS_DUP_HANDLE on peers. Do not widen privileged broker process access to make a token sandbox work. See docs/security/windows-isolation.md.

Run from the workspace in the initialized Windows developer shell:

```powershell
python upstream/patches/windows-content-job/apply.py --repo . --apply
cargo fmt --all
cargo xtask test --features servo-multiprocess,brave-content-blocking --test multiprocess -- --nocapture
cargo xtask security
```

The installer preserves unrelated local modifications and rolls back the manifest/lockfile/new vendor directory on failure. The override is required for the new descendant-process test. After passing, commit Cargo.toml, Cargo.lock, the new vendor directory and the explicitly reviewed source changes. The installer is for first application only; subsequent checkouts with the committed override do not run it.

A failed bootstrap may abort the experimental host after 30 seconds rather than falling back to uncontained execution. No claim of verified Windows compilation or runtime security before tests. Filesystem/network access, broker handle transport and crash recovery remain open.
