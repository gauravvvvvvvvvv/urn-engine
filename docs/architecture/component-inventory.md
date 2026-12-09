# Component inventory

The source links identify ownership and feature boundaries. “Implemented” means the current tree has a code path. “Inherited” identifies upstream implementation with Urn-specific conformance still open. “Verified” records evidence linked from [Phase 1 progress](../phase-1/progress.md).

## Public contract

| # | Capability | Evidence status | Source |
| --- | --- | --- | --- |
| 1 | Session ownership | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 2 | Typed configuration | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 3 | View IDs | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 4 | Navigation IDs | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 5 | Capability reporting | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 6 | Input validation | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 7 | Viewport validation | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 8 | Frame events | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 9 | Load state events | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 10 | History notifications | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 11 | Console events | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 12 | Permission-denial events | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 13 | Close requests | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 14 | Screenshot response | Verified offscreen | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 15 | Backend error events | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |
| 16 | Cursor changes | Implemented | [Public contract source](../../crates/urn-engine/src/api.rs) |

## Servo lifecycle

| # | Capability | Evidence status | Source |
| --- | --- | --- | --- |
| 17 | Single initialization | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 18 | Host wake callback | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 19 | Event-loop pump | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 20 | View creation | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 21 | View destruction | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 22 | View switching | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 23 | View focus | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 24 | View visibility | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 25 | WebView navigation | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 26 | Back traversal | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 27 | Forward traversal | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 28 | Reload | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 29 | Shutdown | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 30 | Page title | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 31 | Favicon notification | Implemented | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 32 | Host stop | Unavailable | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |
| 33 | Terminal navigation correlation | Partial | [Servo lifecycle source](../../crates/urn-engine/src/servo_backend.rs) |

## Web platform

| # | Capability | Evidence status | Source |
| --- | --- | --- | --- |
| 34 | HTML tokenization | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 35 | HTML tree construction | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 36 | Encoding detection | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 37 | XML parsing | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 38 | DOM mutation | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 39 | Custom elements | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 40 | Shadow DOM | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 41 | DOM bindings | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 42 | JS microtasks | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 43 | Promises | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 44 | Workers | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 45 | Service workers | Unverified | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 46 | WebAssembly | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 47 | Streams | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 48 | IndexedDB | Unverified | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 49 | Local storage | Cross-origin fixture verified | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 50 | Session storage | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 51 | Web Crypto | Inherited | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 52 | Notifications | Partial | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |
| 53 | Accessibility tree | Unverified | [Web platform source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components) |

## Style and layout

