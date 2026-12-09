# Architecture and migration

## Goal

Native Rust ownership of browser and engine code. Transitional dependencies on C/C++ (including SpiderMonkey) are allowed only when explicit. A strictly Rust-only engine remains a long-term goal; do not claim it is achieved.

## First engineering gate: Gecko baseline

1. Pin a supported Firefox/Gecko source revision and its toolchain.
2. Reproduce a Windows x64 build and run its test suite.
3. Investigate a minimal native embedding boundary, including event loop, process startup, rendering surfaces and input. Gecko is not a stable general-purpose embedding SDK.
4. Inventory existing Rust components and map C++ boundaries, including XPCOM and IPC.
5. If embedding is infeasible, evaluate Servo as an alternative runtime and document the compatibility tradeoffs before selecting it.

## Migration

Start with isolated, testable subsystems. Reuse upstream Rust implementations where compatible. Do not mechanically translate the entire Gecko tree. Require differential tests against Gecko, relevant Web Platform Tests, fuzzing and regression coverage before replacing a component.

Proposed components: HTML parsing, DOM, CSS/Stylo, layout, WebRender, networking, storage, JavaScript runtime, content filtering and IPC. DOM, layout and JS are coupled and need their own design reviews.

## Security

Preserve sandboxing, process isolation, same-origin enforcement, certificate validation, storage partitioning and timely upstream security updates. Audit every FFI boundary and document its unsafe invariants. No release should be recommended for untrusted browsing until isolation and compatibility gates pass.

## API

The embedding API starts deliberately small. It is provisional, not a stable ABI; navigation lifecycle, rendering surfaces, input, events and profiles require further design.
