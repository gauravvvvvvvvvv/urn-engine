# Process model

The Urn reference browser and the current Servo embedder share one Windows process. Renderer isolation, site isolation and crash containment are open requirements. Web content must stay within controlled local verification and trusted fixtures.

The standalone prototype has a trusted launcher and a child running with an AppContainer token. It validates fixed-length IPC, limits inherited handles and supervises one restricted process. Its IPC has no browser commands or arbitrary filesystem operations. [Probe](../../crates/urn-engine-sandbox/src/app_container.rs) · [Protocol](../../crates/urn-engine-sandbox/src/protocol.rs)

A renderer boundary needs a versioned handshake, process identities and bounded message queues. The privileged process must own permissions, file handles and profile state. Each renderer grant must describe the operation, resource and owner. Test cleanup on crashes and disconnects. Retain upstream same-origin checks across the boundary. [Windows isolation assessment](../security/windows-isolation.md)
