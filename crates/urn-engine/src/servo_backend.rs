// SPDX-License-Identifier: MPL-2.0

use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use dpi::PhysicalSize;
use euclid::Scale;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use servo::{EventLoopWaker, RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder};

use crate::{
    Capabilities, Cursor, EngineConfig, EngineError, Event, Input, MouseButton, NavigationId,
    NavigationState, Point, RequestPolicy, Screenshot, Session, Url, ViewEvent, ViewId, Viewport,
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

struct ServoSession {
    // Drop WebViews before Servo, and destroy the surface before its native window.
    views: BTreeMap<ViewId, (WebView, Viewport)>,
    servo: Servo,
    surface: Rc<dyn RenderingContext>,
    _window: Option<Box<dyn Any>>,
    active: Option<ViewId>,
    pending_navigation: BTreeMap<ViewId, Url>,
    next_view: u64,
    next_navigation: u64,
    events: Events,
    policy: Rc<RequestPolicy>,
    experimental_multiprocess: bool,
    // Retain the writer lock until after Servo and the rendering surface drop.
    _profile: Option<ProfileDirectory>,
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
        let profile = config.persistent_profile.as_deref()
            .map(ProfileDirectory::open).transpose()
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
            config_dir: profile.as_ref().map(|directory| directory.path().to_path_buf()),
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
            ..Default::default()
        };
        let servo = ServoBuilder::default()
            .opts(opts)
            .preferences(prefs)
            .event_loop_waker(Box::new(Waker(config.wake)))
            .build();
        servo.set_delegate(Rc::new(EngineDelegate {
            events: events.clone(),
            policy: policy.clone(),
        }));
        Ok(Self {
            views: BTreeMap::new(),
            servo,
            surface,
            _window: window,
            active: None,
            pending_navigation: BTreeMap::new(),
            next_view: 1,
            next_navigation: 1,
            events,
            policy,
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
        if self.active != Some(id) {
            return Err(EngineError::HiddenView);
        }
        Ok(view)
    }

    fn emit(&self, id: ViewId, event: ViewEvent) {
        self.events.borrow_mut().push(Event::View { id, event });
    }
}

impl Session for ServoSession {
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
        let id = ViewId(self.next_view);
        self.next_view = self
            .next_view
            .checked_add(1)
            .ok_or(EngineError::BackendFailed("allocating a view ID"))?;
        let view = WebViewBuilder::new(&self.servo, self.surface.clone())
            .hidpi_scale_factor(Scale::new(viewport.scale()))
            .delegate(Rc::new(ViewDelegate {
                id,
                events: self.events.clone(),
                policy: self.policy.clone(),
            }))
            .build();
        view.hide();
        self.views.insert(id, (view, viewport));
        Ok(id)
    }

    fn destroy_view(&mut self, id: ViewId) -> Result<(), EngineError> {
        self.view(id)?;
        if self.active == Some(id) {
            self.show(None)?;
        }
        self.pending_navigation.remove(&id);
        self.views.remove(&id);
        self.events
            .borrow_mut()
            .retain(|event| !matches!(event, Event::View { id: owner, .. } if *owner == id));
        Ok(())
    }

    fn navigate(&mut self, id: ViewId, url: &Url) -> Result<NavigationId, EngineError> {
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
        self.view(id)?.reload();
        Ok(())
    }

    fn stop(&mut self, id: ViewId) -> Result<(), EngineError> {
        self.view(id)?;
        Err(EngineError::Unsupported)
    }

    fn back(&mut self, id: ViewId) -> Result<(), EngineError> {
        let view = self.view(id)?;
        if !view.can_go_back() {
            return Err(EngineError::HistoryUnavailable);
        }
        view.go_back(1);
        Ok(())
    }

    fn forward(&mut self, id: ViewId) -> Result<(), EngineError> {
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
        }
        if id == self.active {
            return Ok(());
        }
        if let Some(previous) = self.active {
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
        self.visible(id)?.set_focused(focused);
        Ok(())
    }

    fn resize(&mut self, id: ViewId, viewport: Viewport) -> Result<(), EngineError> {
        let (view, saved) = self
            .views
            .get_mut(&id)
            .ok_or(EngineError::InvalidView(id))?;
        *saved = viewport;
        view.set_hidpi_scale_factor(Scale::new(viewport.scale()));
        if self.active == Some(id) {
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
        self.surface
            .make_current()
            .map_err(|_| EngineError::BackendFailed("frame presentation"))?;
        view.paint();
        self.surface.present();
        Ok(())
    }

    fn poll(&mut self) -> Vec<Event> {
        self.servo.spin_event_loop();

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
        events.retain(|event| match event {
            Event::View { id, .. } => self.views.contains_key(id),
            Event::BackendError(_) => true,
        });
        // A software session has no host redraw callback. Servo's screenshot
        // pipeline reads pixels after the frame requested by its readiness
        // reply is painted. Drive that frame here, as in Servo's own tests.
        if self._window.is_none()
            && let Some(active) = self.active
            && events.iter().any(|event| {
                matches!(event, Event::View { id, event: ViewEvent::FrameReady } if *id == active)
            })
            && let Err(error) = self.present(active)
        {
            events.push(Event::BackendError(error));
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
    events: Events,
    policy: Rc<RequestPolicy>,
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
        self.emit(ViewEvent::HistoryChanged {
            back: current > 0,
            forward: current.saturating_add(1) < entries.len(),
        });
    }

    fn notify_load_status_changed(&self, _: WebView, status: servo::LoadStatus) {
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
        self.emit(ViewEvent::Crashed);
    }

    fn notify_closed(&self, _: WebView) {
        self.emit(ViewEvent::CloseRequested);
    }

    fn request_navigation(&self, _: WebView, request: servo::NavigationRequest) {
        if self.policy.allows_url(&request.url) {
            request.allow();
        } else {
            request.deny();
            self.emit(ViewEvent::NavigationBlocked);
        }
    }

    fn load_web_resource(&self, _: WebView, load: servo::WebResourceLoad) {
        apply_resource_policy(load, &self.policy);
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
