// SPDX-License-Identifier: MPL-2.0

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use dpi::PhysicalSize;
use euclid::Scale;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use servo::{EventLoopWaker, RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder};

use crate::{
    Capabilities, ContextMenuPrompt, MenuEntry, Cursor, EngineConfig, EngineError, Event, Input, MouseButton, NativeSurfaceOwner,
    NavigationId, NavigationState, Point, RequestObservation, RequestPolicy, Screenshot, Session,
    Url, ViewEvent, ViewId, Viewport,
};

use crate::profile::ProfileDirectory;

static STARTED: OnceLock<()> = OnceLock::new();

/// Creates a software rendering session for automated testing and screenshots.
/// The pinned backend permits one initialization per process.
pub fn start_offscreen(
    config: EngineConfig,
    viewport: Viewport,
) -> Result<impl Session, EngineError> {
    if STARTED.get().is_some() {
        return Err(EngineError::BackendBusy);
    }
    let surface = servo::SoftwareRenderingContext::new(physical_size(viewport))
        .map_err(|_| EngineError::BackendFailed("software surface creation"))?;
    ServoSession::new(config, Rc::new(surface), None)
}

/// Creates a GPU rendering session on a native host window.
/// Keep the window alive and call session methods on its event-loop thread.
/// Use an owned window handle provider, such as an `Arc<winit::window::Window>`.
pub fn start_windowed(
    config: EngineConfig,
    window: impl HasWindowHandle + HasDisplayHandle + 'static,
    viewport: Viewport,
) -> Result<impl Session, EngineError> {
    if STARTED.get().is_some() {
        return Err(EngineError::BackendBusy);
    }
    let display_handle = window
        .display_handle()
        .map_err(|_| EngineError::BackendFailed("native display handle acquisition"))?;
    let window_handle = window
        .window_handle()
        .map_err(|_| EngineError::BackendFailed("native window handle acquisition"))?;
    let surface =
        servo::WindowRenderingContext::new(display_handle, window_handle, physical_size(viewport))
            .map_err(|_| EngineError::BackendFailed("GPU surface creation"))?;
    ServoSession::new(config, Rc::new(surface), Some(Box::new(window)))
}

fn physical_size(viewport: Viewport) -> PhysicalSize<u32> {
    PhysicalSize::new(viewport.width(), viewport.height())
}

type Events = Rc<RefCell<Vec<Event>>>;

// Servo's own ContextMenu is retained as in servoshell/desktop/dialog.rs.
// Only its bounded presentation model crosses the URN embedding interface.
type Menus = Rc<RefCell<BTreeMap<ViewId, (u64, servo::ContextMenu)>>>;

struct AuxiliarySurface {
    surface: Rc<dyn RenderingContext>,
    // Context must drop before its owning window provider.
    _window: Option<Box<dyn NativeSurfaceOwner>>,
    visible: bool,
}

struct ServoSession {
    // Drop WebViews before Servo, and destroy the surface before its native window.
    // Cancel outstanding menu responders before the views and Servo shut down.
    menus: Menus,
    histories: Rc<RefCell<BTreeMap<ViewId, crate::UrlHistory>>>,
    #[cfg(feature = "url-session-restore")]
    history_restores: BTreeMap<ViewId, std::sync::mpsc::Receiver<bool>>,
    views: BTreeMap<ViewId, (WebView, Viewport)>,
    #[cfg(feature = "local-debugger")]
    debugger: Option<crate::debugger::LocalDebugger>,
    #[cfg(feature = "local-debugger")]
    document_inspector: Option<crate::document_inspector::LocalDocumentInspector>,
    servo: Servo,
    surface: Rc<dyn RenderingContext>,
    _window: Option<Box<dyn Any>>,
    auxiliary: BTreeMap<ViewId, AuxiliarySurface>,
    auxiliary_limit: usize,
    active: Option<ViewId>,
    pending_navigation: BTreeMap<ViewId, Url>,
    next_view: u64,
    next_navigation: u64,
    events: Events,
    next_menu: Rc<Cell<u64>>,
    native_context_menus: bool,
    policy: Rc<RequestPolicy>,
    observe_requests: Rc<Cell<bool>>,
    experimental_multiprocess: bool,
    // Retain the profile writer lock until after view and Servo teardown.
    _profile: Option<ProfileDirectory>,
}

impl Drop for ServoSession {
    fn drop(&mut self) {
        self.menus.borrow_mut().clear();
        #[cfg(feature = "owned-download")]
        if self.policy.is_controlled_loopback() {
            servo_net::urn_original_stream::set_auto_download_view(None);
            servo_net::urn_original_stream::cancel_auto_download();
        }
    }
}

