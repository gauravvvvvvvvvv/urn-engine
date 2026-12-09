# Threading model

The native UI thread owns the event loop, session, windows and rendering context. Servo's `Rc` WebViews and delegates remain on that thread. The only public cross-thread callback posts a wake event. The GUI polls the engine and schedules the active view for redraw. Software sessions drive frame events while polling on their owner thread. [Adapter](../../crates/urn-engine/src/servo_backend.rs) · [Winit host](../../apps/urn-engine-demo/src/windows.rs)

Servo independently owns script event loops, networking, compositor communication and layout workers. DOM roots and SpiderMonkey GC edges remain upstream-managed. Reuse Servo's channels and ownership rules at these boundaries. [Servo architecture](https://book.servo.org/design-documentation/architecture.html) · [Pinned constellation](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/constellation)

Wake coalescing and frame cadence require traces showing the volume of submitted wakes, drain latency and requested versus presented frames. That measurement precedes changes to scheduling.
