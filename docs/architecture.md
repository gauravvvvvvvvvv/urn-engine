# Embedding architecture

Urn Engine owns the public embedding contract, event delivery and host policies. The optional `servo-backend` feature creates Servo sessions. Servo supplies document, JavaScript, layout, networking, storage and compositing. Applications can compile against the public API without enabling Servo. The reference host runs independently of the Urn browser.

## Runtime and rendering

- The host event-loop thread owns the session, WebViews and rendering context. Servo wakeups post a host event. `Session::poll` pumps Servo and collects events on that thread.
- Commands acknowledge submission or return typed errors. Frame, screenshot and load observations arrive later. Navigation IDs identify accepted host commands. Servo's load observations describe view state and can also come from page-initiated loads.
- The GPU path uses Servo's `WindowRenderingContext` on a native child window. The native host owns toolbar geometry and gives Servo physical coordinates relative to the page window.
- Offscreen fixtures use Servo's software rendering context. Embedder shutdown drops views and the session before destroying the host window.
- Servo v0.8.0 initializes process-global options once. Urn reports a typed error on subsequent initialization attempts.

## Current scope

The engine enables bundled resources, clipboard, JavaScript JIT, SubtleCrypto and the Windows ANGLE path. The native host uses winit 0.30.13 and Win32 controls. The current Servo API lacks a host stop command, so the capability is unavailable and the demo disables that control. New windows and permission grants are denied by default. The initial storage profile is temporary.

Download controls, durable profiles, correlated terminal navigation IDs and renderer isolation need further implementation. See [network policy](security/network-policy.md) and [Windows isolation](security/windows-isolation.md).

## Upstream maintenance

Track the immutable [Servo revision](../upstream/servo.lock) and compare against unmodified servoshell. Keep Servo's upstream dependency versions during integration. Use differential fixtures, relevant WPT coverage and a review of compatibility, trust boundaries and licensing when replacing any subsystem.
