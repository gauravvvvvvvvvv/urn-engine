# Experimental persistent profiles and page zoom

Source integration only; Windows compilation and acceptance pending. This branch is independent of the existing native preview and must not be merged into a release until its profile and security gates pass.

## Source audit and changes

- Servo [Opts](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/config/opts.rs) exposes config_dir and temporary_storage. [Servo builder](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/servo.rs) forwards these to resource and storage threads. The default URN mode still supplies no directory and uses temporary storage.
- [Network resource thread](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/resource_thread.rs) reads and writes public cookies, HSTS and HTTP auth cache under the config directory. These are sensitive; no encryption or credential-vault claim.
- [Storage thread](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/storage/storage_thread.rs) originally gives the private group the same configured directory as the public group. [Web Storage](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/storage/webstorage/mod.rs) uses localstorage.json and origin-specific SQLite files. URN's guarded storage override changes the private group to None and temporary storage to true. It deliberately does not claim complete private browsing.
- [IndexedDB factory](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/storage/indexeddb/mod.rs) does not receive the profile directory in this revision. IndexedDB persistence is still open.
- [WebView page zoom](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/webview.rs) exposes actual layout zoom. URN forwards 0.25–5.0, rejects nonfinite/out-of-range values and preserves the default unsupported trait method for other backends.

The feature marker in the patched servo-storage package is a build-time integration guard, not a security certification. The profile helper requires an existing dedicated empty or previously marked directory, a format marker and an exclusive Windows writer lock. It retains the lock until Servo shuts down. Do not use hostile, shared or important existing directories. The application is still unsandboxed.

## Local acceptance (Muse / Windows x64)

First preserve the existing local patches. Do not switch a dirty checkout blindly. Apply the branch changes using a reviewed merge or cherry-pick of the engineering commits into the existing phase1-native-preview working branch. The storage installer modifies only the workspace manifest, lockfile and a new vendored directory. It checks the pinned registry archive and exact source anchor; it makes no network request.

```powershell
. ./scripts/enter-windows-dev.ps1
$env:CARGO_BUILD_JOBS = "1"
python upstream/patches/profile-isolation/apply.py --repo .
python upstream/patches/profile-isolation/apply.py --repo . --apply
cargo fmt --all
cargo test --locked -p urn-engine --features "persistent-profile,servo-multiprocess" --lib
cargo xtask test --features "persistent-profile,servo-multiprocess,brave-content-blocking" --test profile_persistence -- --nocapture
```

The first installer run must print verified archive/anchor/lock delta without editing. The second must print applied override and backup path. Cargo metadata is locked and offline; on failure the installer rolls back. Expected profile test output includes `PASS: actual layout zoom changed expected pixels and reset.` and `PASS: cookie and localStorage persistence across host restarts, distinct profile isolation, and temporary-storage reset.` If a check fails, retain the full failure log; do not modify expected output to make it pass.

Build native reference host if these pass:

```powershell
cargo xtask build --features "persistent-profile,servo-multiprocess,brave-content-blocking"
```

Set URN_SITE_PROFILE_DIR to a fresh dedicated existing directory only for controlled testing. No real credentials, no untrusted content. Separate normal/private profiles, IndexedDB persistence, encryption, full origin partitioning, clear-site-data and crash durability remain open. Actual renderer confinement is a separate mandatory release gate.