impl ServoSession {
    fn new(
        config: EngineConfig,
        surface: Rc<dyn RenderingContext>,
        window: Option<Box<dyn Any>>,
    ) -> Result<Self, EngineError> {
        if config.experimental_multiprocess && !cfg!(feature = "servo-multiprocess") {
            return Err(EngineError::Unsupported);
        }
        if config.persistent_profile.is_some() && !cfg!(feature = "persistent-profile") {
            return Err(EngineError::Unsupported);
        }
        #[cfg(feature = "local-debugger")]
        if (config.local_debugger_confirmed || config.document_inspector_confirmed)
            && (config.persistent_profile.is_some()
                || config.experimental_multiprocess
                || (config.local_debugger_confirmed && config.document_inspector_confirmed))
        {
            return Err(EngineError::Unsupported);
        }
        let auxiliary_limit = config.independent_surface_limit.unwrap_or(1);
        if !(1..=8).contains(&auxiliary_limit) {
            return Err(EngineError::InvalidInput);
        }
        let profile = config
            .persistent_profile
            .as_deref()
            .map(ProfileDirectory::open)
            .transpose()
            .map_err(|_| EngineError::BackendFailed("opening dedicated profile directory"))?;
        surface
            .make_current()
            .map_err(|_| EngineError::BackendFailed("making the context current"))?;
        STARTED.set(()).map_err(|_| EngineError::BackendBusy)?;
        #[cfg(feature = "brave-content-blocking")]
        if let Some(list) = config.content_filter_list {
            servo_net::urn_content_blocking::install(list).map_err(EngineError::BackendFailed)?;
        }
        let events = Events::default();
        let policy = Rc::new(config.policy);
        let opts = servo::Opts {
            temporary_storage: profile.is_none(),
            config_dir: profile
                .as_ref()
                .map(|directory| directory.path().to_path_buf()),
            multiprocess: config.experimental_multiprocess,
            // Servo's default hard_fail is true for test runners. A multiprocess
            // browser host must use its existing crash-page recovery instead.
            hard_fail: !config.experimental_multiprocess,
            // Upstream Servo does not support its sandbox on Windows.
            sandbox: false,
            ..Default::default()
        };
        let prefs = servo::Preferences {
            network_local_directory_listing_enabled: false,
            // These upstream APIs are disabled by default in Servo 0.8.
            // Expose them only in explicitly feature-enabled development builds.
            dom_indexeddb_enabled: cfg!(feature = "persistent-profile"),
            dom_webgl2_enabled: cfg!(feature = "webgl"),
            dom_webgpu_enabled: cfg!(feature = "webgpu"),
            // Upstream experimental APIs; capture permission remains denied by the host.
            dom_webrtc_enabled: cfg!(feature = "experimental-webrtc"),
            dom_serviceworker_enabled: cfg!(feature = "experimental-service-workers"),
            #[cfg(feature = "local-debugger")]
            devtools_server_enabled: false,
            ..Default::default()
        };
        let builder = ServoBuilder::default()
            .opts(opts)
            .preferences(prefs)
            .event_loop_waker(Box::new(Waker(config.wake)));
        #[cfg(feature = "local-debugger")]
        let (builder, debugger, document_inspector) = if let Some((client, endpoint)) =
            servo::local_document_devtools_pair(config.document_inspector_confirmed)
        {
            (
                builder.local_devtools(endpoint),
                None,
                Some(crate::document_inspector::LocalDocumentInspector::new(
                    client,
                )),
            )
        } else if let Some((client, endpoint)) =
            servo::local_devtools_pair(config.local_debugger_confirmed)
        {
            (
                builder.local_devtools(endpoint),
                Some(crate::debugger::LocalDebugger::new(client)),
                None,
            )
        } else {
            (builder, None, None)
        };
        let servo = builder.build();
        servo.set_delegate(Rc::new(EngineDelegate {
            events: events.clone(),
            policy: policy.clone(),
        }));
        Ok(Self {
            views: BTreeMap::new(),
            histories: Rc::new(RefCell::new(BTreeMap::new())),
            #[cfg(feature = "url-session-restore")]
            history_restores: BTreeMap::new(),
            servo,
            #[cfg(feature = "local-debugger")]
            debugger,
            #[cfg(feature = "local-debugger")]
            document_inspector,
            surface,
            _window: window,
            auxiliary: BTreeMap::new(),
            auxiliary_limit,
            active: None,
            pending_navigation: BTreeMap::new(),
            next_view: 1,
            next_navigation: 1,
            events,
            menus: Rc::new(RefCell::new(BTreeMap::new())),
            next_menu: Rc::new(Cell::new(1)),
            native_context_menus: config.native_context_menus,
            policy,
            observe_requests: Rc::new(Cell::new(false)),
            experimental_multiprocess: config.experimental_multiprocess,
            _profile: profile,
        })
    }

    fn view(&self, id: ViewId) -> Result<&WebView, EngineError> {
        self.views
            .get(&id)
            .map(|(view, _)| view)
            .ok_or(EngineError::InvalidView(id))
    }

    fn visible(&self, id: ViewId) -> Result<&WebView, EngineError> {
        let view = self.view(id)?;
        if !self.is_visible(id) {
            return Err(EngineError::HiddenView);
        }
        Ok(view)
    }

    fn is_visible(&self, id: ViewId) -> bool {
        self.active == Some(id) || self.auxiliary.get(&id).is_some_and(|a| a.visible)
    }

    fn create_on_surface(
        &mut self,
        viewport: Viewport,
        surface: Rc<dyn RenderingContext>,
        initial_url: Option<&Url>,
    ) -> Result<ViewId, EngineError> {
        if initial_url.is_some_and(|url| !self.policy.allows_url(url)) { return Err(EngineError::NavigationDenied); }
        surface
            .make_current()
            .map_err(|_| EngineError::BackendFailed("selecting view surface"))?;
        let id = ViewId(self.next_view);
        self.next_view = self
            .next_view
            .checked_add(1)
            .ok_or(EngineError::BackendFailed("allocating a view ID"))?;
        let builder = WebViewBuilder::new(&self.servo, surface)
            .hidpi_scale_factor(Scale::new(viewport.scale()))
            .delegate(Rc::new(ViewDelegate {
                id,
                events: self.events.clone(),
                menus: self.menus.clone(),
                next_menu: self.next_menu.clone(),
                native_context_menus: self.native_context_menus,
                policy: self.policy.clone(),
                observe_requests: self.observe_requests.clone(),
                histories: self.histories.clone(),
            }));
        let builder = if let Some(url) = initial_url { builder.url(url.clone()) } else { builder };
        let view = builder.build();
        view.hide();
        self.views.insert(id, (view, viewport));
        Ok(id)
    }

