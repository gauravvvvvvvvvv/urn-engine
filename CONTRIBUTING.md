# Contributing

Use the pinned toolchain and Rust 2024. Keep Servo types within the backend and record user-visible capabilities in the public contract.

```powershell
cargo xtask check
cargo test --locked
cargo xtask security
```

For engine changes, build the native host and run the [Servo integration checks](docs/development/servo-baseline.md). Record the upstream revision, features, environment and observed results in [Phase 1 progress](docs/phase-1/progress.md). Compare with the unmodified upstream checkout before changing test expectations.

All verification is local. Do not introduce GitHub Actions, hosted CI workflows or automatic remote artifact uploads. Use `pwsh -File scripts/verify-phase1.ps1` and keep generated evidence under `target/verification/`. Record only observed results; the full engine must be tested on Windows before declaring Phase 1 complete.
