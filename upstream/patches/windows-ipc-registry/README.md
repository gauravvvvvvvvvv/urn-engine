# Windows IPC retained-process registry

Requires the previously tested `windows-ipc-bootstrap` installation against the exact ipc-channel 0.23.1 crate. It makes the actual Servo host retain process objects obtained from its own launcher, using Windows handle rights already required by ipc-channel. No new IPC framework or dependencies.

The host enables a one-way strict policy before spawning content processes. It registers the actual child process handle (not a serialized PID), retains a duplicate with PROCESS_DUP_HANDLE rights, and drops the registration with its process-manager entry. Both existing IPC send and receive handle-recovery paths resolve remote process IDs through the same registry. Unknown remote process IDs are rejected instead of opened; invalid out-of-band metadata or failed recovery becomes an IPC error rather than silently discarding the attachment metadata. Self transfers remain supported. Unmodified standalone users and the child-side transport retain legacy behavior.

**Limitations:** not a complete handle broker. The existing message format still carries raw handle numbers and its target PID; an authenticated or registered peer does not thereby prove ownership of an individual handle, and forwarding endpoint ownership is not validated. The child still uses the existing OpenProcess path; AppContainer tokens are not enabled. A registration removed while an operation already owns a duplicate does not cancel that in-flight operation. This patch restricts process-object selection, not filesystem, network or per-handle rights. Do not mark renderer isolation complete.

Run on the already verified Windows checkout:

```powershell
python upstream/patches/windows-ipc-registry/apply.py --repo .
python upstream/patches/windows-ipc-registry/apply.py --repo . --apply
cargo fmt --all
cargo test --locked -p urn-engine-sandbox --test ipc_registry -- --nocapture
cargo test --locked -p urn-engine-sandbox --test ipc_bootstrap -- --nocapture
cargo xtask test --features servo-multiprocess,brave-content-blocking --test multiprocess -- --nocapture
```

The dedicated test checks a real same-process channel transfer, denial of a 128 KiB fragmented send to an unregistered child, successful transfer after registration, denial after registration removal while the child is still live, and verified payload receipt. The Servo test checks actual browser launch/IPC, JavaScript, pixels, shutdown and host death. Source staged, not Windows-built. The guarded installer makes no lockfile changes and rolls back its edits on validation failure. Preserve all local changes and do not push yet.

Upstream: [ipc-channel 0.23.1 publication commit](https://github.com/servo/ipc-channel/commit/7448f0ef5cf2754043518f40eacdc9c3eb00c728). MIT OR Apache-2.0 upstream code; URN adaptation MPL-2.0. Windows API handle ownership model, not a Chromium code port.
