# Brave network content filtering — first integration

Status: source implementation only; Windows compilation and runtime verification pending. This branch requires a locally resolved Cargo.lock before locked builds. No existing renderer isolation guarantees have changed.

Adopted: Brave adblock-rust v0.13.6 (MPL-2.0). The adapter uses its FilterSet, Engine, Request and should_block interfaces directly. No independent rule parser, matcher, HTTP stack, background service, or extension runtime is introduced. The default single-thread feature is disabled so the matcher can be shared across Servo network threads; the embedded domain resolver and full regex matching are enabled. Exact version pin; Cargo.lock must record the resolved transitive dependencies and checksums.

- https://github.com/brave/adblock-rust/tree/v0.13.6
- https://github.com/brave/adblock-rust/blob/v0.13.6/src/request.rs
- https://github.com/brave/adblock-rust/blob/v0.13.6/src/engine.rs
- https://github.com/brave/adblock-rust/blob/v0.13.6/src/blocker.rs

The existing patched Servo Fetch interceptor evaluates the current request URL and its actual Fetch origin. It never trusts Referer as the initiator. It skips unresolved and opaque origins and browser-internal requests. It does not block top-level documents. Resource type mapping is initial and Destination::None is an approximation for fetch/XHR. The source origin is not the authoritative top-level site; do not advertise full Brave Shields parity. Matching exceptions cannot bypass URN's independent host-deny policy. Redirect hops are filtered before contacting the destination. Only network cancellation is implemented; URL rewriting, resource replacement, cosmetic filters, scriptlets, CSP rules, separate WebSocket paths, site-level exceptions, updates and full frame attribution are not implemented. No list is bundled or automatically downloaded.

## Verify locally (Windows)

```powershell
. ./scripts/enter-windows-dev.ps1
cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc > $null
git --no-pager diff -- Cargo.lock
cargo fmt --all
cargo xtask test --test redirect_policy -- --nocapture
cargo xtask test --features brave-content-blocking --test redirect_policy -- --nocapture
cargo xtask build --features brave-content-blocking -j 4
```

Inspect lockfile for unexpected version changes before committing. The redirect test checks all earlier security assertions in both configurations, plus actual network blocking, a matching exception, and a blocked redirect destination in the enabled configuration. Full suite and stress tests still required.

To test the native demo with a trusted local ABP list:

```powershell
$env:URN_ADBLOCK_FILTERS = 'C:\path\to\your-filter-list.txt'
& ./target/debug/urn-engine-demo.exe 'https://example.com'
Remove-Item Env:URN_ADBLOCK_FILTERS
```

Without the feature or without an explicit list, filtering is disabled. No changes to the separate browser app, build profiles, or hosted CI. Source override remains MPL-2.0 with original Servo notices.