| # | Capability | Evidence status | Source |
| --- | --- | --- | --- |
| 54 | CSS parsing | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 55 | Selector matching | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 56 | Cascade | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 57 | CSSOM | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 58 | Custom properties | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 59 | Media queries | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 60 | Container queries | Unverified | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 61 | Logical properties | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 62 | Transitions | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 63 | Animations | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 64 | CSS masks | Unverified | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 65 | CSS clipping | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 66 | CSS filters | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 67 | Transforms | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 68 | Gradients | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 69 | Block layout | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 70 | Inline layout | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 71 | Flexbox | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 72 | Grid | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 73 | Table layout | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 74 | Writing modes | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 75 | Intrinsic sizing | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 76 | Fragmentation | Unverified | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 77 | Sticky positioning | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |
| 78 | Incremental layout | Inherited | [Style and layout source](https://github.com/servo/servo/tree/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout) |

## Graphics and input

| # | Capability | Evidence status | Source |
| --- | --- | --- | --- |
| 79 | Native child HWND | Verified | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 80 | Parent clipping | Style and bounds verified | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 81 | DPI conversion | Native geometry verified at 125% | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 82 | GPU context | Implemented | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 83 | Software render context | Implemented | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 84 | Pointer buttons | Implemented | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 85 | Wheel translation | Implemented | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 86 | Keyboard translation | Implemented | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 87 | IME composition | Implemented | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 88 | Window minimization | Verified | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 89 | Window occlusion | Implemented | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 90 | Presentation callbacks | Implemented | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 91 | ANGLE runtime libraries | Verified staged and used | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 92 | SVG image decode | Inherited | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 93 | Font discovery | Inherited | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 94 | Font shaping | Inherited | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 95 | Canvas 2D | Inherited | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 96 | WebGL | Feature disabled | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 97 | WebGPU | Feature disabled | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |
| 98 | Media backend | Dummy | [Graphics and input source](../../apps/urn-engine-demo/src/windows.rs) |

## Networking

| # | Capability | Evidence status | Source |
| --- | --- | --- | --- |
| 99 | HTTP scheme policy | Implemented | [Networking source](../security/network-policy.md) |
| 100 | Embedded-credential rejection | Implemented | [Networking source](../security/network-policy.md) |
| 101 | Exact host rules | Implemented | [Networking source](../security/network-policy.md) |
| 102 | Redirect fail-closed behavior | Implemented | [Networking source](../security/network-policy.md) |
| 103 | Fetch interception | Implemented | [Networking source](../security/network-policy.md) |
| 104 | Engine delegate routing | Implemented | [Networking source](../security/network-policy.md) |
| 105 | Per-view delegate routing | Implemented | [Networking source](../security/network-policy.md) |
| 106 | HTTP/1.1 | Inherited | [Networking source](../security/network-policy.md) |
| 107 | HTTP/2 | Inherited | [Networking source](../security/network-policy.md) |
| 108 | HTTP/3 | Unverified | [Networking source](../security/network-policy.md) |
| 109 | DNS | Inherited | [Networking source](../security/network-policy.md) |
| 110 | Proxy | Inherited | [Networking source](../security/network-policy.md) |
| 111 | TLS certificate verification | Inherited | [Networking source](../security/network-policy.md) |
| 112 | HTTP cache | Inherited | [Networking source](../security/network-policy.md) |
| 113 | Cookie handling | Inherited | [Networking source](../security/network-policy.md) |
| 114 | WebSockets | Unverified | [Networking source](../security/network-policy.md) |
| 115 | WebTransport | Unverified | [Networking source](../security/network-policy.md) |

## Security

| # | Capability | Evidence status | Source |
| --- | --- | --- | --- |
| 116 | AppContainer launch | Verified prototype | [Security source](../security/windows-isolation.md) |
| 117 | Synthetic file access denial | Verified prototype | [Security source](../security/windows-isolation.md) |
| 118 | Malformed IPC rejection | Verified prototype | [Security source](../security/windows-isolation.md) |
| 119 | Stalled worker termination | Verified prototype | [Security source](../security/windows-isolation.md) |
| 120 | Restricted handle inheritance | Prototype | [Security source](../security/windows-isolation.md) |
| 121 | Job Object lifetime | Prototype | [Security source](../security/windows-isolation.md) |
| 122 | Renderer sandbox | Missing | [Security source](../security/windows-isolation.md) |
| 123 | Site isolation | Missing | [Security source](../security/windows-isolation.md) |
| 124 | Download broker | Missing | [Security source](../security/windows-isolation.md) |
| 125 | Fingerprinting defense | Missing | [Security source](../security/windows-isolation.md) |
| 126 | Filter-list engine | Missing | [Security source](../security/windows-isolation.md) |

## Developer workflow

| # | Capability | Evidence status | Source |
| --- | --- | --- | --- |
| 127 | Pinned Rust toolchain | Verified | [Developer workflow source](../../xtask/src/main.rs) |
| 128 | Servo source revision | Verified | [Developer workflow source](../../xtask/src/main.rs) |
| 129 | SpiderMonkey archive digest | Verified | [Developer workflow source](../../xtask/src/main.rs) |
| 130 | ANGLE DLL staging | Verified in both dev profiles | [Developer workflow source](../../xtask/src/main.rs) |
| 131 | Local audit | Three open findings | [Developer workflow source](../../xtask/src/main.rs) |
| 132 | Native artifact staging | Implemented | [Developer workflow source](../../xtask/src/main.rs) |
| 133 | Local verification runner | Implemented | [Developer workflow source](../../xtask/src/main.rs) |
| 134 | Comparison WPT | Pending | [Developer workflow source](../../xtask/src/main.rs) |
| 135 | Optimized baseline | Verified local workload | [Performance baseline](../performance/baseline.md) |
| 136 | Endurance benchmarks | Pending | [Developer workflow source](../../xtask/src/main.rs) |

## Upstream subsystem details

| # | Capability | Evidence status | Source |
| --- | --- | --- | --- |
| 137 | HTML tokenization | Inherited via html5ever | [html.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/script/dom/servoparser/html.rs) |
| 138 | XML parsing | Inherited via xml5ever | [xml.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/script/dom/servoparser/xml.rs) |
| 139 | Document load lifecycle | Inherited | [document_loader.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/script/event_loop/document_loader.rs) |
| 140 | Encoding detection | Inherited | [encoding.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/script/dom/servoparser/encoding.rs) |
| 141 | MIME sniffing | Inherited | [mime_classifier.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/shared/net/mime_classifier.rs) |
| 142 | Container queries | Upstream query path, Urn unverified | [query.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/query.rs) |
| 143 | CSS containment | Partial upstream integration, Urn unverified | [style_ext.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/style_ext.rs) |
| 144 | Multicolumn layout | Upstream style participation, layout coverage unverified | [style_ext.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/style_ext.rs) |
| 145 | Gradient drawing | Inherited | [gradient.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/display_list/gradient.rs) |
| 146 | Background drawing | Inherited | [background.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/display_list/background.rs) |
| 147 | Clipping display lists | Verified fixture | [clip.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/display_list/clip.rs) |
| 148 | Positioned layout | Inherited | [positioned.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/positioned.rs) |
| 149 | Float layout | Inherited | [float.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/flow/float.rs) |
| 150 | Layout invalidation scheduling | Inherited | [layout_impl.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/layout_impl.rs) |
| 151 | Layout to display-list traversal | Inherited | [paint_traversal.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/display_list/paint_traversal.rs) |
| 152 | Painted-region tracking | Inherited, damage behavior unmeasured | [painted_region.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/display_list/painted_region.rs) |
| 153 | Rasterization and presentation | Inherited | [painter.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/paint/painter.rs) |
| 154 | Image loading and cache | Inherited, SVG fixture verified | [image_cache.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/image_cache.rs) |
| 155 | Platform text shaping | Inherited | [shaping_queue.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/layout/flow/inline/shaping_queue.rs) |
| 156 | Surface and software fallback contract | Inherited, software readback verified | [rendering_context.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/shared/paint/rendering_context.rs) |
| 157 | HTTP connection management | Inherited, reuse unmeasured | [connector.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/connector.rs) |
| 158 | Response decompression | Inherited | [decoder.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/decoder.rs) |
| 159 | Header negotiation and scheduling | Upstream Fetch and HTTP loader, Urn coverage unverified | [http_loader.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/http_loader.rs) |
| 160 | Speculative HTML resource loading | Inherited, integration coverage unverified | [prefetch.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/script/dom/servoparser/prefetch.rs) |
| 161 | Content Security Policy | Inherited, Urn-specific conformance unverified | [csp.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/script/dom/security/csp.rs) |
| 162 | Cross-origin resource policy | Inherited Fetch boundary, header matrix unverified | [methods.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/net/fetch/methods.rs) |
| 163 | Audio decoding | Optional upstream GStreamer backend | [audio_decoder.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/media/backends/gstreamer/audio_decoder.rs) |
| 164 | Video playback and synchronization | Optional upstream GStreamer backend | [player.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/media/backends/gstreamer/player.rs) |
| 165 | Real-time media | Optional upstream GStreamer backend | [webrtc.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/media/backends/gstreamer/webrtc.rs) |
| 166 | Media controls | Upstream controls source, Urn runtime disabled | [media-controls.js](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/script/resources/media-controls.js) |
| 167 | Captions and track lifecycle | Upstream DOM source, Urn runtime disabled | [texttrack.rs](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/script/dom/webvtt/texttrack.rs) |
