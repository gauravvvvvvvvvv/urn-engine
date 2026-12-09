# Windows isolation prototype

The standalone test models a trusted launcher and a less-privileged child. The launcher confirms it can read a synthetic file and then requires the child to report an actual Windows access denial.

- The launcher creates a disposable AppContainer profile with zero capabilities. It grants that profile read and execute access to a disposable executable copy and its directory.
- The process starts suspended with an explicit list of two pipe handles. It joins a kill-on-close, one-process Job Object before running. The launcher supplies a minimal environment and waits up to five seconds.
- The child checks its own token for AppContainer membership. Each side validates one eight-byte protocol frame with an explicit version and operation. The channel grants zero host file, shell or browsing operations.
- The test on Windows 11 build 26300 observed `ERROR_ACCESS_DENIED` for the synthetic file, rejected a malformed request in the child and terminated a stalled child. The protocol unit test rejected short, oversized and malformed frames.

Servo v0.8.0 lacks a Windows content-process sandbox profile and its Windows multiprocess path starts unsandboxed children. The prototype has no direct connection to the rendering backend. [Servo process startup](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/constellation/sandboxing.rs)

Renderer isolation requires a launcher integration and resource inventory for Servo IPC, SpiderMonkey, fonts and GPU surfaces. AppContainer or a compatible restricted-token design needs explicit resource grants and testing of file, network, process, handle and named-object access. Job Objects supervise the process. Token and ACL policy control file access. [Microsoft AppContainer guidance](https://learn.microsoft.com/en-us/windows/win32/secauthz/implementing-an-appcontainer)
