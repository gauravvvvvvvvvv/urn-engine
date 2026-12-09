# Component contracts

| Boundary | Ownership and data | Failure and verification |
| --- | --- | --- |
| Host → engine | Host owns native handles and event loop. Commands carry typed view IDs, physical pixels and validated navigation URLs. | Close and destroy before dropping surfaces. Unsupported operations return typed errors. Verify focus, visibility and stale view IDs. |
| Engine → document | Servo owns pipelines, DOM roots, script GC and document lifetimes. Urn keeps view handles and pending host requests. | Superseding initial requests replace the queued URL. Terminal event attribution and host cancellation remain upstream work. |
| Document → rendering | Script and layout hand display lists to WebRender. The host GPU context or software surface owns presentation. | Offscreen frames need explicit painting. Test screenshots by pixels and retain asynchronous completion. |
| Fetch → policy | Servo calls the trusted adapter before supported network fetches. Scope covers the actual hook's metadata. | Preserve TLS and origin checks. Verify blocked targets through server-side counters. |
| Engine → storage and media | Servo owns ephemeral storage and selects the compiled media backend. | Persistent profile ownership and real media are future feature decisions with explicit capability tests. |
| Engine → accessibility | Native host owns the platform integration. Servo can generate tree updates if activated. | Preserve user focus and coordinate conversion. Validate event delivery before enabling it in the host. |

Evidence starts with the [public API](../../crates/urn-engine/src/api.rs), [Servo adapter](../../crates/urn-engine/src/servo_backend.rs) and [local integration test](../../crates/urn-engine/tests/offscreen.rs).
