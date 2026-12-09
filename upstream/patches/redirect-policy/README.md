# URN: target-aware redirect filtering

This is a source-adaptation kit for the pinned Servo v0.8.0, intended to be applied to the latest Windows working tree. It deliberately does not change the active dependency graph until the installer has verified the local package and source anchors. The committed main branch predates locally verified offscreen and window fixes; do not replace that working tree with this branch.

From the current urn-engine checkout (Python 3.11+ and the existing developer shell):

```powershell
git fetch origin
git merge --ff-only origin/engineering/servo-redirect-policy
python upstream/patches/redirect-policy/apply.py --repo .
python upstream/patches/redirect-policy/apply.py --repo . --apply
cargo xtask test -- --nocapture
```

If a fast-forward would conflict with local changes or the histories have diverged, do not reset/stash blindly. Extract this directory from the branch into a temporary location with git archive and run its apply.py against the existing checkout, or manually review the integration. The installer changes only Cargo.toml, Cargo.lock, the policy and backend source, the new integration test, and the isolated vendor directory. It requires the checksum-matching cached published crate (or --archive), backs up the originals and rolls back on unexpected dependency changes. No downloads, cargo clean, CI, or automatic commits. A source override invalidates the affected crate and reverse dependencies; preserve the existing caches.

Acceptance: the new actual_redirect_targets_are_checked test must execute and pass with the servo-backend enabled; all existing offscreen and stress checks must still pass. No Windows build or runtime result is claimed here. This change is not CSS masking, Brave ad blocking, renderer isolation, or Phase 1 closure.

See PROVENANCE.md for scope and licensing.
