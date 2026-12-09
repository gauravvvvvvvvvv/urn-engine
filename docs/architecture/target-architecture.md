# Target architecture

Keep the public `Session` contract as the embedder boundary. The engine adapter coordinates views, input, navigation, frames, permissions and network policy. Browser application state such as profiles, tabs and bookmarks stays outside document and render state. [Current contract](../../crates/urn-engine/src/api.rs)

Allow a component replacement only when the existing and proposed implementations can consume the same input data and produce testable equivalent output. Start with bounded boundaries such as image decode, filtering decisions and platform presentation. DOM, script tracing, style, layout and display lists have coordinated lifetimes, so maintain those as a coherent engine integration while the interfaces mature. [Adoption matrix](component-adoption-matrix.md)

The five phases progress from the local foundation to compatibility, security and isolation, professional browser chrome and a daily-driver beta. Performance and reproducibility remain acceptance requirements across all phases. [Phase 1 gates](../phase-1/acceptance.md)

See [component contracts](component-contracts.md), [threading](threading-model.md), [processes](process-model.md) and [decision records](adr/).
