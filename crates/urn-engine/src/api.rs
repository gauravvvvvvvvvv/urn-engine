// SPDX-License-Identifier: MPL-2.0

use std::sync::Arc;

pub use keyboard_types::{CompositionEvent, KeyboardEvent};
use url::Host;
pub use url::Url;

use crate::EngineError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ViewId(pub(crate) u64);

impl ViewId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NavigationId(pub(crate) u64);

impl NavigationId {
    pub fn get(self) -> u64 {
        self.0
    }
}

/// Physical surface dimensions and the device-pixel to CSS-pixel scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    width: u32,
    height: u32,
    scale: f32,
}

impl Viewport {
    pub fn new(width: u32, height: u32, scale: f32) -> Result<Self, EngineError> {
        if !(1..=16_384).contains(&width)
            || !(1..=16_384).contains(&height)
            || !(0.1..=16.0).contains(&scale)
        {
            return Err(EngineError::InvalidViewport);
        }
        Ok(Self {
            width,
            height,
            scale,
        })
    }

    pub fn width(self) -> u32 {
        self.width
    }

    pub fn height(self) -> u32 {
        self.height
    }

    pub fn scale(self) -> f32 {
        self.scale
    }
}

/// A host allow/deny policy for navigation and HTTP requests observed by the
/// backend. Host rules match canonical hostnames or IP literals exactly.
#[derive(Debug, Clone, Default)]
pub struct RequestPolicy {
    denied_hosts: Vec<Host<String>>,
    literal_loopback_only: bool,
}

impl RequestPolicy {
    /// Additional navigation and HTTP interception restriction for local UI fixtures.
    /// Not a substitute for an OS-enforced network sandbox.
    pub fn controlled_loopback() -> Self {
        Self { literal_loopback_only: true, ..Self::default() }
    }
    pub fn is_controlled_loopback(&self) -> bool { self.literal_loopback_only }
    pub fn deny_host(&mut self, host: &str) -> Result<(), EngineError> {
        let host = Host::parse(host.trim_end_matches('.')).map_err(|_| EngineError::InvalidUrl)?;
        self.denied_hosts.push(host);
        Ok(())
    }

    pub fn allows_url(&self, url: &Url) -> bool {
        match url.scheme() {
            "https" | "http" => {
                url.username().is_empty()
                    && url.password().is_none()
                    && url.host().is_some_and(|host| {
                        if self.literal_loopback_only && !matches!(&host,
                            Host::Ipv4(ip) if ip.is_loopback()) && !matches!(&host,
                            Host::Ipv6(ip) if ip.is_loopback()) {
                            return false;
                        }
                        !self
                            .denied_hosts
                            .iter()
                            .any(|denied| match (denied, &host) {
                                (Host::Domain(denied), Host::Domain(actual)) => {
                                    denied == actual.trim_end_matches('.')
                                }
                                (Host::Ipv4(denied), Host::Ipv4(actual)) => denied == actual,
                                (Host::Ipv6(denied), Host::Ipv6(actual)) => denied == actual,
                                _ => false,
                            })
                    })
            }
            "about" => url.as_str() == "about:blank",
            _ => false,
        }
    }

    /// Use only with the pinned Servo current-URL interception patch.
    /// Unlike the legacy API, this receives the actual URL of every redirect hop.
    pub fn allows_fetch_current(&self, current_url: &Url, is_redirect: bool) -> bool {
        if is_redirect {
            matches!(current_url.scheme(), "http" | "https") && self.allows_url(current_url)
        } else {
            self.allows_fetch(current_url, false)
        }
    }

    /// Servo v0.8.0 reports the original URL again for redirect hops. With
    /// host rules configured, deny those hops because their target is unknown.
    pub fn allows_fetch(&self, original_url: &Url, is_redirect: bool) -> bool {
        (!is_redirect || (!self.literal_loopback_only && self.denied_hosts.is_empty()))
            && (matches!(original_url.scheme(), "data" | "blob") || self.allows_url(original_url))
    }
}

