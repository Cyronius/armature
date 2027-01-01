/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::AtomicU64;

use euclid::Scale;
use log::warn;
use servo::{
    AuthenticationRequest, BluetoothDeviceSelectionRequest, ConsoleLogLevel,
    CreateNewWebViewRequest, Cursor, DeviceIndependentIntRect, DeviceIndependentPixel,
    DeviceIntPoint, DeviceIntSize, DevicePixel, EmbedderControl, EmbedderControlId, InputEventId,
    InputEventResult, PermissionRequest, RenderingContext, ScreenGeometry, WebView, WebViewBuilder,
    WebViewId,
};
use url::Url;

use crate::parser::location_bar_input_to_url;
use crate::running_app_state::{RunningAppState, UserInterfaceCommand, WebViewCollection};

// This should vary by zoom level and maybe actual text size (focused or under cursor)
#[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
pub(crate) const LINE_HEIGHT: f32 = 76.0;
#[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
pub(crate) const LINE_WIDTH: f32 = 76.0;

/// <https://github.com/web-platform-tests/wpt/blob/9320b1f724632c52929a3fdb11bdaf65eafc7611/webdriver/tests/classic/set_window_rect/set.py#L287-L290>
/// "A window size of 10x10px shouldn't be supported by any browser."
#[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
pub(crate) const MIN_WINDOW_INNER_SIZE: DeviceIntSize = DeviceIntSize::new(100, 100);

static SERVOSHELL_WINDOW_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub(crate) struct ServoShellWindowId(u64);

impl From<u64> for ServoShellWindowId {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl ServoShellWindowId {
    #[cfg_attr(not(any(target_os = "android", target_env = "ohos")), expect(unused))]
    pub(crate) fn next() -> ServoShellWindowId {
        ServoShellWindowId(SERVOSHELL_WINDOW_ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst))
    }
}

pub(crate) struct ServoShellWindow {
    /// The [`WebView`]s that have been added to this window.
    pub(crate) webview_collection: RefCell<WebViewCollection>,
    /// A handle to the [`PlatformWindow`] that servoshell is rendering in.
    platform_window: Rc<dyn PlatformWindow>,
    /// Whether or not this window should be closed at the end of the spin of the next event loop.
    close_scheduled: Cell<bool>,
    /// Whether or not the application interface needs to be updated.
    needs_update: Cell<bool>,
    /// Whether or not Servo needs to repaint its display. Currently this is global
    /// because every `WebView` shares a `RenderingContext`.
    needs_repaint: Cell<bool>,
    /// Pending [`UserInterfaceCommand`] that have yet to be processed by the main loop.
    pending_commands: RefCell<Vec<UserInterfaceCommand>>,
    /// Whether this is a privacy window. Every tab in one uses the engine's
    /// private resource and storage threads.
    privacy: bool,
}

pub(crate) enum TopLevelWebViewCreationRequest {
    WithUrl(Url),
    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    Restored(Rc<crate::desktop::session::SavedTab>),
    WithCreateRequest(CreateNewWebViewRequest),
}

impl ServoShellWindow {
    pub(crate) fn new(platform_window: Rc<dyn PlatformWindow>, privacy: bool) -> Self {
        Self {
            webview_collection: Default::default(),
            platform_window,
            close_scheduled: Default::default(),
            needs_update: Default::default(),
            needs_repaint: Default::default(),
            pending_commands: Default::default(),
            privacy,
        }
    }

    /// Whether this window is a privacy window.
    pub(crate) fn is_privacy(&self) -> bool {
        self.privacy
    }

    pub(crate) fn id(&self) -> ServoShellWindowId {
        self.platform_window().id()
    }

    /// Must be called *after* `self` is in `state.windows`, otherwise it will panic.
    pub(crate) fn create_and_activate_toplevel_webview(
        self: &Rc<Self>,
        state: Rc<RunningAppState>,
        creation_type: TopLevelWebViewCreationRequest,
    ) -> WebView {
        let webview = self.create_toplevel_webview(state, creation_type);
        self.activate_webview(webview.id());
        webview
    }

