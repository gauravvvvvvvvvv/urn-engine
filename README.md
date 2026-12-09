# Urn Engine

An experimental Rust-native web engine for [Urn](https://github.com/gauravvvvvvvvvv/urn).

Our goal is to progressively replace Gecko's non-Rust subsystems while preserving web compatibility and security. Existing Rust components, including Stylo and WebRender, and suitable Servo code are candidates for reuse. Gecko is a reference and potential transitional runtime, not yet an integrated backend.

## Status

This repository currently contains an embedding API scaffold only. It cannot navigate, execute JavaScript, render pages or safely process untrusted web content.

## Development

```sh
cargo test --workspace
```

See [architecture](docs/architecture.md) for the migration and acceptance gates.

MPL-2.0. Upstream components retain their original licenses and notices.