#[derive(Default)]
pub struct EngineConfig {
    pub policy: RequestPolicy,
    /// Enable the host-owned native context menu responder.
    pub native_context_menus: bool,
    /// Experimental independent surface budget. None keeps the existing one-auxiliary limit.
    /// Each auxiliary is a distinct painter, not a security isolation boundary.
    pub independent_surface_limit: Option<usize>,
    /// Trusted embedder consent, isolated synthetic debugging only; never enable for a persistent profile.
    #[cfg(feature = "local-debugger")]
    pub local_debugger_confirmed: bool,
    /// Explicit native consent for read-only document source enumeration, nonpersistent only.
    #[cfg(feature = "local-debugger")]
    pub document_inspector_confirmed: bool,
    /// Dedicated existing normal-profile directory, never passed by a temporary host.
    pub persistent_profile: Option<std::path::PathBuf>,
    /// Experimental content subprocesses; not a Windows security sandbox.
    /// The executable must dispatch Servo's --content-process entry point.
    pub experimental_multiprocess: bool,
    /// Trusted local ABP-format filter text, compiled once before Servo starts.
    /// No list is loaded and no matching engine is allocated when absent.
    #[cfg(all(windows, feature = "brave-content-blocking"))]
    pub content_filter_list: Option<String>,
    /// May be called from any thread. It should post a host event and return.
    pub wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Capabilities {
    pub native_gpu: bool,
    pub screenshots: bool,
    pub stop: bool,
    /// Subprocess mode selected; not an OS sandbox guarantee.
    pub renderer_out_of_process: bool,
    /// True only for a verified OS-enforced renderer security boundary.
    pub renderer_isolated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationState {
    Started,
    HeadParsed,
    Complete,
    Stopped,
}

/// Page-requested cursor independent of any rendering or windowing library.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Cursor {
    #[default]
    Default,
    Pointer,
    ContextMenu,
    Help,
    Progress,
    Wait,
    Cell,
    Crosshair,
    Text,
    VerticalText,
    Alias,
    Copy,
    Move,
    NoDrop,
    NotAllowed,
    Grab,
    Grabbing,
    EResize,
    NResize,
    NeResize,
    NwResize,
    SResize,
    SeResize,
    SwResize,
    WResize,
    EwResize,
    NsResize,
    NeswResize,
    NwseResize,
    ColResize,
    RowResize,
    AllScroll,
    ZoomIn,
    ZoomOut,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// Pointer coordinates are in physical pixels relative to the WebView.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Input {
    Keyboard(KeyboardEvent),
    PointerMoved(Point),
    PointerButton {
        point: Point,
        button: MouseButton,
        pressed: bool,
    },
    Wheel {
        point: Point,
        dx: f64,
        dy: f64,
        lines: bool,
    },
    Composition(CompositionEvent),
}

#[derive(Debug)]
pub struct Screenshot {
    pub width: u32,
    pub height: u32,
    /// Top-down rows of RGBA8 pixels.
    pub rgba: Vec<u8>,
}

/// Request observation at the host interception boundary. No response
/// status, timing, request body, cookies, path, query or fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestObservation {
    pub origin: String,
    pub method: String,
    pub redirect: bool,
    pub main_frame: bool,
    pub host_policy_allowed: bool,
}

impl RequestObservation {
    pub fn new(
        url: &Url,
        method: &str,
        redirect: bool,
        main_frame: bool,
        host_policy_allowed: bool,
    ) -> Option<Self> {
        if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
            return None;
        }
        let origin = url.origin().ascii_serialization();
        if origin.len() > 512 {
            return None;
        }
        let method =
            if method.len() <= 24 && method.bytes().all(|b| b.is_ascii_uppercase() || b == b'-') {
                method.to_owned()
            } else {
                "OTHER".to_owned()
            };
        Some(Self {
            origin,
            method,
            redirect,
            main_frame,
            host_policy_allowed,
        })
    }
}

