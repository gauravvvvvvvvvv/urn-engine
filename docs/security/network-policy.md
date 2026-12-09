# Network policy

The host API accepts HTTP, HTTPS and `about:blank` for navigation. It rejects credentials embedded in navigation URLs. The delegate explicitly declines unsupported navigation requests because Servo allows a dropped request by default. [Navigation delegate](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/servo/webview_delegate.rs)

Urn cancels requests covered by the pinned Fetch interception hook through `WebResourceLoad::intercept(...).cancel()`. Both the engine and view delegates apply the policy. Servo still supplies TLS validation and same-origin enforcement. No request headers, credentials or URLs are emitted by policy diagnostics. [Fetch implementation](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/fetch/methods.rs)

Servo v0.8.0 exposes the original URL and an `is_redirect` flag. A policy with host rules denies intercepted redirect hops because their target is unavailable. The default empty host policy permits intercepted redirects under Servo's regular checks. Per-target redirect policies need a callback with the current URL. [Request interceptor](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/request_interceptor.rs) · [Request URL accessors](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/shared/net/request.rs)

Worker, WebSocket, cache, TLS failure and custom-scheme coverage still requires independent fixtures. An adblock-rust adapter can consume request metadata after these coverage gaps are resolved.
