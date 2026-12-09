# Windows IPC bootstrap peer verification

Exact upstream: ipc-channel 0.23.1, publication commit [7448f0e](https://github.com/servo/ipc-channel/commit/7448f0ef5cf2754043518f40eacdc9c3eb00c728), MIT or Apache-2.0. The installer verifies the cached registry archive against the existing lockfile checksum and patches two exact source anchors. The Windows named-pipe API GetNamedPipeClientProcessId supplies the kernel's client PID; the patched Servo launcher passes the PID of its actual job-supervised child, while retaining the owned process handle. Unverified clients are rejected before the first receive/deserialization. Existing upstream accept remains unchanged for unrelated clients. No dependency upgrades, new package versions or alternative IPC system.

This is bootstrap peer verification, NOT a complete IPC security boundary. It does not establish identity for transferred handles or subsequent endpoints, prevent an already-compromised expected peer from crafting malformed messages, remove PROCESS_DUP_HANDLE permissions, or enable AppContainer renderer tokens. The pinned 0.23.1 implementation still uses a serialized target_process_id and raw handles in OutOfBandMessage::recover_handles. Subsequent handle transfer needs authenticated ownership, broker-controlled duplication with bounded rights, and malicious-input testing. No renderer security claim.

Local installation (preflight first):

```powershell
python upstream/patches/windows-ipc-bootstrap/apply.py --repo .
python upstream/patches/windows-ipc-bootstrap/apply.py --repo . --apply
cargo fmt --all
cargo test --locked -p urn-engine-sandbox --test ipc_bootstrap -- --nocapture
cargo xtask test --features servo-multiprocess,brave-content-blocking --test multiprocess -- --nocapture
```

The new test requires a real correct client PID and actual transferred IPC sender to work; another process connects without sending anything and must be rejected before payload receipt. The existing Servo regression test exercises the real launcher. The installer rolls back modified workspace files and new files/directories on metadata failure and retains backups. Source changes are staged, not Windows-compiled. Do not push until consolidated Phase 1 acceptance.