/// UI-only projection of Servo's actual menu model. Native hosts never
/// manufacture renderer actions from strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Separator,
    Item { label: String, enabled: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenuPrompt {
    pub token: u64,
    pub x: i32,
    pub y: i32,
    pub entries: Vec<MenuEntry>,
}

#[derive(Debug)]
pub enum ViewEvent {
    NavigationRequested(NavigationId),
    NavigationBlocked,
    /// Observed view state. Upstream notifications can also refer to page-initiated
    /// loads and do not carry a host navigation identifier.
    LoadState(NavigationState),
    UrlChanged(Url),
    TitleChanged(Option<String>),
    FaviconChanged,
    CursorChanged(Cursor),
    HistoryChanged {
        back: bool,
        forward: bool,
    },
    Console(String),
    ResourceRequested(RequestObservation),
    /// Untrusted page-derived developer diagnostic, correlated by host request ID.
    DomOutline {
        request: u64,
        result: Result<String, EngineError>,
    },
    PermissionDenied(String),
    NewWindowDenied,
    CloseRequested,
    FrameReady,
    Screenshot(Result<Screenshot, EngineError>),
    Crashed,
}

#[derive(Debug)]
pub enum Event {
    View { id: ViewId, event: ViewEvent },
    BackendError(EngineError),
}

/// A host-owned window provider. The engine retains it until its auxiliary
/// rendering context and view have been destroyed.
#[cfg(all(windows, feature = "servo-backend"))]
pub trait NativeSurfaceOwner:
    raw_window_handle::HasWindowHandle + raw_window_handle::HasDisplayHandle
{
}
#[cfg(all(windows, feature = "servo-backend"))]
impl<T: raw_window_handle::HasWindowHandle + raw_window_handle::HasDisplayHandle> NativeSurfaceOwner
    for T
{
}

/// A single host-thread session. Command results acknowledge submission.
/// Load, frame and screenshot events arrive after the host calls [Session::poll].
/// The host owns the native window and drives event processing and presentation.
/// Process-wide fetch completion metadata. Not a per-tab network trace,
/// not a download body and not a security authorization signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseMetadata {
    pub origin: String,
    pub status: u16,
    pub decoded_bytes: Option<u64>,
    pub completed: bool,
}

#[cfg(feature = "local-debugger")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSources {
    pub view: ViewId,
    /// Sanitized HTTP(S) source URLs. No credentials, queries, fragments or source text.
    pub sources: Vec<String>,
}

/// Original navigation attachment state. The host must obtain native consent
/// before persisting Ready bytes; no path or filename is accepted from content.
#[cfg(all(windows, feature = "owned-download"))]
pub enum AutoDownloadEvent {
    Idle,
    Receiving { view: Option<ViewId>, source: Url, received: u64 },
    Ready { view: Option<ViewId>, source: Url, bytes: Vec<u8> },
    Failed { view: Option<ViewId>, source: Option<Url> },
}

/// Bounded projection of Servo's actual joint session history. URL-only:
/// no serialized POST bodies, script state or live documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlHistory {
    pub entries: Vec<Url>,
    pub current: usize,
}
impl UrlHistory {
    pub fn valid_for(&self, policy: &RequestPolicy) -> bool {
        !self.entries.is_empty() && self.entries.len() <= 64 && self.current < self.entries.len()
            && self.entries.iter().all(|url| url.as_str().len() <= 16384 && policy.allows_url(url))
    }
    /// Retain at most 64 contiguous entries around the actual selected index.
    pub fn bounded(entries: Vec<Url>, current: usize, policy: &RequestPolicy) -> Option<Self> {
        if current >= entries.len() { return None; }
        let start = current.saturating_sub(32).min(entries.len().saturating_sub(64));
        let result = Self { entries: entries.into_iter().skip(start).take(64).collect(), current: current - start };
        result.valid_for(policy).then_some(result)
    }
}

pub trait Session {
    fn create_view_at(&mut self, _viewport: Viewport, _url: &Url) -> Result<ViewId, EngineError> {
        Err(EngineError::Unsupported)
    }
    fn history_snapshot(&self, _id: ViewId) -> Option<UrlHistory> { None }
    #[cfg(feature = "url-session-restore")]
    fn restore_url_history(&mut self, _id: ViewId, _history: &UrlHistory) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    #[cfg(feature = "url-session-restore")]
    fn history_restore_result(&mut self, _id: ViewId) -> Result<Option<bool>, EngineError> {
        Err(EngineError::Unsupported)
    }

    /// Explicit host opt-in, restricted to the controlled loopback policy.
    /// A visible view is required for admitting new navigation attachments.
    #[cfg(all(windows, feature = "owned-download"))]
    fn set_auto_download_view(&mut self, _view: Option<ViewId>) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    #[cfg(all(windows, feature = "owned-download"))]
    fn poll_auto_download(&mut self) -> Result<AutoDownloadEvent, EngineError> {
        Err(EngineError::Unsupported)
    }
    #[cfg(all(windows, feature = "owned-download"))]
    fn cancel_auto_download(&mut self) {}