    /// Must be called *after* `self` is in `state.windows`, otherwise it will panic.
    #[servo::servo_tracing::instrument(skip(self, state, creation_type))]
    pub(crate) fn create_toplevel_webview(
        &self,
        state: Rc<RunningAppState>,
        creation_type: TopLevelWebViewCreationRequest,
    ) -> WebView {
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        let mut restored = None;
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        let opening = match &creation_type {
            TopLevelWebViewCreationRequest::WithUrl(url) => Some(url.clone()),
            TopLevelWebViewCreationRequest::Restored(tab) => Some(tab.url.clone()),
            TopLevelWebViewCreationRequest::WithCreateRequest(_) => None,
        };
        let mut webview_builder = match creation_type {
            #[cfg(not(any(target_os = "android", target_env = "ohos")))]
            TopLevelWebViewCreationRequest::Restored(tab) => {
                let builder =
                    WebViewBuilder::new(state.servo(), self.platform_window.rendering_context())
                        .url(tab.url.clone())
                        .restored_history(tab.past.clone(), tab.future.clone())
                        .load_when_shown(true);
                restored = Some(tab);
                builder
            },
            TopLevelWebViewCreationRequest::WithUrl(url) => {
                WebViewBuilder::new(state.servo(), self.platform_window.rendering_context())
                    .url(url)
            },
            TopLevelWebViewCreationRequest::WithCreateRequest(request) => {
                request.builder(self.platform_window.rendering_context())
            },
        };
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        let user_content_manager = if self.privacy {
            // Extensions do not work in privacy windows.
            state.user_content_manager.clone()
        } else {
            state.extensions.user_content_manager()
        };
        #[cfg(any(target_os = "android", target_env = "ohos"))]
        let user_content_manager = state.user_content_manager.clone();
        webview_builder = webview_builder
            .hidpi_scale_factor(self.platform_window.hidpi_scale_factor())
            .user_content_manager(user_content_manager)
            .privacy(self.privacy)
            .delegate(state.clone());

        #[cfg(all(
            feature = "gamepad",
            not(any(target_os = "android", target_env = "ohos"))
        ))]
        if let Some(gamepad_delegate) = state.gamepad_delegate() {
            webview_builder = webview_builder.gamepad_delegate(gamepad_delegate);
        }

        let webview = webview_builder.build();
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(url) = opening {
            state
                .browser_data
                .borrow_mut()
                .opening
                .insert(webview.id(), url);
        }
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(tab) = restored {
            state
                .browser_data
                .borrow_mut()
                .tab_history
                .insert(webview.id(), Some(tab));
        }
        self.add_webview(webview.clone());
        webview
    }

    /// Repaint the active [`WebView`].
    pub(crate) fn repaint_webviews(&self) {
        let Some(webview) = self.active_webview() else {
            return;
        };

        self.platform_window()
            .rendering_context()
            .make_current()
            .expect("Could not make PlatformWindow RenderingContext current");
        webview.paint();
        self.platform_window().rendering_context().present();
    }

    /// Whether or not this [`ServoShellWindow`] has any [`WebView`]s.
    pub(crate) fn should_close(&self) -> bool {
        self.webview_collection.borrow().is_empty() || self.close_scheduled.get()
    }

    pub(crate) fn webview_by_id(&self, id: WebViewId) -> Option<WebView> {
        self.webview_collection.borrow().get(id).cloned()
    }

    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    pub(crate) fn needs_update(&self) -> bool {
        self.needs_update.get()
    }

    pub(crate) fn set_needs_update(&self) {
        self.needs_update.set(true);
    }

    pub(crate) fn set_needs_repaint(&self) {
        self.needs_repaint.set(true)
    }

    #[cfg_attr(target_os = "android", expect(dead_code))]
    pub(crate) fn schedule_close(&self) {
        self.close_scheduled.set(true)
    }

    pub(crate) fn platform_window(&self) -> Rc<dyn PlatformWindow> {
        self.platform_window.clone()
    }

    pub(crate) fn add_webview(&self, webview: WebView) {
        webview.notify_theme_change(self.platform_window.theme());
        self.webview_collection.borrow_mut().add(webview.clone());
        // If `self` is not in `state.windows`, our notify_accessibility_tree_update() will panic.
        if self.platform_window.accessibility_active() {
            webview.set_accessibility_active(true);
        }
        self.set_needs_update();
        self.set_needs_repaint();
    }

    pub(crate) fn webview_ids(&self) -> Vec<WebViewId> {
        self.webview_collection.borrow().creation_order.clone()
    }

    /// Returns all [`WebView`]s in creation order.
    pub(crate) fn webviews(&self) -> Vec<(WebViewId, WebView)> {
        self.webview_collection
            .borrow()
            .all_in_creation_order()
            .map(|(id, webview)| (id, webview.clone()))
            .collect()
    }

    pub(crate) fn activate_webview(&self, webview_id: WebViewId) {
        self.webview_collection
            .borrow_mut()
            .activate_webview(webview_id);
        self.set_needs_update();
    }

    #[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
    pub(crate) fn activate_webview_by_index(&self, index_to_activate: usize) {
        self.webview_collection
            .borrow_mut()
            .activate_webview_by_index(index_to_activate);
        self.set_needs_update();
    }

    #[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
    pub(crate) fn get_active_webview_index(&self) -> Option<usize> {
        let active_id = self.webview_collection.borrow().active_id()?;
        self.webviews()
            .iter()
            .position(|webview| webview.0 == active_id)
    }

    pub(crate) fn update_and_request_repaint_if_necessary(&self, state: &RunningAppState) {
        let updated_user_interface = self.needs_update.take() &&
            self.platform_window
                .update_user_interface_state(state, self);

        // Delegate handlers may have asked us to present or update painted WebView contents.
        // Currently, egui-file-dialog dialogs need to be constantly redrawn or animations aren't fluid.
        let needs_repaint = self.needs_repaint.take();
        if updated_user_interface || needs_repaint {
            self.platform_window.request_repaint(self);
        }
    }

    /// Close the given [`WebView`] via its [`WebViewId`].
    ///
    /// Note: This can happen because we can trigger a close with a UI action and then get
    /// the close notification via the [`WebViewDelegate`] later.
    pub(crate) fn close_webview(&self, webview_id: WebViewId) {
        let mut webview_collection = self.webview_collection.borrow_mut();
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        let at = webview_collection
            .creation_order
            .iter()
            .position(|id| *id == webview_id)
            .unwrap_or_default();
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        let front = webview_collection.active_id() == Some(webview_id);
        let Some(view) = webview_collection.remove(webview_id) else {
            return;
        };
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(headed) = self.platform_window.as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref()
        {
            chrome.record_closed(&view, at, front, self.is_privacy());
        }
        drop(view);
        self.platform_window
            .dismiss_embedder_controls_for_webview(webview_id);

        self.set_needs_update();
        self.set_needs_repaint();
    }

    /// Close a tab. The last one closes its window, which can then be reopened with it.
    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    pub(crate) fn close_tab(&self, webview_id: WebViewId) {
        if self.webviews().len() > 1 {
            self.close_webview(webview_id);
        } else {
            self.schedule_close();
        }
    }

    fn step(&self, view: &WebView, back: bool) {
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(headed) = self.platform_window.as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref()
        {
            chrome.step(view, back);
            return;
        }
        if back {
            view.go_back(1);
        } else {
            view.go_forward(1);
        }
    }

    pub(crate) fn notify_favicon_changed(&self, _webview: WebView) {
        self.set_needs_repaint();
    }

    #[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
    pub(crate) fn hidpi_scale_factor_changed(&self) {
        let new_scale_factor = self.platform_window.hidpi_scale_factor();
        for webview in self.webview_collection.borrow().values() {
            webview.set_hidpi_scale_factor(new_scale_factor);
        }
    }

    pub(crate) fn active_webview(&self) -> Option<WebView> {
        self.webview_collection.borrow().active().cloned()
    }

    #[cfg_attr(
        not(any(target_os = "android", target_env = "ohos")),
        expect(dead_code)
    )]
    pub(crate) fn active_or_newest_webview(&self) -> Option<WebView> {
        let webview_collection = self.webview_collection.borrow();
        webview_collection
            .active()
            .or(webview_collection.newest())
            .cloned()
    }

    pub(crate) fn show_embedder_control(
        &self,
        webview: WebView,
        embedder_control: EmbedderControl,
    ) {
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(headed) = self.platform_window.as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref() &&
            chrome.leaves_source_of(&webview, embedder_control.id()) &&
            let EmbedderControl::SimpleDialog(message) = embedder_control
        {
            // A page that is left does not speak over the address of the next one.
            message.dismiss();
            return;
        }
        self.platform_window
            .show_embedder_control(webview.id(), embedder_control);
        self.set_needs_update();
        self.set_needs_repaint();
    }

    pub(crate) fn hide_embedder_control(
        &self,
        webview: WebView,
        embedder_control: EmbedderControlId,
    ) {
        self.platform_window
            .hide_embedder_control(webview.id(), embedder_control);
        self.set_needs_update();
        self.set_needs_repaint();
    }

    pub(crate) fn queue_user_interface_command(&self, command: UserInterfaceCommand) {
        self.pending_commands.borrow_mut().push(command)
    }

    /// Takes any events generated during UI updates and performs their actions.
    pub(crate) fn handle_interface_commands(
        self: &Rc<Self>,
        state: &Rc<RunningAppState>,
        create_platform_window: Option<&dyn Fn(Url) -> Rc<dyn PlatformWindow>>,
    ) {
        let commands = std::mem::take(&mut *self.pending_commands.borrow_mut());
        for event in commands {
            match event {
                UserInterfaceCommand::Go(location) => {
                    self.set_needs_update();
                    let Some(url) = location_bar_input_to_url(
                        &location.clone(),
                        &state.servoshell_preferences.searchpage,
                    ) else {
                        warn!("failed to parse location");
                        break;
                    };
                    if let Some(active_webview) = self.active_webview() {
                        active_webview.load(url.into_url());
                    }
                },
                UserInterfaceCommand::Back => {
                    if let Some(active_webview) = self.active_webview() {
                        self.step(&active_webview, true);
                    }
                },
                UserInterfaceCommand::Forward => {
                    if let Some(active_webview) = self.active_webview() {
                        self.step(&active_webview, false);
                    }
                },
                UserInterfaceCommand::Reload => {
                    self.set_needs_update();
                    if let Some(active_webview) = self.active_webview() {
                        active_webview.reload();
                    }
                },
                command @ (UserInterfaceCommand::NewWebView |
                UserInterfaceCommand::NewWebViewBeside) => {
                    self.set_needs_update();
                    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
                    let front = self.active_webview().map(|webview| webview.id());
                    let url = Url::parse("servo:newtab").expect("Should always be able to parse");
                    let webview = self.create_and_activate_toplevel_webview(
                        state.clone(),
                        TopLevelWebViewCreationRequest::WithUrl(url),
                    );
                    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
                    if let Some(front) = front &&
                        matches!(command, UserInterfaceCommand::NewWebViewBeside)
                    {
                        state
                            .browser_data
                            .borrow_mut()
                            .beside
                            .insert(webview.id(), front);
                    }
                    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
                    if let Some(headed) = self.platform_window.as_headed_window() {
                        headed.focus_new_tab_address(self);
                    }
                },
                #[cfg(not(any(target_os = "android", target_env = "ohos")))]
                UserInterfaceCommand::RestoreSession => {
                    if let Some(create_window) = create_platform_window {
                        let previous = state.browser_data.borrow_mut().take_previous(false);
                        for saved in previous {
                            let platform = create_window(saved.tabs[saved.selected].url.clone());
                            saved.open(state, platform);
                        }
                    }
                },
                #[cfg(not(any(target_os = "android", target_env = "ohos")))]
                UserInterfaceCommand::RestoreClosedWindow => {
                    let Some(create_window) = create_platform_window else {
                        continue;
                    };
                    let saved = (!self.is_privacy())
                        .then(|| state.browser_data.borrow_mut().take_closed())
                        .flatten();
                    if let Some(saved) = saved {
                        let platform = create_window(saved.tabs[saved.selected].url.clone());
                        saved.open(state, platform);
                    } else if let Some(headed) = self.platform_window().as_headed_window() &&
                        let Some(chrome) = headed.chrome().as_ref()
                    {
                        chrome.open_panel("nothingClosed");
                    }
                },
                UserInterfaceCommand::NewWindow(creation_request) => {
                    let Some(create_platform_window) = create_platform_window else {
                        continue;
                    };
                    let url = match &creation_request {
                        TopLevelWebViewCreationRequest::WithUrl(url) => url.clone(),
                        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
                        TopLevelWebViewCreationRequest::Restored(tab) => tab.url.clone(),
                        TopLevelWebViewCreationRequest::WithCreateRequest(..) => {
                            Url::parse("servo:newtab").unwrap()
                        },
                    };
                    let platform_window = create_platform_window(url);
                    state.open_window(platform_window, creation_request, false);
                },
                UserInterfaceCommand::NewPrivacyWindow => {
                    let Some(create_platform_window) = create_platform_window else {
                        continue;
                    };
                    let url = Url::parse("servo:newtab").expect("Should always be able to parse");
                    let platform_window = create_platform_window(url.clone());
                    state.open_window(
                        platform_window,
                        TopLevelWebViewCreationRequest::WithUrl(url),
                        true,
                    );
                },
            }
        }
    }
}