    fn check_auxiliary_capacity(&self) -> Result<(), EngineError> {
        // Hidden independent views also own a painter and count against the budget.
        if self.auxiliary.len() >= self.auxiliary_limit {
            return Err(EngineError::BackendFailed(
                "auxiliary surface limit reached",
            ));
        }
        Ok(())
    }

    fn emit(&self, id: ViewId, event: ViewEvent) {
        self.events.borrow_mut().push(Event::View { id, event });
    }
}

impl Session for ServoSession {
    fn context_menu(&self, id: ViewId) -> Option<ContextMenuPrompt> {
        self.visible(id).ok()?;
        if self.pending_navigation.contains_key(&id) { return None; }
        let menus = self.menus.borrow();
        let (token, menu) = menus.get(&id)?;
        let p = menu.position().origin;
        let entries = menu.items().iter().map(|item| match item {
            servo::ContextMenuItem::Separator => MenuEntry::Separator,
            servo::ContextMenuItem::Item { label, enabled, .. } => MenuEntry::Item {
                label: label.chars().filter(|c| !c.is_control() &&
                    !matches!(*c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
                    .take(160).collect(),
                enabled: *enabled,
            },
        }).collect();
        Some(ContextMenuPrompt { token: *token, x: p.x, y: p.y, entries })
    }

    fn resolve_context_menu(&mut self, id: ViewId, token: u64, selection: Option<usize>)
        -> Result<(), EngineError> {
        let menu = {
            let mut menus = self.menus.borrow_mut();
            if !menus.get(&id).is_some_and(|(current, _)| *current == token) {
                return Err(EngineError::InvalidInput);
            }
            menus.remove(&id).expect("checked menu").1
        };
        if selection.is_none() {
            menu.dismiss();
            return Ok(());
        }
        self.visible(id)?;
        if self.pending_navigation.contains_key(&id) {
            return Err(EngineError::InvalidInput);
        }
        let action = match menu.items().get(selection.expect("checked selection")) {
            Some(servo::ContextMenuItem::Item { action, enabled: true, .. }) => *action,
            _ => return Err(EngineError::InvalidInput),
        };
        menu.select(action);
        Ok(())
    }

    #[cfg(feature = "local-debugger")]
    fn document_sources_request(&mut self, id: ViewId) -> Result<(), EngineError> {
        // The trusted host selects the target. Stable tabs are auxiliary
        // painters, so primary-painter identity alone is insufficient.
        self.visible(id)?;
        if self.pending_navigation.contains_key(&id) {
            return Err(EngineError::BackendFailed("navigation pending"));
        }
        let view = self.view(id)?;
        let url = view
            .url()
            .ok_or(EngineError::BackendFailed("document URL unavailable"))?;
        let webview = serde_json::to_value(view.id())
            .map_err(|_| EngineError::BackendFailed("document identity serialization"))?;
        self.document_inspector
            .as_mut()
            .ok_or(EngineError::Unsupported)?
            .begin(id, webview, &url)
            .map_err(EngineError::BackendFailed)
    }
    #[cfg(feature = "local-debugger")]
    fn document_sources_poll(&mut self) -> Result<Option<crate::DocumentSources>, EngineError> {
        let result = self
            .document_inspector
            .as_mut()
            .ok_or(EngineError::Unsupported)?
            .poll()
            .map_err(EngineError::BackendFailed)?;
        Ok(result.filter(|r| self.is_visible(r.view) && self.views.contains_key(&r.view)))
    }
    #[cfg(feature = "local-debugger")]
    fn document_sources_pending(&self) -> bool {
        self.document_inspector
            .as_ref()
            .is_some_and(|i| i.pending())
    }
    #[cfg(feature = "local-debugger")]
    fn document_sources_cancel(&mut self) {
        if let Some(i) = self.document_inspector.as_mut() {
            i.cancel(None);
        }
    }
    #[cfg(feature = "local-debugger")]
    fn debugger_action(&mut self, action: crate::DebugAction) -> Result<(), EngineError> {
        self.debugger
            .as_mut()
            .ok_or(EngineError::Unsupported)?
            .action(action)
            .map_err(EngineError::BackendFailed)
    }
    #[cfg(feature = "local-debugger")]
    fn debugger_breakpoint(
        &mut self,
        source: &str,
        line: u32,
        column: u32,
        remove: bool,
    ) -> Result<(), EngineError> {
        self.debugger
            .as_mut()
            .ok_or(EngineError::Unsupported)?
            .breakpoint(source, line, column, remove)
            .map_err(EngineError::BackendFailed)
    }
    #[cfg(feature = "local-debugger")]
    fn debugger_poll(&mut self) -> Result<Option<serde_json::Value>, EngineError> {
        self.debugger
            .as_mut()
            .ok_or(EngineError::Unsupported)?
            .poll()
            .map_err(EngineError::BackendFailed)
    }
    #[cfg(feature = "local-debugger")]
    fn debugger_pending(&self) -> Result<bool, EngineError> {
        Ok(self
            .debugger
            .as_ref()
            .ok_or(EngineError::Unsupported)?
            .pending())
    }
    #[cfg(feature = "local-debugger")]
    fn debugger_revoke(&mut self) {
        if let Some(debugger) = self.debugger.take() {
            debugger.revoke();
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            native_gpu: self._window.is_some(),
            screenshots: true,
            stop: false,
            renderer_out_of_process: self.experimental_multiprocess,
            renderer_isolated: false,
        }
    }

    fn create_view(&mut self, viewport: Viewport) -> Result<ViewId, EngineError> {
        self.create_on_surface(viewport, self.surface.clone(), None)
    }

    fn create_view_at(&mut self, viewport: Viewport, url: &Url) -> Result<ViewId, EngineError> {
        self.create_on_surface(viewport, self.surface.clone(), Some(url))
    }

    fn history_snapshot(&self, id: ViewId) -> Option<crate::UrlHistory> {
        self.views.get(&id)?;
        self.histories.borrow().get(&id).cloned()
    }

    #[cfg(feature = "url-session-restore")]
    fn restore_url_history(&mut self, id: ViewId, history: &crate::UrlHistory) -> Result<(), EngineError> {
        if !self.policy.is_controlled_loopback() || !history.valid_for(&self.policy)
            || self.pending_navigation.contains_key(&id) || self.history_restores.contains_key(&id) {
            return Err(EngineError::InvalidInput);
        }
        let view = self.view(id)?;
        if view.url().as_ref() != history.entries.get(history.current) {
            return Err(EngineError::NavigationDenied);
        }
        let response = view.urn_restore_url_session_history(history.entries.clone(), history.current);
        self.history_restores.insert(id, response);
        Ok(())
    }

    #[cfg(feature = "url-session-restore")]
    fn history_restore_result(&mut self, id: ViewId) -> Result<Option<bool>, EngineError> {
        self.view(id)?;
        let Some(response) = self.history_restores.get(&id) else { return Err(EngineError::InvalidInput); };
        let result = match response.try_recv() {
            Ok(restored) => restored,
            Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(None),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
        };
        self.history_restores.remove(&id);
        Ok(Some(result))
    }

    fn create_offscreen_auxiliary(&mut self, viewport: Viewport) -> Result<ViewId, EngineError> {
        self.check_auxiliary_capacity()?;
        let surface: Rc<dyn RenderingContext> = Rc::new(
            servo::SoftwareRenderingContext::new(physical_size(viewport))
                .map_err(|_| EngineError::BackendFailed("auxiliary software surface"))?,
        );
        let id = self.create_on_surface(viewport, surface.clone(), None)?;
        self.auxiliary.insert(
            id,
            AuxiliarySurface {
                surface,
                _window: None,
                visible: false,
            },
        );
        Ok(id)
    }

    fn create_native_auxiliary(
        &mut self,
        window: Box<dyn NativeSurfaceOwner>,
        viewport: Viewport,
    ) -> Result<ViewId, EngineError> {
        self.check_auxiliary_capacity()?;
        let surface: Rc<dyn RenderingContext> = Rc::new(
            servo::WindowRenderingContext::new(
                window
                    .display_handle()
                    .map_err(|_| EngineError::BackendFailed("auxiliary display handle"))?,
                window
                    .window_handle()
                    .map_err(|_| EngineError::BackendFailed("auxiliary window handle"))?,
                physical_size(viewport),
            )
            .map_err(|_| EngineError::BackendFailed("auxiliary GPU surface"))?,
        );
        let id = self.create_on_surface(viewport, surface.clone(), None)?;
        self.auxiliary.insert(
            id,
            AuxiliarySurface {
                surface,
                _window: Some(window),
                visible: false,
            },
        );
        Ok(id)
    }

    fn show_auxiliary(&mut self, id: ViewId, visible: bool) -> Result<(), EngineError> {
        if !visible { self.menus.borrow_mut().remove(&id); }
        let auxiliary = self
            .auxiliary
            .get(&id)
            .ok_or(EngineError::InvalidView(id))?;
        if auxiliary.visible == visible {
            return Ok(());
        }
        #[cfg(feature = "local-debugger")]
        if !visible {
            if let Some(inspector) = self.document_inspector.as_mut() {
                inspector.cancel(Some(id));
            }
        }
        let (view, viewport) = self.views.get(&id).ok_or(EngineError::InvalidView(id))?;
        if visible {
            auxiliary
                .surface
                .make_current()
                .map_err(|_| EngineError::BackendFailed("selecting auxiliary surface"))?;
            view.resize(physical_size(*viewport));
            view.show();
        } else {
            view.set_focused(false);
            view.hide();
        }
        self.auxiliary
            .get_mut(&id)
            .expect("validated auxiliary")
            .visible = visible;
        Ok(())
    }

    fn destroy_view(&mut self, id: ViewId) -> Result<(), EngineError> {
        self.menus.borrow_mut().remove(&id);
        #[cfg(feature = "local-debugger")]
        if let Some(i) = self.document_inspector.as_mut() {
            i.cancel(Some(id));
        }
        self.view(id)?;
        if self.active == Some(id) {
            self.show(None)?;
        }
        if self.auxiliary.contains_key(&id) {
            self.show_auxiliary(id, false)?;
        }
        self.pending_navigation.remove(&id);
        self.views.remove(&id);
        self.histories.borrow_mut().remove(&id);
        #[cfg(feature = "url-session-restore")]
        self.history_restores.remove(&id);
        self.auxiliary.remove(&id);
        self.events
            .borrow_mut()
            .retain(|event| !matches!(event, Event::View { id: owner, .. } if *owner == id));
        Ok(())
    }

    fn navigate(&mut self, id: ViewId, url: &Url) -> Result<NavigationId, EngineError> {
        self.menus.borrow_mut().remove(&id);
        #[cfg(feature = "local-debugger")]
        if let Some(i) = self.document_inspector.as_mut() {
            i.cancel(Some(id));
        }
        self.view(id)?;
        if !self.policy.allows_url(url) {
            return Err(EngineError::NavigationDenied);
        }
        let navigation = NavigationId(self.next_navigation);
        self.next_navigation = self
            .next_navigation
            .checked_add(1)
            .ok_or(EngineError::BackendFailed("allocating a navigation ID"))?;
        if self.view(id)?.url().is_some() {
            self.pending_navigation.remove(&id);
            self.view(id)?.load(url.clone());
        } else {
            self.pending_navigation.insert(id, url.clone());
        }
        self.emit(id, ViewEvent::NavigationRequested(navigation));
        Ok(navigation)
    }

    fn reload(&mut self, id: ViewId) -> Result<(), EngineError> {
        self.menus.borrow_mut().remove(&id);
        #[cfg(feature = "local-debugger")]
        if let Some(i) = self.document_inspector.as_mut() {
            i.cancel(Some(id));
        }
        self.view(id)?.reload();
        Ok(())
    }

    fn stop(&mut self, id: ViewId) -> Result<(), EngineError> {
        #[cfg(feature = "local-debugger")]
        if let Some(i) = self.document_inspector.as_mut() {
            i.cancel(Some(id));
        }
        self.view(id)?;
        Err(EngineError::Unsupported)
    }

    fn back(&mut self, id: ViewId) -> Result<(), EngineError> {
        self.menus.borrow_mut().remove(&id);
        #[cfg(feature = "local-debugger")]
        if let Some(i) = self.document_inspector.as_mut() {
            i.cancel(Some(id));
        }
        let view = self.view(id)?;
        if !view.can_go_back() {
            return Err(EngineError::HistoryUnavailable);
        }
        view.go_back(1);
        Ok(())
    }

    fn forward(&mut self, id: ViewId) -> Result<(), EngineError> {
        self.menus.borrow_mut().remove(&id);
        #[cfg(feature = "local-debugger")]
        if let Some(i) = self.document_inspector.as_mut() {
            i.cancel(Some(id));
        }
        let view = self.view(id)?;
        if !view.can_go_forward() {
            return Err(EngineError::HistoryUnavailable);
        }
        view.go_forward(1);
        Ok(())
    }

    fn show(&mut self, id: Option<ViewId>) -> Result<(), EngineError> {
        if let Some(id) = id {
            self.view(id)?;
            if self.auxiliary.contains_key(&id) {
                return Err(EngineError::InvalidView(id));
            }
        }
        if id == self.active {
            return Ok(());
        }
        #[cfg(feature = "local-debugger")]
        self.document_sources_cancel();
        // A context-selection failure must not hide the old primary view.
        if id.is_some() {
            self.surface
                .make_current()
                .map_err(|_| EngineError::BackendFailed("selecting primary surface"))?;
        }
        if let Some(previous) = self.active {
            self.menus.borrow_mut().remove(&previous);
            let view = self.view(previous)?;
            view.set_focused(false);
            view.hide();
        }
        if let Some(id) = id {
            let (view, viewport) = &self.views[&id];
            view.resize(physical_size(*viewport));
            view.show();
        }
        self.active = id;
        Ok(())
    }

    fn focus(&mut self, id: ViewId, focused: bool) -> Result<(), EngineError> {
        self.visible(id)?;
        if focused {
            for (other, (view, _)) in &self.views {
                if *other != id && self.is_visible(*other) {
                    view.set_focused(false);
                }
            }
        }
        self.visible(id)?.set_focused(focused);
        Ok(())
    }

    fn resize(&mut self, id: ViewId, viewport: Viewport) -> Result<(), EngineError> {
        let visible = self.is_visible(id);
        let surface = self
            .auxiliary
            .get(&id)
            .map_or(&self.surface, |a| &a.surface);
        if visible {
            surface
                .make_current()
                .map_err(|_| EngineError::BackendFailed("selecting resize surface"))?;
        }
        let (view, saved) = self
            .views
            .get_mut(&id)
            .ok_or(EngineError::InvalidView(id))?;
        *saved = viewport;
        view.set_hidpi_scale_factor(Scale::new(viewport.scale()));
        if visible {
            view.resize(physical_size(viewport));
        }
        Ok(())
    }

    fn input(&mut self, id: ViewId, input: Input) -> Result<(), EngineError> {
        let view = self.visible(id)?;
        view.notify_input_event(translate_input(input)?);
        Ok(())
    }

    fn set_page_zoom(&mut self, id: ViewId, zoom: f32) -> Result<(), EngineError> {
        let view = self.view(id)?;
        if !(0.25..=5.0).contains(&zoom) {
            return Err(EngineError::InvalidInput);
        }
        view.set_page_zoom(zoom);
        Ok(())
    }

    fn request_screenshot(&mut self, id: ViewId) -> Result<(), EngineError> {
        let view = self.visible(id)?;
        let events = self.events.clone();
        view.take_screenshot(None, move |result| {
            let image = result
                .map(|image| Screenshot {
                    width: image.width(),
                    height: image.height(),
                    rgba: image.into_raw(),
                })
                .map_err(|_| EngineError::BackendFailed("screenshot capture"));
            events.borrow_mut().push(Event::View {
                id,
                event: ViewEvent::Screenshot(image),
            });
        });
        Ok(())
    }

    fn present(&mut self, id: ViewId) -> Result<(), EngineError> {
        let view = self.visible(id)?;
        let surface = self
            .auxiliary
            .get(&id)
            .map_or(&self.surface, |a| &a.surface);
        surface
            .make_current()
            .map_err(|_| EngineError::BackendFailed("frame presentation"))?;
        view.paint();
        surface.present();
        Ok(())
    }

    fn request_dom_outline(&mut self, id: ViewId, request: u64) -> Result<(), EngineError> {
        if request == 0 {
            return Err(EngineError::InvalidInput);
        }
        let view = self.visible(id)?;
        let events = self.events.clone();
        view.evaluate_javascript(crate::dom_outline::OUTLINE_SCRIPT, move |value| {
            let result = match value {
                Ok(servo::JSValue::String(outline)) => {
                    crate::dom_outline::validate_outline(&outline)
                        .ok_or(EngineError::BackendFailed("invalid DOM outline"))
                }
                _ => Err(EngineError::BackendFailed("DOM outline evaluation")),
            };
            events.borrow_mut().push(Event::View {
                id,
                event: ViewEvent::DomOutline { request, result },
            });
        });
        Ok(())
    }

    #[cfg(feature = "response-metadata")]
    fn observe_responses(&mut self, enabled: bool) -> Result<(), EngineError> {
        servo_net::fetch::methods::urn_response_metadata::set_enabled(enabled);
        Ok(())
    }

    #[cfg(feature = "response-metadata")]
    fn drain_response_metadata(
        &mut self,
    ) -> Result<(Vec<crate::ResponseMetadata>, u64), EngineError> {
        let (entries, dropped) = servo_net::fetch::methods::urn_response_metadata::drain();
        Ok((
            entries
                .into_iter()
                .map(|entry| crate::ResponseMetadata {
                    origin: entry.origin,
                    status: entry.status,
                    decoded_bytes: entry.decoded_bytes,
                    completed: entry.completed,
                })
                .collect(),
            dropped,
        ))
    }

    fn observe_requests(&mut self, enabled: bool) -> Result<(), EngineError> {
        self.observe_requests.set(enabled);
        if !enabled {
            self.events.borrow_mut().retain(|event| {
                !matches!(
                    event,
                    Event::View {
                        event: ViewEvent::ResourceRequested(_),
                        ..
                    }
                )
            });
        }
        Ok(())
    }

    #[cfg(feature = "owned-download")]
    fn set_auto_download_view(&mut self, view: Option<ViewId>) -> Result<(), EngineError> {
        if !self.policy.is_controlled_loopback() { return Err(EngineError::NavigationDenied); }
        let view = match view {
            Some(id) => Some(self.visible(id)?.id()),
            None => None,
        };
        servo_net::urn_original_stream::set_auto_download_view(view);
        Ok(())
    }

    #[cfg(feature = "owned-download")]
    fn poll_auto_download(&mut self) -> Result<crate::AutoDownloadEvent, EngineError> {
        if !self.policy.is_controlled_loopback() { return Err(EngineError::NavigationDenied); }
        use servo_net::urn_original_stream::AutoDownloadEvent as E;
        let view_id = |owner| self.views.iter().find_map(|(id, (view, _))| (view.id() == owner).then_some(*id));
        Ok(match servo_net::urn_original_stream::poll_auto_download() {
            E::Idle => crate::AutoDownloadEvent::Idle,
            E::Receiving { view, source, received } => crate::AutoDownloadEvent::Receiving {
                view: view_id(view), source: source.as_url().clone(), received,
            },
            E::Ready { view, source, bytes } if self.policy.allows_url(source.as_url()) =>
                crate::AutoDownloadEvent::Ready { view: view_id(view), source: source.as_url().clone(), bytes },
            E::Ready { view, source, .. } => crate::AutoDownloadEvent::Failed {
                view: view_id(view), source: Some(source.as_url().clone()),
            },
            E::Failed { view, source } => crate::AutoDownloadEvent::Failed {
                view: view.and_then(view_id), source: source.map(|url| url.as_url().clone()),
            },
        })
    }

    #[cfg(feature = "owned-download")]
    fn cancel_auto_download(&mut self) {
        if self.policy.is_controlled_loopback() {
            servo_net::urn_original_stream::cancel_auto_download();
        }
    }

    #[cfg(feature = "owned-download")]
    fn start_direct_attachment(
        &mut self,
        url: &Url,
        limit: u64,
        confirmed: bool,
    ) -> Result<servo_net::urn_original_stream::OwnedDownload, EngineError> {
        if !confirmed
            || !matches!(url.scheme(), "http" | "https")
            || !self.policy.allows_url(url)
            || url.fragment().is_some()
        {
            return Err(EngineError::NavigationDenied);
        }
        self.servo
            .network_manager()
            .urn_start_direct_attachment(url.clone(), limit, confirmed)
            .map_err(EngineError::BackendFailed)
    }

    fn clear_http_cache(&mut self) -> Result<(), EngineError> {
        self.servo.network_manager().clear_cache();
        Ok(())
    }

    fn clear_cookies_and_web_storage(&mut self) -> Result<(), EngineError> {
        use servo::StorageType;
        let manager = self.servo.site_data_manager();
        let types = StorageType::Cookies | StorageType::Local | StorageType::Session;
        let sites: Vec<String> = manager
            .site_data(types)
            .into_iter()
            .map(|site| site.name())
            .collect();
        let names: Vec<&str> = sites.iter().map(String::as_str).collect();
        manager.clear_site_data(&names, types);
        // Cookie enumeration groups by site; also request all-cookie removal.
        manager.clear_cookies(None);
        Ok(())
    }

    fn poll(&mut self) -> Vec<Event> {
        self.servo.spin_event_loop();
        // Hidden views cannot carry a pending prompt into a later tab selection.
        self.menus.borrow_mut().retain(|id, _| self.is_visible(*id));

        let ready: Vec<ViewId> = self
            .pending_navigation
            .keys()
            .copied()
            .filter(|id| {
                self.views
                    .get(id)
                    .is_some_and(|(view, _)| view.url().is_some())
            })
            .collect();

        for id in ready {
            if let Some(url) = self.pending_navigation.remove(&id)
                && let Some((view, _)) = self.views.get(&id)
            {
                view.load(url);
            }
        }
        let mut events = self.events.take();
        #[cfg(feature = "local-debugger")]
        if let Some(inspector) = self.document_inspector.as_mut() {
            for event in &events {
                if let Event::View {
                    id,
                    event:
                        ViewEvent::NavigationRequested(_)
                        | ViewEvent::UrlChanged(_)
                        | ViewEvent::LoadState(NavigationState::Started)
                        | ViewEvent::Crashed
                        | ViewEvent::CloseRequested,
                } = event
                {
                    inspector.cancel(Some(*id));
                }
            }
        }
        events.retain(|event| match event {
            Event::View { id, .. } => self.views.contains_key(id),
            Event::BackendError(_) => true,
        });
        // A software session has no host redraw callback. Servo's screenshot
        // pipeline reads pixels after the frame requested by its readiness
        // reply is painted. Drive that frame here, as in Servo's own tests.
        let software_ready: BTreeSet<ViewId> = events
            .iter()
            .filter_map(|event| {
                let Event::View {
                    id,
                    event: ViewEvent::FrameReady,
                } = event
                else {
                    return None;
                };
                let software = self
                    .auxiliary
                    .get(id)
                    .map_or(self._window.is_none(), |a| a._window.is_none());
                (software && self.is_visible(*id)).then_some(*id)
            })
            .collect();
        for id in software_ready {
            if let Err(error) = self.present(id) {
                events.push(Event::BackendError(error));
            }
        }
        events
    }
}

fn device_point(point: Point) -> Result<servo::WebViewPoint, EngineError> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return Err(EngineError::InvalidInput);
    }
    Ok(servo::DevicePoint::new(point.x, point.y).into())
}

