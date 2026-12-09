# Windows isolation prototype

The standalone test models a trusted launcher and a less-privileged child. The launcher confirms it can read a synthetic file and then requires the child to report an actual Windows access denial.

- The launcher creates a disposable AppContainer profile with zero capabilities. It grants that profile read and execute access to a disposable executable copy and its directory.
- The process starts suspended with an explicit list of two pipe handles. It joins a kill-on-close, one-process Job Object before running. The launcher supplies a minimal environment and waits up to five seconds.
- The child checks its own token for AppContainer membership. Each side validates one eight-byte protocol frame with an explicit version and operation. The channel grants zero host file, shell or browsing operations.
- The test on Windows 11 build 26300 observed `ERROR_ACCESS_DENIED` for the synthetic file, rejected a malformed request in the child and terminated a stalled child. The protocol unit test rejected short, oversized and malformed frames.

Servo v0.8.0 lacks a Windows content-process sandbox profile and its Windows multiprocess path starts unsandboxed children. The prototype has no direct connection to the rendering backend. [Servo process startup](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/constellation/sandboxing.rs)

Renderer isolation requires a launcher integration and resource inventory for Servo IPC, SpiderMonkey, fonts and GPU surfaces. AppContainer or a compatible restricted-token design needs explicit resource grants and testing of file, network, process, handle and named-object access. Job Objects supervise the process. Token and ACL policy control file access. [Microsoft AppContainer guidance](https://learn.microsoft.com/en-us/windows/win32/secauthz/implementing-an-appcontainer)


## Renderer job supervision integration (source staged; Windows verification pending)

The Windows launcher adaptation uses the same one-process, kill-on-close Job Object helper as the AppContainer probe. Each actual Servo content child is created suspended with no inherited handles, assigned to a unique parent-owned job, verified to be in that job, then resumed. The process manager retains the process and job handles and waits with a bounded termination fallback. No uncontained fallback. Bootstrap has a 30-second fail-closed watchdog: a stuck upstream IPC accept/send aborts the host, closing its job handles rather than leaving an unbounded startup hang. Host abort is not graceful crash recovery.

This enforces a process-count limit and cleanup, not a restricted token or filesystem/network sandbox. The existing Windows ipc-channel v0.23.0 transport opens peer processes with PROCESS_DUP_HANDLE, duplicates handles in both directions, and creates named pipes without an AppContainer-specific ACL. Do not grant renderers PROCESS_DUP_HANDLE access to the privileged broker to make AppContainer work. A broker-mediated handle transport or equivalent audited upstream solution is required before token confinement can be safely enabled. No change to renderer_isolated (false). The job uses the normal user token; inherited environment is retained for runtime DLL loading.

Sources: Servo pinned launcher and process manager, https://github.com/servo/ipc-channel/blob/v0.23.0/src/platform/windows/mod.rs, Chromium's broker/target model https://chromium.googlesource.com/chromium/src/+/main/docs/design/sandbox.md. Job API reused from URN's verified standalone AppContainer probe, not copied Chromium C++.

The multiprocess test now requires a positive host child-launch control and rejection of a descendant launch inside each real renderer before Servo IPC bootstrap, then verifies JS, pixels, child PID and shutdown. Run the guarded cached-crate integration script before this test. The registry archive is verified against the pinned checksum; no dependency version changes are allowed. See upstream/patches/windows-content-job/README.md.

Remaining: token/ACL restrictions, secure handle brokering and IPC authentication, network restriction, actual renderer crash recovery, and kill-on-host-abort verification. No production sandbox claim.


## Abrupt host-death acceptance test and IPC audit

The custom multiprocess harness now runs its existing normal-shutdown fixture and then launches a second copy of itself as an isolated browser host. It waits for a positive JavaScript, pixel and actual child-PID result, terminates that host without graceful shutdown, and checks that all observed Servo content children disappear. A bounded readiness wait and RAII host guard prevent leaving the fixture host running on failure. This tests kill-on-job-close on the actual renderer path; it does not test a compromised child or recovery of a crashed renderer while the host stays alive. The harness prints per-PID working-set and private-memory bytes for the fixture. Shared pages make summed working sets unsuitable as unique RAM consumption.

Pinned ipc-channel v0.23.0 Windows audit: create_duplex uses default named-pipe security attributes; OsIpcSender opens the server process for PROCESS_DUP_HANDLE; OutOfBandMessage::recover_handles opens the process named by its serialized target_process_id and uses DUPLICATE_SAME_ACCESS for channels and shared memory. Endpoint transfer and large-payload mapping need to be accounted for, not just initial bootstrap. Source: https://github.com/servo/ipc-channel/blob/v0.23.0/src/platform/windows/mod.rs .

Before enabling restricted tokens: bind IPC bootstrap to a verified launched process, establish authenticated endpoint ownership, route handle transfers through an audited broker using retained process handles and explicit resource rights, eliminate peer-supplied PID authority and arbitrary handle selection, and test legitimate channel forwarding and shared-memory transfer along with malformed input. Chromium's sandbox uses privileged brokering; copying only its token settings would not address these Servo transport semantics. The existing transport is unchanged in this iteration. No token-confinement or security certification claim.

All seven reported warnings are addressed by removing unused local imports or marking platform/feature-specific code with conditional compilation or narrowly scoped lint allowances. Devtools behavior is retained. Windows compilation and runtime results for this iteration remain pending.
