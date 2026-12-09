<!-- URN engineering maintenance -->
# Urn Engine

Urn Engine is an experimental, independently embeddable Rust web engine for Windows x64. The `0.1.0-dev` workspace uses Servo as the Phase 1 rendering foundation. Gecko serves as an architecture and compatibility reference.

Phase 1 is in development. Use controlled fixtures and trusted test content. See the [verification record](docs/phase-1/progress.md) and [security scope](SECURITY.md).

## Development (local Windows only)

GitHub is used for source control only. Urn does not run GitHub Actions or other hosted CI.

```powershell
cargo test --locked
cargo xtask check
cargo xtask security
```

Set up the [Windows build dependencies](docs/development/servo-baseline.md) before building the reference host and running the Servo integration test.

```powershell
cargo xtask build
cargo xtask demo http://127.0.0.1:8000/
cargo xtask test
```

For one-command local verification and evidence logs, run `pwsh -File scripts/verify-phase1.ps1`. See the [local verification guide](docs/development/local-verification.md) for the prerequisites, smoke fixtures, optional stress runs and packaging.

See the [embedding architecture](docs/architecture.md), [contributor guide](CONTRIBUTING.md) and [third-party components](THIRD_PARTY_NOTICES.md). Urn Engine is licensed under [MPL-2.0](LICENSE).