    #[cfg(feature = "local-debugger")]
    fn document_sources_request(&mut self, _id: ViewId) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    #[cfg(feature = "local-debugger")]
    fn document_sources_poll(&mut self) -> Result<Option<DocumentSources>, EngineError> {
        Err(EngineError::Unsupported)
    }
    #[cfg(feature = "local-debugger")]
    fn document_sources_pending(&self) -> bool {
        false
    }
    #[cfg(feature = "local-debugger")]
    fn document_sources_cancel(&mut self) {}
    #[cfg(feature = "local-debugger")]
    fn debugger_action(&mut self, _action: crate::DebugAction) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    #[cfg(feature = "local-debugger")]
    fn debugger_breakpoint(
        &mut self,
        _source: &str,
        _line: u32,
        _column: u32,
        _remove: bool,
    ) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    /// Privileged synthetic fixture output; may contain page content. Do not log.
    #[cfg(feature = "local-debugger")]
    fn debugger_poll(&mut self) -> Result<Option<serde_json::Value>, EngineError> {
        Err(EngineError::Unsupported)
    }
    #[cfg(feature = "local-debugger")]
    fn debugger_pending(&self) -> Result<bool, EngineError> {
        Err(EngineError::Unsupported)
    }
    #[cfg(feature = "local-debugger")]
    fn debugger_revoke(&mut self) {}
    /// Read a live menu belonging to a visible view, after polling.
    fn context_menu(&self, _id: ViewId) -> Option<ContextMenuPrompt> { None }
    /// Resolve only the matching one-use menu token; None dismisses.
    fn resolve_context_menu(&mut self, _id: ViewId, _token: u64, _selection: Option<usize>)
        -> Result<(), EngineError> { Err(EngineError::Unsupported) }
    fn capabilities(&self) -> Capabilities;
    fn create_view(&mut self, viewport: Viewport) -> Result<ViewId, EngineError>;
    fn destroy_view(&mut self, id: ViewId) -> Result<(), EngineError>;
    /// Create a hidden auxiliary view with an independent software surface.
    /// Does not change the primary view. Intended for verification.
    fn create_offscreen_auxiliary(&mut self, _viewport: Viewport) -> Result<ViewId, EngineError> {
        Err(EngineError::Unsupported)
    }
    /// Create a hidden auxiliary view on an independently owned native child window.
    #[cfg(all(windows, feature = "servo-backend"))]
    fn create_native_auxiliary(
        &mut self,
        _window: Box<dyn NativeSurfaceOwner>,
        _viewport: Viewport,
    ) -> Result<ViewId, EngineError> {
        Err(EngineError::Unsupported)
    }
    /// Show or hide an auxiliary view without changing the primary view.
    fn show_auxiliary(&mut self, _id: ViewId, _visible: bool) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    fn navigate(&mut self, id: ViewId, url: &Url) -> Result<NavigationId, EngineError>;
    fn reload(&mut self, id: ViewId) -> Result<(), EngineError>;
    fn stop(&mut self, id: ViewId) -> Result<(), EngineError>;
    fn back(&mut self, id: ViewId) -> Result<(), EngineError>;
    fn forward(&mut self, id: ViewId) -> Result<(), EngineError>;
    fn show(&mut self, id: Option<ViewId>) -> Result<(), EngineError>;
    fn focus(&mut self, id: ViewId, focused: bool) -> Result<(), EngineError>;
    fn resize(&mut self, id: ViewId, viewport: Viewport) -> Result<(), EngineError>;
    fn input(&mut self, id: ViewId, input: Input) -> Result<(), EngineError>;
    fn set_page_zoom(&mut self, _id: ViewId, _zoom: f32) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    fn request_screenshot(&mut self, id: ViewId) -> Result<(), EngineError>;
    fn present(&mut self, id: ViewId) -> Result<(), EngineError>;
    fn poll(&mut self) -> Vec<Event>;
    /// Opt-in diagnostics only. A backend may not expose request observations.
    /// Request bounded top-level DOM tag names only; no arbitrary script API.
    fn request_dom_outline(&mut self, _id: ViewId, _request: u64) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    fn observe_responses(&mut self, _enabled: bool) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    fn drain_response_metadata(&mut self) -> Result<(Vec<ResponseMetadata>, u64), EngineError> {
        Err(EngineError::Unsupported)
    }
    fn observe_requests(&mut self, _enabled: bool) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    /// Experimental native chrome-only direct attachment. No renderer-provided
    /// request IDs, cookies or redirect following. Caller must obtain consent
    /// for a literal loopback URL.
    /// A broken body may continue once within the same job and URL, using a
    /// strong ETag and a verified byte range for the remaining representation.
    #[cfg(all(windows, feature = "owned-download"))]
    fn start_direct_attachment(
        &mut self,
        _url: &Url,
        _limit: u64,
        _confirmed: bool,
    ) -> Result<servo_net::urn_original_stream::OwnedDownload, EngineError> {
        Err(EngineError::Unsupported)
    }
    /// Request an HTTP-cache clear. This does not clear all site data.
    fn clear_http_cache(&mut self) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    /// Request clearing cookies and Web Storage (local/session) across known sites.
    /// Does not cover IndexedDB, Cache API, HSTS, history or secure erasure.
    fn clear_cookies_and_web_storage(&mut self) -> Result<(), EngineError> {
        Err(EngineError::Unsupported)
    }
    fn shutdown(self)
    where
        Self: Sized,
    {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observation_never_exposes_path_query_fragment_or_credentials() {
        let url =
            Url::parse("https://user:password@example.com:8443/private?token=secret#fragment")
                .unwrap();
        let observation = RequestObservation::new(&url, "GET", true, false, false).unwrap();
        assert_eq!(observation.origin, "https://example.com:8443");
        assert_eq!(observation.method, "GET");
        assert!(observation.redirect);
        assert!(!observation.host_policy_allowed);
        assert_eq!(
            RequestObservation::new(&url, "secret\nvalue", false, false, true)
                .unwrap()
                .method,
            "OTHER"
        );
        assert!(
            RequestObservation::new(
                &Url::parse("data:text/plain,secret").unwrap(),
                "GET",
                false,
                false,
                true
            )
            .is_none()
        );
    }

    #[test]
    fn validates_viewports() {
        assert!(Viewport::new(900, 600, 1.5).is_ok());
        assert_eq!(
            Viewport::new(0, 600, 1.0),
            Err(EngineError::InvalidViewport)
        );
        assert_eq!(
            Viewport::new(900, 600, f32::NAN),
            Err(EngineError::InvalidViewport)
        );
        assert_eq!(
            Viewport::new(u32::MAX, 1, 1.0),
            Err(EngineError::InvalidViewport)
        );
    }

    #[test]
    fn policy_uses_canonical_hosts_and_rejects_privileged_schemes() {
        let mut policy = RequestPolicy::default();
        policy.deny_host("BLOCKED.example.").unwrap();
        policy.deny_host("[::1]").unwrap();
        for (url, allowed) in [
            ("https://blocked.example./tracker", false),
            ("https://blocked.example.org/", true),
            ("http://[0:0::1]/", false),
            ("https://user:password@example.org/", false),
            ("file:///C:/secret.txt", false),
            ("javascript:alert(1)", false),
            ("about:blank", true),
        ] {
            assert_eq!(
                policy.allows_url(&Url::parse(url).unwrap()),
                allowed,
                "{url}"
            );
        }
        let allowed_url = Url::parse("https://allowed.example/").unwrap();
        assert!(policy.allows_fetch(&allowed_url, false));
        assert!(!policy.allows_fetch(&allowed_url, true));
        assert!(RequestPolicy::default().allows_fetch(&allowed_url, true));
        let data = Url::parse("data:text/plain,fixture").unwrap();
        assert!(policy.allows_fetch(&data, false));
        assert!(!policy.allows_url(&data));
    }
}

#[cfg(test)]
mod controlled_loopback_tests {
    use super::*;
    #[test]
    fn literal_loopback_and_current_redirects_only() {
        let p = RequestPolicy::controlled_loopback();
        for value in ["http://127.0.0.1:8000/", "https://[::1]/", "about:blank"] {
            assert!(p.allows_url(&Url::parse(value).unwrap()), "{value}");
        }
        for value in ["https://example.com/", "http://localhost/", "http://127.0.0.1.example.com/",
            "http://192.168.1.1/", "http://[::ffff:127.0.0.1]/", "http://user@127.0.0.1/"] {
            let url = Url::parse(value).unwrap();
            assert!(!p.allows_url(&url), "{value}");
            assert!(!p.allows_fetch_current(&url, true), "{value}");
        }
        let local = Url::parse("http://127.0.0.1/").unwrap();
        assert!(p.allows_fetch_current(&local, true));
        assert!(!p.allows_fetch(&local, true));
        assert!(RequestPolicy::default().allows_url(&Url::parse("https://example.com/").unwrap()));
    }
}
