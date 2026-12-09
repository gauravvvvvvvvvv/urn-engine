# Urn Engine contributor instructions

- Rust 2024, Windows x64 first, Servo pinned in upstream/servo.lock.
- GitHub is source control only. Do not add, enable, trigger or rely on GitHub Actions, hosted CI, remote builds, or automated artifact uploads. Run checks on the local Windows workstation.
- Preserve existing source, dependency locks, native toolchain compatibility and upstream licenses.
- Do not replace actual rendering or network behavior with mocks or success-returning stubs.
- Check the exact Servo revision before changing embedding API calls.
- Use cargo xtask check, cargo xtask build, cargo xtask test, cargo xtask check-engine, cargo xtask security and cargo xtask audit.
- Use scripts/verify-phase1.ps1 for local evidence. Read docs/development/local-verification.md and docs/phase-1/acceptance.md.
- Record real results only. An unavailable tool, skipped test or source review is not a verified build.
- The Windows AppContainer probe is not a renderer sandbox. No untrusted browsing, credentials or real personal profiles until real renderer isolation and security gates pass.
- No force pushes or unrelated environment changes.