fn translate_input(input: Input) -> Result<servo::InputEvent, EngineError> {
    use servo::{
        ImeEvent, InputEvent, MouseButtonAction, MouseButtonEvent, MouseMoveEvent, WheelDelta,
        WheelEvent, WheelMode,
    };

    Ok(match input {
        Input::Keyboard(key) => InputEvent::Keyboard(servo::KeyboardEvent::new(key)),
        Input::PointerMoved(point) => {
            InputEvent::MouseMove(MouseMoveEvent::new(device_point(point)?))
        }
        Input::PointerButton {
            point,
            button,
            pressed,
        } => {
            let button = match button {
                MouseButton::Left => servo::MouseButton::Primary,
                MouseButton::Middle => servo::MouseButton::Auxiliary,
                MouseButton::Right => servo::MouseButton::Secondary,
            };
            let action = if pressed {
                MouseButtonAction::Down
            } else {
                MouseButtonAction::Up
            };
            InputEvent::MouseButton(MouseButtonEvent::new(action, button, device_point(point)?))
        }
        Input::Wheel {
            point,
            dx,
            dy,
            lines,
        } => {
            if !dx.is_finite() || !dy.is_finite() {
                return Err(EngineError::InvalidInput);
            }
            let mode = if lines {
                WheelMode::DeltaLine
            } else {
                WheelMode::DeltaPixel
            };
            let delta = WheelDelta {
                x: dx,
                y: dy,
                z: 0.0,
                mode,
            };
            InputEvent::Wheel(WheelEvent::new(delta, device_point(point)?))
        }
        Input::Composition(event) => InputEvent::Ime(ImeEvent::Composition(event)),
    })
}