/// A `PlatformWindow` abstracts away the differents kinds of platform windows that might
/// be used in a servoshell execution. This currently includes headed (winit) and headless
/// windows.
pub(crate) trait PlatformWindow {
    /// Whether or not the platform manages focus. This is used to decide whether
    /// servoshell should focus another window when one closes.
    fn platform_manages_focus(&self) -> bool {
        false
    }

    fn id(&self) -> ServoShellWindowId;
    fn screen_geometry(&self) -> ScreenGeometry;
    #[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
    fn device_hidpi_scale_factor(&self) -> Scale<f32, DeviceIndependentPixel, DevicePixel>;
    fn hidpi_scale_factor(&self) -> Scale<f32, DeviceIndependentPixel, DevicePixel>;
    /// Inform the `Window` that the state of a `WebView` has changed and that it should
    /// do an incremental update of user interface state. Returns `true` if the user
    /// interface actually changed and a rebuild  and repaint is needed, `false` otherwise.
    fn update_user_interface_state(&self, _: &RunningAppState, _: &ServoShellWindow) -> bool {
        false
    }
    /// Request that the window redraw itself. It is up to the window to do this
    /// once the windowing system is ready. If this is a headless window, the redraw
    /// will happen immediately.
    fn request_repaint(&self, _: &ServoShellWindow);
    /// Request a new outer size for the window, including external decorations.
    /// This should be the same as `window.outerWidth` and `window.outerHeight``
    fn request_resize(&self, webview: &WebView, outer_size: DeviceIntSize)
    -> Option<DeviceIntSize>;
    fn set_position(&self, _point: DeviceIntPoint) {}
    fn set_fullscreen(&self, _view: WebViewId, _state: bool) {}
    fn set_cursor(&self, _cursor: Cursor) {}
    #[cfg(all(
        feature = "webxr",
        not(any(target_os = "android", target_env = "ohos"))
    ))]
    fn new_glwindow(
        &self,
        event_loop: &winit::event_loop::ActiveEventLoop,
    ) -> Rc<dyn servo::webxr::GlWindow>;
    /// This returns [`RenderingContext`] matching the viewport.
    fn rendering_context(&self) -> Rc<dyn RenderingContext>;
    fn theme(&self) -> servo::Theme {
        servo::Theme::Light
    }
    fn window_rect(&self) -> DeviceIndependentIntRect;
    fn maximize(&self, _: &WebView) {}
    fn has_platform_focus(&self) -> bool {
        true
    }

    fn show_embedder_control(&self, _: WebViewId, _: EmbedderControl) {}
    fn hide_embedder_control(&self, _: WebViewId, _: EmbedderControlId) {}
    fn dismiss_embedder_controls_for_webview(&self, _: WebViewId) {}
    fn show_bluetooth_device_dialog(
        &self,
        _: WebViewId,
        _request: BluetoothDeviceSelectionRequest,
    ) {
    }
    fn show_permission_dialog(&self, _: WebViewId, _: PermissionRequest) {}
    fn show_http_authentication_dialog(&self, _: WebViewId, _: AuthenticationRequest) {}

    fn notify_input_event_handled(
        &self,
        _webview: &WebView,
        _id: InputEventId,
        _result: InputEventResult,
    ) {
    }

    fn notify_crashed(&self, _: WebView, _reason: String, _backtrace: Option<String>) {}
    fn show_console_message(&self, _level: ConsoleLogLevel, _message: &str) {}

    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    /// If this window is a headed window, access the concrete type.
    fn as_headed_window(&self) -> Option<&crate::desktop::headed_window::HeadedWindow> {
        None
    }

    #[cfg(any(target_os = "android", target_env = "ohos"))]
    /// If this window is a headed window, access the concrete type.
    fn as_headed_window(&self) -> Option<&crate::egl::app::EmbeddedPlatformWindow> {
        None
    }

    fn notify_accessibility_tree_update(&self, _: WebView, _: accesskit::TreeUpdate) {}

    /// Whether the system asked for the accessibility tree of this window.
    fn accessibility_active(&self) -> bool {
        false
    }
}
