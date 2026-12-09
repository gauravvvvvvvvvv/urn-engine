# Local Phase 1 verification (Windows x64)

GitHub is source control only. Builds, tests, dependency audits and packaging happen on the developer's workstation. No GitHub Actions, hosted CI or remote artifact uploads.

## 1. Prepare the existing environment

Use x64 PowerShell 7. The setup script finds Visual Studio and LLVM, validates the SDK and checks the SpiderMonkey archive against the workspace pin. When CMake or Ninja is missing from `PATH`, it checks for the Visual Studio CMake Tools component in the installed instances. It configures the current shell, preserving the dependency cache and build profile.

Follow [the pinned baseline instructions](servo-baseline.md). On the originally audited VS 2026/MSVC 14.52 installation, use matching LLVM 22+ with its resource headers. If needed, use MSVC for AWS-LC as documented there. Do not use TLS-bypass flags or change the locked dependency graph to get a build to pass.

```powershell
git status --short
. ./scripts/enter-windows-dev.ps1
cargo xtask doctor
```

Use `-LlvmBin` and `-MozJsArchive` to pass alternate local paths. `URN_LLVM_BIN`, `MOZJS_ARCHIVE` and `URN_SERVO_CHECKOUT` can also be set for the current shell. Preserve the build profile used by the warm cache. The baseline guide records separate flags for the isolated upstream build.

Install cargo-deny 0.22.3 if it is not already available:

```powershell
cargo install cargo-deny --version 0.22.3 --locked
```

## 2. Automated local checks

```powershell
pwsh -File scripts/verify-phase1.ps1
```

The script records commands, exit codes, durations, a source revision, dirty-checkout status, separate logs and report.json in target/verification. It does not install dependencies or publish artifacts. Failed and skipped checks are distinct. A zero exit status is not a claim that every manual release gate passed.

For the previously cloned upstream source, set URN_SERVO_CHECKOUT to its path and add -Baseline. For selected WPT tests, run cargo xtask wpt --help and choose paths that exist in the pinned checkout. Pass -WptPaths to the PowerShell script if desired. Use comparable build feature sets for upstream and Urn reports; do not treat upstream-only WPT as an Urn-specific compatibility measurement.

## 3. Native smoke fixture

In the first terminal, from urn-engine:

```powershell
python -m http.server 8000 --bind 127.0.0.1 --directory tests/fixtures
```

In another terminal, with the same compiler environment:

```powershell
cargo xtask demo http://127.0.0.1:8000/index.html
```

The reference embedder is a native test host, not the final Urn browser. Use only local or trusted test content. Do not sign into websites or enter credentials.

| Check | Expected result |
|---|---|
| Startup | Native window opens and page is displayed |
| DOM/JavaScript | Fixture title changes to Urn fixture ready and report is visible |
| CSS | Grid layout and styled cards render |
| Canvas/storage | PASS or a recorded upstream limitation |
| Input | Clicking increments count; typing updates echo |
| Cursor | Link shows pointer; text field shows text cursor |
| Selection/clipboard | Text can be selected and copied/pasted |
| IME | Composition commits text without duplicates |
| Navigation | Second page loads; back/forward and reload work |
| Views | Open, switch and close multiple independent views |
| DPI | Resize, minimize, restore and move across monitor scaling |
| Shutdown | Close window and confirm process exits |

Record observed PASS, FAIL, SKIP or unsupported with the exact source revision. Stop is explicitly unsupported by the pinned embedding API. Do not mark it as working. Use the automated screenshot and HTTP tests for objective evidence in addition to this manual smoke test.

## 4. Optional stress workload

```powershell
$env:URN_ENGINE_STRESS = '1'
try {
    cargo xtask test -- --nocapture
} finally {
    Remove-Item Env:URN_ENGINE_STRESS -ErrorAction SilentlyContinue
}
```

This adds 1,000 navigations, 500 view lifecycle cycles and 1,000 resize/presentation cycles to the normal offscreen tests. Timings are printed to the terminal; redirect or capture them if needed. It does not measure peak memory or prove absence of leaks; use local Windows profiling tools for memory, CPU, GPU and endurance measurements.

## 5. Preview package

```powershell
pwsh -File scripts/verify-phase1.ps1 -Package
```

The preview is placed under a fresh timestamped target/preview directory. Test the executable from that directory, verify checksums.sha256 and confirm all runtime resources are present. It remains a controlled-development candidate, even if all selected checks pass. Dependency advisories remain visible in the local audit.

## 6. Evidence and unresolved gates

Keep logs under target/verification; do not commit logs containing host paths or other private information. Summarize redacted results in docs/phase-1/progress.md.

Full Phase 1 closure still requires the native build and runtime, upstream comparison, supported WPT coverage, TLS/origin tests, performance and endurance evidence, reviewed dependency findings, packaged-executable smoke test and final audit. The stop operation and correlated terminal navigation identifiers require upstream integration work. A standalone AppContainer probe is not a sandboxed Servo renderer. Actual renderer isolation is mandatory before daily use.