#[derive(Clone)]
struct Waker(Option<Arc<dyn Fn() + Send + Sync>>);

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        if let Some(wake) = &self.0 {
            wake();
        }
    }
}

fn apply_resource_policy(load: servo::WebResourceLoad, policy: &RequestPolicy) {
    let request = load.request();
    let url = request.url.as_url();
    if !policy.allows_fetch_current(url, request.is_redirect) {
        let response = servo::WebResourceResponse::new(url.clone());
        load.intercept(response).cancel();
    }
}

struct EngineDelegate {
    events: Events,
    policy: Rc<RequestPolicy>,
}

impl servo::ServoDelegate for EngineDelegate {
    fn notify_error(&self, _: servo::ServoError) {
        self.events
            .borrow_mut()
            .push(Event::BackendError(EngineError::BackendFailed(
                "event processing",
            )));
    }

    fn load_web_resource(&self, load: servo::WebResourceLoad) {
        apply_resource_policy(load, &self.policy);
    }
}

struct ViewDelegate {
    id: ViewId,
    histories: Rc<RefCell<BTreeMap<ViewId, crate::UrlHistory>>>,
    events: Events,
    menus: Menus,
    next_menu: Rc<Cell<u64>>,
    native_context_menus: bool,
    policy: Rc<RequestPolicy>,
    observe_requests: Rc<Cell<bool>>,
}

