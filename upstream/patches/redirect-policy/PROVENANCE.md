# Servo current-URL interception adaptation

Original project: Servo, MPL-2.0. Revision 4e136d8ef31b7c4748fbfac606ca463f3efd7537, v0.8.0. The published servo-net 0.8.0 crate is pinned by SHA-256 e274e25650db0dacd2a290d13f51effd12735c17d5448403c2c77fea530e034d.

Source:
- https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/request_interceptor.rs
- https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/shared/net/request.rs
- https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/fetch/methods.rs

Servo's Request::url() returns the first URL in its URL list; Request::current_url() returns the last. The interception callback currently reports the first. The adaptation uses the existing current_url accessor for every intercepted hop and retains URN's existing exact-host policy. The conservative legacy allows_fetch method remains unchanged. No parallel networking stack or third-party dependency is introduced.

The source override is created from the verified original published crate, not by changing the Cargo registry. Retain source headers, license files, and applicable notices when distributing the modified package. Review MPL-2.0 obligations. The patch does not supply authoritative top-level origin, frame/initiator identity or full redirect chains. Non-Fetch paths, including WebSocket, require separate review. Do not claim comprehensive filtering or sandboxing. The regression fixture uses explicit IPv4/IPv6 loopback addresses and requires both; actual Windows execution is pending. No CSS masking implementation is included.

Prefer Brave's open-source adblock-rust once authoritative metadata is available; never infer a trusted top-level origin from Referer. For masking, reuse Gecko/Stylo and WebRender primitives with a coherent Servo display-list integration. Use established upstream sandbox mechanisms for actual renderer isolation. Proprietary browser code is not a reuse source.