impl ViewDelegate {
    fn emit(&self, event: ViewEvent) {
        self.events
            .borrow_mut()
            .push(Event::View { id: self.id, event });
    }
}

impl servo::WebViewDelegate for ViewDelegate {
    fn notify_url_changed(&self, _: WebView, url: Url) {
        self.menus.borrow_mut().remove(&self.id);
        self.emit(ViewEvent::UrlChanged(url));
    }

    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        self.emit(ViewEvent::TitleChanged(title));
    }

    fn notify_cursor_changed(&self, _: WebView, cursor: servo::Cursor) {
        self.emit(ViewEvent::CursorChanged(match cursor {
            servo::Cursor::Default => Cursor::Default,
            servo::Cursor::Pointer => Cursor::Pointer,
            servo::Cursor::ContextMenu => Cursor::ContextMenu,
            servo::Cursor::Help => Cursor::Help,
            servo::Cursor::Progress => Cursor::Progress,
            servo::Cursor::Wait => Cursor::Wait,
            servo::Cursor::Cell => Cursor::Cell,
            servo::Cursor::Crosshair => Cursor::Crosshair,
            servo::Cursor::Text => Cursor::Text,
            servo::Cursor::VerticalText => Cursor::VerticalText,
            servo::Cursor::Alias => Cursor::Alias,
            servo::Cursor::Copy => Cursor::Copy,
            servo::Cursor::Move => Cursor::Move,
            servo::Cursor::NoDrop => Cursor::NoDrop,
            servo::Cursor::NotAllowed => Cursor::NotAllowed,
            servo::Cursor::Grab => Cursor::Grab,
            servo::Cursor::Grabbing => Cursor::Grabbing,
            servo::Cursor::EResize => Cursor::EResize,
            servo::Cursor::NResize => Cursor::NResize,
            servo::Cursor::NeResize => Cursor::NeResize,
            servo::Cursor::NwResize => Cursor::NwResize,
            servo::Cursor::SResize => Cursor::SResize,
            servo::Cursor::SeResize => Cursor::SeResize,
            servo::Cursor::SwResize => Cursor::SwResize,
            servo::Cursor::WResize => Cursor::WResize,
            servo::Cursor::EwResize => Cursor::EwResize,
            servo::Cursor::NsResize => Cursor::NsResize,
            servo::Cursor::NeswResize => Cursor::NeswResize,
            servo::Cursor::NwseResize => Cursor::NwseResize,
            servo::Cursor::ColResize => Cursor::ColResize,
            servo::Cursor::RowResize => Cursor::RowResize,
            servo::Cursor::AllScroll => Cursor::AllScroll,
            servo::Cursor::ZoomIn => Cursor::ZoomIn,
            servo::Cursor::ZoomOut => Cursor::ZoomOut,
            servo::Cursor::None => Cursor::None,
        }));
    }

    fn notify_favicon_changed(&self, _: WebView) {
        self.emit(ViewEvent::FaviconChanged);
    }

    fn notify_history_changed(&self, _: WebView, entries: Vec<Url>, current: usize) {
        let back = current > 0;
        let forward = current.saturating_add(1) < entries.len();
        // Retain history only in the explicitly controlled preview policy.
        if self.policy.is_controlled_loopback() {
            let mut histories = self.histories.borrow_mut();
            match crate::UrlHistory::bounded(entries, current, &self.policy) {
                Some(history) => { histories.insert(self.id, history); },
                None => { histories.remove(&self.id); },
            }
        }
        self.emit(ViewEvent::HistoryChanged { back, forward });
    }

    fn notify_load_status_changed(&self, _: WebView, status: servo::LoadStatus) {
        if matches!(status, servo::LoadStatus::Started) {
            self.menus.borrow_mut().remove(&self.id);
        }
        use servo::LoadStatus;
        let state = match status {
            LoadStatus::Started => NavigationState::Started,
            LoadStatus::HeadParsed => NavigationState::HeadParsed,
            LoadStatus::Complete => NavigationState::Complete,
            LoadStatus::Stopped => NavigationState::Stopped,
        };
        self.emit(ViewEvent::LoadState(state));
    }

    fn notify_new_frame_ready(&self, _: WebView) {
        self.emit(ViewEvent::FrameReady);
    }

    fn show_console_message(&self, _: WebView, _: servo::ConsoleLogLevel, message: String) {
        self.emit(ViewEvent::Console(message));
    }

    fn notify_crashed(&self, _: WebView, _: String, _: Option<String>) {
        self.menus.borrow_mut().remove(&self.id);
        self.emit(ViewEvent::Crashed);
    }

    fn notify_closed(&self, _: WebView) {
        self.menus.borrow_mut().remove(&self.id);
        self.emit(ViewEvent::CloseRequested);
    }

    fn request_navigation(&self, _: WebView, request: servo::NavigationRequest) {
        self.menus.borrow_mut().remove(&self.id);
        if self.policy.allows_url(&request.url) {
            request.allow();
        } else {
            request.deny();
            self.emit(ViewEvent::NavigationBlocked);
        }
    }

    fn load_web_resource(&self, _: WebView, load: servo::WebResourceLoad) {
        if self.observe_requests.get() {
            let request = load.request();
            let url = request.url.as_url();
            if let Some(observation) = RequestObservation::new(
                url,
                request.method.as_str(),
                request.is_redirect,
                request.is_for_main_frame,
                self.policy.allows_fetch_current(url, request.is_redirect),
            ) {
                // Bound pending diagnostics independently of normal engine events.
                let mut events = self.events.borrow_mut();
                if events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event,
                            Event::View {
                                event: ViewEvent::ResourceRequested(_),
                                ..
                            }
                        )
                    })
                    .take(256)
                    .count()
                    < 256
                {
                    events.push(Event::View {
                        id: self.id,
                        event: ViewEvent::ResourceRequested(observation),
                    });
                }
            }
        }
        apply_resource_policy(load, &self.policy);
    }

    // Adapted from Servo's MPL-2.0 reference shell's EmbedderControl and
    // ContextMenu handling. Dropping unhandled requests preserves upstream cancellation.
    fn show_embedder_control(&self, _: WebView, control: servo::EmbedderControl) {
        if let servo::EmbedderControl::ContextMenu(menu) = control {
            if !self.native_context_menus || menu.items().is_empty() || menu.items().len() > 128 {
                menu.dismiss();
                return;
            }
            let token = self.next_menu.get();
            let Some(next) = token.checked_add(1) else { menu.dismiss(); return; };
            self.next_menu.set(next);
            self.menus.borrow_mut().insert(self.id, (token, menu));
        }
    }

    fn hide_embedder_control(&self, _: WebView, control_id: servo::EmbedderControlId) {
        let mut menus = self.menus.borrow_mut();
        if menus.get(&self.id).is_some_and(|(_, menu)| menu.id() == control_id) {
            menus.remove(&self.id);
        }
    }

    fn request_permission(&self, _: WebView, request: servo::PermissionRequest) {
        let feature = format!("{:?}", request.feature());
        request.deny();
        self.emit(ViewEvent::PermissionDenied(feature));
    }

    fn request_create_new(&self, _: WebView, _: servo::CreateNewWebViewRequest) {
        self.emit(ViewEvent::NewWindowDenied);
    }
}
