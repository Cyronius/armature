/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared state and methods for desktop and EGL implementations.

use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::rc::Rc;

use crossbeam_channel::{Receiver, Sender, unbounded};
use euclid::Rect;
#[cfg(all(
    feature = "gamepad",
    not(any(target_os = "android", target_env = "ohos"))
))]
use gilrs::Event;
use image::{DynamicImage, ImageFormat, RgbaImage};
#[cfg(all(
    any(coverage, llvm_pgo),
    any(target_os = "android", target_env = "ohos")
))]
use libc::c_char;
use log::{error, info, warn};
#[cfg(all(
    feature = "gamepad",
    not(any(target_os = "android", target_env = "ohos"))
))]
use servo::GamepadIndex;
use servo::{
    AllowOrDenyRequest, AuthenticationRequest, BluetoothDeviceSelectionRequest, CSSPixel,
    ConsoleLogLevel, CreateNewWebViewRequest, DeviceIntPoint, DeviceIntSize, EmbedderControl,
    EmbedderControlId, EventLoopWaker, FormResendRequest, GenericSender, InputEvent, InputEventId,
    InputEventResult, JSValue, LoadStatus, NavigationRequest, PermissionRequest, PrefValue,
    Preferences, ScreenshotCaptureError, Servo, ServoDelegate, ServoError, TraversalId,
    UserContentManager, WebDriverCommandMsg, WebDriverJSResult, WebDriverLoadStatus,
    WebDriverScriptCommand, WebDriverSenders, WebView, WebViewDelegate, WebViewId,
};
use url::Url;

#[cfg(not(any(target_os = "android", target_env = "ohos")))]
use crate::desktop::extensions::{ExtensionHost, Incoming};
#[cfg(all(
    feature = "gamepad",
    not(any(target_os = "android", target_env = "ohos"))
))]
pub(crate) use crate::desktop::gamepad::ServoshellGamepadDelegate;
use crate::prefs::{EXPERIMENTAL_PREFS, ServoShellPreferences};
use crate::webdriver::WebDriverEmbedderControls;
use crate::window::{
    PlatformWindow, ServoShellWindow, ServoShellWindowId, TopLevelWebViewCreationRequest,
};

#[cfg(all(
    any(coverage, llvm_pgo),
    any(target_os = "android", target_env = "ohos")
))]
unsafe extern "C" {
    fn __llvm_profile_set_filename(file: *const c_char);
    fn __llvm_profile_write_file();
}

#[derive(Default)]
pub struct WebViewCollection {
    /// List of top-level browsing contexts.
    /// Modified by EmbedderMsg::WebViewOpened and EmbedderMsg::WebViewClosed,
    /// and we exit if it ever becomes empty.
    webviews: HashMap<WebViewId, WebView>,

    /// The order in which the webviews were created.
    pub(crate) creation_order: Vec<WebViewId>,

    /// The webviews that have been active, the latest one last.
    activation_order: Vec<WebViewId>,

    /// The [`WebView`] that is currently active. This is the [`WebView`] that is shown and has
    /// input focus.
    active_webview_id: Option<WebViewId>,

    /// Whether or not the active WebView in this collection has system focus.
    has_system_focus: bool,
}

impl WebViewCollection {
    pub fn add(&mut self, webview: WebView) {
        let id = webview.id();
        self.creation_order.push(id);
        self.webviews.insert(id, webview);
    }

    /// Removes a webview from the collection by [`WebViewId`]. If the removed [`WebView`] was the active
    /// [`WebView`] then the one that was active before it is activated, or else its neighbour.
    pub fn remove(&mut self, id: WebViewId) -> Option<WebView> {
        let at = self.creation_order.iter().position(|other| *other == id);
        self.creation_order.retain(|&webview_id| webview_id != id);
        self.activation_order.retain(|&webview_id| webview_id != id);
        let removed_webview = self.webviews.remove(&id);

        if self.active_webview_id == Some(id) {
            self.active_webview_id = None;
            let next = (self.activation_order.last())
                .or(at.and_then(|at| self.creation_order.get(at)))
                .or(self.creation_order.last());
            if let Some(next) = next {
                self.activate_webview(*next);
            }
        }

        removed_webview
    }

    /// After a restart no tab was in front before, so a closed tab gives way to its neighbour.
    #[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
    pub(crate) fn forget_earlier_tabs(&mut self) {
        let active = self.active_webview_id;
        self.activation_order.retain(|id| Some(*id) == active);
    }

    pub fn get(&self, id: WebViewId) -> Option<&WebView> {
        self.webviews.get(&id)
    }

    pub fn active(&self) -> Option<&WebView> {
        self.active_webview_id.and_then(|id| self.webviews.get(&id))
    }

    pub fn active_id(&self) -> Option<WebViewId> {
        self.active_webview_id
    }

    /// Gets a reference to the most recently created webview, if any.
    pub fn newest(&self) -> Option<&WebView> {
        self.creation_order
            .last()
            .and_then(|id| self.webviews.get(id))
    }

    pub fn all_in_creation_order(&self) -> impl Iterator<Item = (WebViewId, &WebView)> {
        self.creation_order
            .iter()
            .filter_map(move |id| self.webviews.get(id).map(|webview| (*id, webview)))
    }

    /// Returns an iterator over all webview references (in arbitrary order).
    pub fn values(&self) -> impl Iterator<Item = &WebView> {
        self.webviews.values()
    }

    /// Returns true if the collection contains no webviews.
    pub fn is_empty(&self) -> bool {
        self.webviews.is_empty()
    }

    pub(crate) fn activate_webview(&mut self, id_to_activate: WebViewId) {
        assert!(self.creation_order.contains(&id_to_activate));

        self.active_webview_id = Some(id_to_activate);
        self.activation_order.retain(|id| *id != id_to_activate);
        self.activation_order.push(id_to_activate);
        for (webview_id, webview) in self.all_in_creation_order() {
            if id_to_activate == webview_id {
                if self.has_system_focus {
                    webview.set_focused(true);
                }
                webview.show();
            } else {
                if self.has_system_focus {
                    webview.set_focused(false);
                }
                webview.hide();
            }
        }
    }

    pub(crate) fn activate_webview_by_index(&mut self, index: usize) {
        let Some(webview_id) = self.creation_order.get(index) else {
            // Just ignore requests to activate unknown WebViews. This can happen by pressing
            // keyboard shortcuts in the interface.
            return;
        };
        self.activate_webview(*webview_id);
    }

    /// Put a tab in front of another in the window's order, or at the end.
    #[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
    pub(crate) fn move_before(&mut self, id: WebViewId, before: Option<WebViewId>) {
        if before == Some(id) || !self.webviews.contains_key(&id) {
            return;
        }
        self.creation_order.retain(|other| *other != id);
        let at = before
            .and_then(|before| {
                self.creation_order
                    .iter()
                    .position(|other| *other == before)
            })
            .unwrap_or(self.creation_order.len());
        self.creation_order.insert(at, id);
    }

    pub(crate) fn set_focused(&mut self, focused: bool) {
        self.has_system_focus = focused;
        if let Some(active) = self.active() {
            active.set_focused(focused);
        }
    }
}

/// A command received via the user interacting with the user interface.
#[cfg_attr(any(target_os = "android", target_env = "ohos"), expect(dead_code))]
pub(crate) enum UserInterfaceCommand {
    #[cfg_attr(
        not(any(target_os = "android", target_env = "ohos")),
        expect(dead_code)
    )]
    Go(String),
    Back,
    Forward,
    #[cfg_attr(
        not(any(target_os = "android", target_env = "ohos")),
        expect(dead_code)
    )]
    Reload,
    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    RestoreSession,
    /// Open the window that closed last again.
    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    RestoreClosedWindow,
    NewWebView,
    /// Open a new tab that belongs beside the one in front, as Ctrl+T does.
    NewWebViewBeside,
    NewWindow(TopLevelWebViewCreationRequest),
    /// Open a new privacy window, isolated from ordinary browsing state.
    NewPrivacyWindow,
}

pub(crate) struct RunningAppState {
    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    pub(crate) browser_data: RefCell<crate::desktop::chrome::BrowserData>,
    /// The gamepad provider, used for handling gamepad events and set on each WebView.
    /// May be `None` if gamepad support is disabled or failed to initialize.
    #[cfg(all(
        feature = "gamepad",
        not(any(target_os = "android", target_env = "ohos"))
    ))]
    gamepad_delegate: Option<Rc<ServoshellGamepadDelegate>>,

    /// The [`WebDriverSenders`] used to reply to pending WebDriver requests.
    pub(crate) webdriver_senders: RefCell<WebDriverSenders>,

    /// When running in WebDriver mode, [`WebDriverEmbedderControls`] is a virtual container
    /// for all embedder controls. This overrides the normal behavior where these controls
    /// are shown in the GUI or not processed at all in headless mode.
    pub(crate) webdriver_embedder_controls: WebDriverEmbedderControls,

    /// A [`HashMap`] of pending WebDriver events. It is the WebDriver embedder's responsibility
    /// to inform the WebDriver server when the event has been fully handled. This map is used
    /// to report back to WebDriver when that happens.
    pub(crate) pending_webdriver_events: RefCell<HashMap<InputEventId, (WebViewId, Sender<()>)>>,

    /// A [`Receiver`] for receiving commands from a running WebDriver server, if WebDriver
    /// was enabled.
    pub(crate) webdriver_receiver: Option<Receiver<WebDriverCommandMsg>>,

    /// servoshell specific preferences created during startup of the application.
    pub(crate) servoshell_preferences: ServoShellPreferences,

    /// A handle to the Servo instance.
    pub(crate) servo: Servo,

    /// Whether or not the application has achieved stable image output. This is used
    /// for the `exit_after_stable_image` option.
    pub(crate) achieved_stable_image: Rc<Cell<bool>>,

    /// The [`UserContentManager`] for all `WebView`s created.
    pub(crate) user_content_manager: Rc<UserContentManager>,

    /// The host of the browser extensions.
    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    pub(crate) extensions: Rc<ExtensionHost>,

    /// Whether or not program exit has been triggered. This means that all windows
    /// will be destroyed and shutdown will start at the end of the current event loop.
    exit_scheduled: Cell<bool>,

    /// Whether the user has enabled experimental preferences.
    #[cfg_attr(not(target_os = "android"), expect(dead_code))]
    experimental_preferences_enabled: Cell<bool>,

    /// The set of [`ServoShellWindow`]s that currently exist for this instance of servoshell.
    ///
    /// These are stored in creation order to ensure consistent focus behavior.
    // This is the last field of the struct to ensure that windows are dropped *after* all
    // other references to the relevant rendering contexts have been destroyed.
    // See https://github.com/servo/servo/issues/36711.
    windows: RefCell<Vec<Rc<ServoShellWindow>>>,

    /// The currently focused [`ServoShellWindow`], if one is focused.
    focused_window: RefCell<Option<Rc<ServoShellWindow>>>,
}

impl RunningAppState {
    pub(crate) fn new(
        servo: Servo,
        servoshell_preferences: ServoShellPreferences,
        event_loop_waker: Box<dyn EventLoopWaker>,
        user_content_manager: Rc<UserContentManager>,
        #[cfg(not(any(target_os = "android", target_env = "ohos")))] extensions: Rc<ExtensionHost>,
        default_preferences: Preferences,
        #[cfg(all(
            feature = "gamepad",
            not(any(target_os = "android", target_env = "ohos"))
        ))]
        gamepad_delegate: Option<Rc<ServoshellGamepadDelegate>>,
    ) -> Self {
        servo.set_delegate(Rc::new(ServoShellServoDelegate));

        let webdriver_receiver = servoshell_preferences.webdriver_port.get().map(|port| {
            let (embedder_sender, embedder_receiver) = unbounded();
            webdriver_server::start_server(
                port,
                embedder_sender,
                event_loop_waker,
                default_preferences,
            );
            embedder_receiver
        });

        let experimental_preferences_enabled =
            Cell::new(servoshell_preferences.experimental_preferences_enabled);

        Self {
            #[cfg(not(any(target_os = "android", target_env = "ohos")))]
            browser_data: RefCell::new(if servoshell_preferences.web_chrome {
                crate::desktop::chrome::BrowserData::new(servoshell_preferences.privacy_mode)
            } else {
                Default::default()
            }),
            windows: Default::default(),
            focused_window: Default::default(),
            #[cfg(all(
                feature = "gamepad",
                not(any(target_os = "android", target_env = "ohos"))
            ))]
            gamepad_delegate,
            webdriver_senders: RefCell::default(),
            webdriver_embedder_controls: Default::default(),
            pending_webdriver_events: Default::default(),
            webdriver_receiver,
            servoshell_preferences,
            servo,
            achieved_stable_image: Default::default(),
            exit_scheduled: Default::default(),
            user_content_manager,
            #[cfg(not(any(target_os = "android", target_env = "ohos")))]
            extensions,
            experimental_preferences_enabled,
        }
    }

    pub(crate) fn open_window(
        self: &Rc<Self>,
        platform_window: Rc<dyn PlatformWindow>,
        creation_request: TopLevelWebViewCreationRequest,
        privacy: bool,
    ) -> Rc<ServoShellWindow> {
        let window = Rc::new(ServoShellWindow::new(platform_window.clone(), privacy));
        self.windows.borrow_mut().push(window.clone());
        window.create_and_activate_toplevel_webview(self.clone(), creation_request);

        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if self.servoshell_preferences.web_chrome &&
            let Some(headed) = platform_window.as_headed_window()
        {
            headed.create_chrome(self, &window);
        }

        // If the window already has platform focus, mark it as focused in our application state.
        if platform_window.has_platform_focus() {
            self.set_window_has_focus(window.clone(), true);
        }

        window
    }

    pub(crate) fn windows<'a>(&'a self) -> Ref<'a, Vec<Rc<ServoShellWindow>>> {
        self.windows.borrow()
    }

    pub(crate) fn focused_window(&self) -> Option<Rc<ServoShellWindow>> {
        self.focused_window.borrow().clone()
    }

    pub(crate) fn set_window_has_focus(&self, window: Rc<ServoShellWindow>, has_focus: bool) {
        let mut focused_window = self.focused_window.borrow_mut();

        // If another window had focus before and this new window is gaining it, then
        // ensure that the old window is explicitly unfocused.
        if let Some(previously_focused_window) = &*focused_window &&
            !Rc::ptr_eq(previously_focused_window, &window) &&
            has_focus
        {
            previously_focused_window
                .webview_collection
                .borrow_mut()
                .set_focused(false);
        }

        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        let chrome_has_focus = window
            .platform_window()
            .as_headed_window()
            .is_some_and(|headed| headed.chrome_has_focus());
        #[cfg(any(target_os = "android", target_env = "ohos"))]
        let chrome_has_focus = false;
        window
            .webview_collection
            .borrow_mut()
            .set_focused(has_focus && !chrome_has_focus);

        if let Some(previously_focused_window) = &*focused_window &&
            Rc::ptr_eq(previously_focused_window, &window) &&
            !has_focus
        {
            *focused_window = None;
        } else if has_focus {
            *focused_window = Some(window);
        }
    }

    #[cfg_attr(target_os = "android", expect(dead_code))]
    pub(crate) fn window(&self, id: ServoShellWindowId) -> Option<Rc<ServoShellWindow>> {
        self.windows
            .borrow()
            .iter()
            .find(|window| window.id() == id)
            .cloned()
    }

    pub(crate) fn webview_by_id(&self, webview_id: WebViewId) -> Option<WebView> {
        self.windows()
            .iter()
            .find_map(|window| window.webview_by_id(webview_id))
    }

    pub(crate) fn webdriver_receiver(&self) -> Option<&Receiver<WebDriverCommandMsg>> {
        self.webdriver_receiver.as_ref()
    }

    pub(crate) fn servo(&self) -> &Servo {
        &self.servo
    }

    #[cfg(all(
        feature = "gamepad",
        not(any(target_os = "android", target_env = "ohos"))
    ))]
    pub(crate) fn gamepad_delegate(&self) -> Option<Rc<ServoshellGamepadDelegate>> {
        self.gamepad_delegate.clone()
    }

    pub(crate) fn schedule_exit(&self) {
        // When explicitly required to shutdown, unset webdriver port
        // which allows normal shutdown.
        // Note that when not explicitly required to shutdown, we still keep Servo alive
        // when all tabs are closed when `webdriver_port` enabled, which is necessary
        // to run wpt test using servodriver.
        self.servoshell_preferences.webdriver_port.set(None);
        self.exit_scheduled.set(true);

        #[cfg(all(
            any(coverage, llvm_pgo),
            any(target_os = "android", target_env = "ohos")
        ))]
        {
            use std::ffi::CString;

            use crate::prefs::default_config_dir;

            let mut profile_path = default_config_dir().expect("Need a config dir");
            profile_path.push("profiles/");
            let filename = format!(
                "{}/profile-%h-%p.profraw",
                profile_path.to_str().expect("Should be unicode")
            );
            let c_filename = CString::new(filename).expect("Need a valid cstring");
            unsafe {
                __llvm_profile_set_filename(c_filename.as_ptr() as *const c_char);
                __llvm_profile_write_file()
            }
        }
    }

    #[cfg_attr(not(target_os = "android"), expect(dead_code))]
    pub(crate) fn set_experimental_preferences_enabled(&self, new_value: bool) {
        let old_value = self.experimental_preferences_enabled.replace(new_value);
        if old_value == new_value {
            return;
        }
        for pref in EXPERIMENTAL_PREFS {
            self.servo.set_preference(pref, PrefValue::Bool(new_value));
        }
    }

    /// Close any [`ServoShellWindow`] that doesn't have an open [`WebView`].
    fn close_empty_windows(&self) {
        let mut move_focus = false;
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        for window in self.windows.borrow().iter() {
            if self.exit_scheduled.get() || window.should_close() {
                self.extensions.release_window(window);
                if let Some(headed) = window.platform_window().as_headed_window() {
                    headed.hide();
                }
            }
        }
        self.windows.borrow_mut().retain(|window| {
            if !self.exit_scheduled.get() && !window.should_close() {
                return true;
            }

            if let Some(focused_window) = self.focused_window() &&
                Rc::ptr_eq(window, &focused_window)
            {
                *self.focused_window.borrow_mut() = None;
                move_focus = !focused_window.platform_window().platform_manages_focus();
            }
            false
        });

        // If the platform doesn't manage focus, then focus the most recently opened
        // window.
        if move_focus &&
            let Some(newly_focused_window) = self
                .windows()
                .iter()
                .rev()
                .find(|window| !window.platform_window().platform_manages_focus())
                .cloned()
        {
            self.set_window_has_focus(newly_focused_window, true);
        }
    }

    /// Spins the internal application event loop.
    ///
    /// - Notifies Servo about incoming gamepad events
    /// - Spin the Servo event loop, which will update Servo's embedding layer and trigger
    ///   delegate methods.
    ///
    /// Returns true if the event loop should continue spinning and false if it should exit.
    pub(crate) fn spin_event_loop(
        self: &Rc<Self>,
        create_platform_window: Option<&dyn Fn(Url) -> Rc<dyn PlatformWindow>>,
    ) -> bool {
        self.handle_webdriver_messages(create_platform_window);

        self.servo.spin_event_loop();

        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        self.extensions.tick(self);

        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        let mut snapshot_needed = false;
        for window in self.windows.borrow().iter() {
            #[cfg(not(any(target_os = "android", target_env = "ohos")))]
            if let Some(headed) = window.platform_window().as_headed_window() {
                headed.tick_chrome(window, self);
                snapshot_needed |= window.needs_update();
            }
            window.update_and_request_repaint_if_necessary(self);
        }

        // We clone here to avoid a double borrow. User interface commands can update the list of windows.
        let windows: Vec<_> = self.windows.borrow().iter().cloned().collect();
        for window in windows {
            window.handle_interface_commands(self, create_platform_window);
        }

        if self.servoshell_preferences.exit_after_stable_image && self.achieved_stable_image.get() {
            self.schedule_exit();
        }

        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if self.servoshell_preferences.web_chrome &&
            (snapshot_needed ||
                self.exit_scheduled.get() ||
                self.windows()
                    .iter()
                    .any(|window| window.needs_update() || window.should_close()))
        {
            self.browser_data
                .borrow_mut()
                .snapshot(&self.windows(), self.exit_scheduled.get());
        }
        self.close_empty_windows();

        // When no more windows are open, exit the application. Do not do this when
        // running WebDriver, which expects to keep running with no WebView open.
        if self.servoshell_preferences.webdriver_port.get().is_none() &&
            self.windows.borrow().is_empty()
        {
            self.schedule_exit()
        }

        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if self.exit_scheduled.get() {
            self.browser_data.borrow_mut().finish_writes();
        }
        !self.exit_scheduled.get()
    }

    fn maybe_window_for_webview(&self, webview: &WebView) -> Option<Rc<ServoShellWindow>> {
        // Look up the ServoShellWindow by RenderingContext. This method can be called while a
        // WebView is being constructed, which means that it may not fully be associated with a
        // ServoShellWindow yet.
        let rendering_context = webview.rendering_context();
        self.windows()
            .iter()
            .find(|window| {
                Rc::ptr_eq(
                    &window.platform_window().rendering_context(),
                    &rendering_context,
                )
            })
            .cloned()
    }

    /// Whether the window of a page belongs to the interface and its tabs.
    fn has_tabs(&self, _webview: &WebView) -> bool {
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        return self
            .maybe_window_for_webview(_webview)
            .is_some_and(|window| {
                window
                    .platform_window()
                    .as_headed_window()
                    .is_some_and(|headed| headed.chrome().is_some())
            });
        #[cfg(any(target_os = "android", target_env = "ohos"))]
        false
    }

    pub(crate) fn window_for_webview(&self, webview: &WebView) -> Rc<ServoShellWindow> {
        self.maybe_window_for_webview(webview)
            .unwrap_or_else(|| panic!("Looking for unexpected WebView: {:?}", webview.id()))
    }

    pub(crate) fn platform_window_for_webview(&self, webview: &WebView) -> Rc<dyn PlatformWindow> {
        self.window_for_webview(webview).platform_window()
    }

    /// If we are exiting after achieving a stable image or we want to save the display of the
    /// [`WebView`] to an image file, request a screenshot of the [`WebView`].
    fn maybe_request_screenshot(&self, webview: WebView) {
        let output_path = self.servoshell_preferences.output_image_path.clone();
        if !self.servoshell_preferences.exit_after_stable_image && output_path.is_none() {
            return;
        }

        // Never request more than a single screenshot for now.
        let achieved_stable_image = self.achieved_stable_image.clone();
        if achieved_stable_image.get() {
            return;
        }

        webview.take_screenshot(None, move |image| {
            achieved_stable_image.set(true);

            let Some(output_path) = output_path else {
                return;
            };

            let image = match image {
                Ok(image) => image,
                Err(error) => {
                    error!("Could not take screenshot: {error:?}");
                    return;
                },
            };

            let image_format = ImageFormat::from_path(&output_path).unwrap_or(ImageFormat::Png);
            if let Err(error) =
                DynamicImage::ImageRgba8(image).save_with_format(output_path, image_format)
            {
                error!("Failed to save screenshot: {error}.");
            }
        });
    }

    pub(crate) fn set_pending_traversal(
        &self,
        traversal_id: TraversalId,
        sender: GenericSender<WebDriverLoadStatus>,
    ) {
        self.webdriver_senders
            .borrow_mut()
            .pending_traversals
            .insert(traversal_id, sender);
    }

    pub(crate) fn set_load_status_sender(
        &self,
        webview_id: WebViewId,
        sender: GenericSender<WebDriverLoadStatus>,
    ) {
        self.webdriver_senders
            .borrow_mut()
            .load_status_senders
            .insert(webview_id, sender);
    }

    fn remove_load_status_sender(&self, webview_id: WebViewId) {
        self.webdriver_senders
            .borrow_mut()
            .load_status_senders
            .remove(&webview_id);
    }

    fn set_script_command_interrupt_sender(
        &self,
        sender: Option<GenericSender<WebDriverJSResult>>,
    ) {
        self.webdriver_senders
            .borrow_mut()
            .script_evaluation_interrupt_sender = sender;
    }

    pub(crate) fn handle_webdriver_input_event(
        &self,
        webview_id: WebViewId,
        input_event: InputEvent,
        response_sender: Option<Sender<()>>,
    ) {
        if let Some(webview) = self.webview_by_id(webview_id) {
            let event_id = webview.notify_input_event(input_event);
            if let Some(response_sender) = response_sender {
                self.pending_webdriver_events
                    .borrow_mut()
                    .insert(event_id, (webview_id, response_sender));
            }
        } else {
            error!("Could not find WebView ({webview_id:?}) for WebDriver event: {input_event:?}");
        };
    }

    pub(crate) fn handle_webdriver_screenshot(
        &self,
        webview_id: WebViewId,
        rect: Option<Rect<f32, CSSPixel>>,
        result_sender: Sender<Result<RgbaImage, ScreenshotCaptureError>>,
    ) {
        if let Some(webview) = self.webview_by_id(webview_id) {
            let rect = rect.map(|rect| rect.to_box2d().into());
            webview.take_screenshot(rect, move |result| {
                if let Err(error) = result_sender.send(result) {
                    warn!("Failed to send response to TakeScreenshot: {error}");
                }
            });
        } else if let Err(error) =
            result_sender.send(Err(ScreenshotCaptureError::WebViewDoesNotExist))
        {
            error!("Failed to send response to TakeScreenshot: {error}");
        }
    }

    pub(crate) fn handle_webdriver_script_command(&self, script_command: &WebDriverScriptCommand) {
        match script_command {
            WebDriverScriptCommand::ExecuteScriptWithCallback(_webview_id, response_sender) => {
                // Give embedder a chance to interrupt the script command.
                // Webdriver only handles 1 script command at a time, so we can
                // safely set a new interrupt sender and remove the previous one here.
                self.set_script_command_interrupt_sender(Some(response_sender.clone()));
            },
            WebDriverScriptCommand::AddLoadStatusSender(webview_id, load_status_sender) => {
                self.set_load_status_sender(*webview_id, load_status_sender.clone());
            },
            WebDriverScriptCommand::RemoveLoadStatusSender(webview_id) => {
                self.remove_load_status_sender(*webview_id);
            },
            _ => {
                self.set_script_command_interrupt_sender(None);
            },
        }
    }

    pub(crate) fn handle_webdriver_load_url(
        &self,
        webview_id: WebViewId,
        url: Url,
        load_status_sender: GenericSender<WebDriverLoadStatus>,
    ) {
        let Some(webview) = self.webview_by_id(webview_id) else {
            return;
        };

        self.platform_window_for_webview(&webview)
            .dismiss_embedder_controls_for_webview(webview_id);

        info!("Loading URL in webview {}: {}", webview_id, url);
        self.set_load_status_sender(webview_id, load_status_sender);
        webview.load(url);
    }

    #[cfg(all(
        feature = "gamepad",
        not(any(target_os = "android", target_env = "ohos"))
    ))]
    pub(crate) fn handle_gamepad_events(
        &self,
        event: Event,
        gamepad_name: String,
        gamepad_index: GamepadIndex,
    ) {
        let Some(gamepad_delegate) = self.gamepad_delegate.as_ref() else {
            return;
        };
        let Some(active_webview) = self
            .focused_window()
            .and_then(|window| window.active_webview())
        else {
            return;
        };
        gamepad_delegate.handle_gamepad_events(event, gamepad_name, gamepad_index, active_webview);
    }

    /// Interrupt any ongoing WebDriver-based script evaluation.
    ///
    /// From <https://w3c.github.io/webdriver/#dfn-execute-a-function-body>:
    /// > The rules to execute a function body are as follows. The algorithm returns
    /// > an ECMAScript completion record.
    /// >
    /// > If at any point during the algorithm a user prompt appears, immediately return
    /// > Completion { Type: normal, Value: null, Target: empty }, but continue to run the
    /// >  other steps of this algorithm in parallel.
    fn interrupt_webdriver_script_evaluation(&self) {
        if let Some(sender) = &self
            .webdriver_senders
            .borrow()
            .script_evaluation_interrupt_sender
        {
            sender.send(Ok(JSValue::Null)).unwrap_or_else(|err| {
                info!(
                    "Notify dialog appear failed. Maybe the channel to webdriver is closed: {err}"
                );
            });
        }
    }
}

// A page can still speak while its window goes away, so none of these may count on a window.
impl WebViewDelegate for RunningAppState {
    fn screen_geometry(&self, webview: WebView) -> Option<servo::ScreenGeometry> {
        let window = self.maybe_window_for_webview(&webview)?;
        Some(window.platform_window().screen_geometry())
    }

    fn notify_status_text_changed(&self, webview: WebView, _status: Option<String>) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window.set_needs_update();
        }
    }

    fn notify_history_changed(&self, webview: WebView, _entries: Vec<Url>, _current: usize) {
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if self.servoshell_preferences.web_chrome {
            let history = crate::desktop::session::SavedTab::from_history(&_entries, _current);
            self.browser_data
                .borrow_mut()
                .tab_history
                .insert(webview.id(), history.map(Rc::new));
        }
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            #[cfg(not(any(target_os = "android", target_env = "ohos")))]
            if let Some(headed) = window.platform_window().as_headed_window() &&
                let Some(chrome) = headed.chrome().as_ref()
            {
                chrome.history_changed(&webview);
            }
            window.set_needs_update();
        }
    }

    fn notify_page_title_changed(&self, webview: WebView, _: Option<String>) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window.set_needs_update();
        }
    }

    fn notify_traversal_complete(&self, _webview: WebView, traversal_id: TraversalId) {
        let mut webdriver_state = self.webdriver_senders.borrow_mut();
        if let Entry::Occupied(entry) = webdriver_state.pending_traversals.entry(traversal_id) {
            let sender = entry.remove();
            let _ = sender.send(WebDriverLoadStatus::Complete);
        }
    }

    fn request_move_to(&self, webview: WebView, new_position: DeviceIntPoint) {
        // A page is one tab of the window, so the window is not its own to move.
        if self.has_tabs(&webview) {
            return;
        }
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window.platform_window().set_position(new_position);
        }
    }

    fn request_resize_to(&self, webview: WebView, requested_outer_size: DeviceIntSize) {
        if self.has_tabs(&webview) {
            return;
        }
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window
                .platform_window()
                .request_resize(&webview, requested_outer_size);
        }
    }

    fn request_authentication(
        &self,
        webview: WebView,
        authentication_request: AuthenticationRequest,
    ) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window
                .platform_window()
                .show_http_authentication_dialog(webview.id(), authentication_request);
        }
    }

    fn request_create_new(&self, parent_webview: WebView, request: CreateNewWebViewRequest) {
        let Some(window) = self.maybe_window_for_webview(&parent_webview) else {
            return;
        };

        // When WebDriver wants to open a new WebView, do this in a new window. Normally, servoshell
        // throttles WebViews that are hidden, but WebDriver expects all opened WebViews to stay
        // active. Using a separate window ensures this.
        if self.servoshell_preferences.webdriver_port.get().is_some() {
            window.queue_user_interface_command(UserInterfaceCommand::NewWindow(
                TopLevelWebViewCreationRequest::WithCreateRequest(request),
            ));
            return;
        }

        let platform_window = window.platform_window();
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(headed) = platform_window.as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref() &&
            !chrome.may_open_tab(parent_webview.id())
        {
            return;
        }
        let builder = request
            .builder(platform_window.rendering_context())
            .hidpi_scale_factor(platform_window.hidpi_scale_factor())
            .privacy(window.is_privacy())
            .delegate(parent_webview.delegate());
        #[cfg(all(
            feature = "gamepad",
            not(any(target_os = "android", target_env = "ohos"))
        ))]
        let builder = match self.gamepad_delegate() {
            Some(gamepad_delegate) => builder.gamepad_delegate(gamepad_delegate),
            None => builder,
        };
        let webview = builder.build();

        // The web chrome draws a tab opened by a page as a branch of the tab that opened it.
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        self.browser_data
            .borrow_mut()
            .openers
            .insert(webview.id(), parent_webview.id());
        window.add_webview(webview.clone());
        // A tab nobody asked for stays in the background, where it cannot interrupt.
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(headed) = platform_window.as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref() &&
            !(chrome.pressed_for_tab() &&
                window
                    .active_webview()
                    .is_some_and(|active| active.id() == parent_webview.id()))
        {
            webview.hide();
            window.set_needs_update();
            return;
        }
        window.activate_webview(webview.id());
    }

    fn notify_closed(&self, webview: WebView) {
        let webview_id = webview.id();
        self.pending_webdriver_events
            .borrow_mut()
            .retain(|_, (pending_webview_id, _)| *pending_webview_id != webview_id);
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window.close_webview(webview_id);
        }
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        self.extensions.queue(Incoming::WebViewClosed(webview_id));
    }

    fn notify_input_event_handled(
        &self,
        webview: WebView,
        id: InputEventId,
        result: InputEventResult,
    ) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window
                .platform_window()
                .notify_input_event_handled(&webview, id, result);
        }

        self.pending_webdriver_events.borrow_mut().remove(&id);
    }

    fn notify_cursor_changed(&self, webview: WebView, cursor: servo::Cursor) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window.platform_window().set_cursor(cursor);
        }
    }

    fn notify_load_status_changed(&self, webview: WebView, status: LoadStatus) {
        let Some(window) = self.maybe_window_for_webview(&webview) else {
            return;
        };
        window.set_needs_update();
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(headed) = window.platform_window().as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref()
        {
            chrome.load_status_changed(&webview, status);
        }

        if status == LoadStatus::Complete {
            if let Some(sender) = self
                .webdriver_senders
                .borrow_mut()
                .load_status_senders
                .remove(&webview.id())
            {
                let _ = sender.send(WebDriverLoadStatus::Complete);
            }
            self.maybe_request_screenshot(webview);
        }
    }

    fn request_form_resend(&self, webview: WebView, request: FormResendRequest) {
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(window) = self.maybe_window_for_webview(&webview) &&
            let Some(headed) = window.platform_window().as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref()
        {
            chrome.offer_form_resend(&webview, request);
            window.set_needs_update();
            return;
        }
        request.reload_without_form();
    }

    fn request_navigation(&self, webview: WebView, request: NavigationRequest) {
        let Some(window) = self.maybe_window_for_webview(&webview) else {
            return;
        };
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(headed) = window.platform_window().as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref()
        {
            // The engine would replace the page with an error for a mail or telephone link.
            if !crate::parser::can_open(request.url.scheme()) {
                chrome.offer_link(&webview, &request.url);
                request.deny();
                window.set_needs_update();
                return;
            }
            let opener = self
                .browser_data
                .borrow()
                .openers
                .get(&webview.id())
                .copied();
            if request.is_top_level && !chrome.page_navigates(&webview, opener, &request.url) {
                request.deny();
                return;
            }
        }
        window.set_needs_update();
        request.allow();
    }

    fn request_download(&self, webview: WebView, request: servo::DownloadRequest) {
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        {
            let Some(window) = self.maybe_window_for_webview(&webview) else {
                return;
            };
            if let Some(headed) = window.platform_window().as_headed_window() &&
                let Some(chrome) = headed.chrome().as_ref()
            {
                chrome.page_downloads(self, webview.id(), request);
                window.set_needs_update();
                return;
            }
        }
        self.servo().network_manager().download(request, |_| {});
    }

    fn notify_fullscreen_state_changed(&self, webview: WebView, fullscreen_state: bool) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window
                .platform_window()
                .set_fullscreen(webview.id(), fullscreen_state);
        }
    }

    fn show_bluetooth_device_dialog(
        &self,
        webview: WebView,
        request: BluetoothDeviceSelectionRequest,
    ) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window
                .platform_window()
                .show_bluetooth_device_dialog(webview.id(), request);
        }
    }

    fn request_permission(&self, webview: WebView, permission_request: PermissionRequest) {
        let Some(window) = self.maybe_window_for_webview(&webview) else {
            return;
        };
        if !window.is_privacy() && self.browser_data.borrow().allows_local(&permission_request) {
            permission_request.allow();
            return;
        }
        window
            .platform_window()
            .show_permission_dialog(webview.id(), permission_request);
        window.set_needs_repaint();
    }

    fn notify_new_frame_ready(&self, webview: WebView) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window.set_needs_repaint();
        }
    }

    fn show_embedder_control(&self, webview: WebView, embedder_control: EmbedderControl) {
        if self.servoshell_preferences.webdriver_port.get().is_some() &&
            !matches!(&embedder_control, EmbedderControl::WebAuthn(..))
        {
            if matches!(&embedder_control, EmbedderControl::SimpleDialog(..)) {
                self.interrupt_webdriver_script_evaluation();

                // Dialogs block the page load, so need need to notify WebDriver
                if let Some(sender) = self
                    .webdriver_senders
                    .borrow_mut()
                    .load_status_senders
                    .get(&webview.id())
                {
                    let _ = sender.send(WebDriverLoadStatus::Blocked);
                };
            }

            self.webdriver_embedder_controls
                .show_embedder_control(webview.id(), embedder_control);
            return;
        }

        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window.show_embedder_control(webview, embedder_control);
        }
    }

    fn hide_embedder_control(&self, webview: WebView, embedder_control_id: EmbedderControlId) {
        if self.servoshell_preferences.webdriver_port.get().is_some() {
            self.webdriver_embedder_controls
                .hide_embedder_control(webview.id(), embedder_control_id);
        }

        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window.hide_embedder_control(webview, embedder_control_id);
        }
    }

    fn notify_favicon_changed(&self, webview: WebView) {
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        if let Some(window) = self.maybe_window_for_webview(&webview) &&
            let Some(headed) = window.platform_window().as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref()
        {
            chrome.forget_icon(webview.id());
        }
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window.notify_favicon_changed(webview);
        }
    }

    fn notify_crashed(&self, webview: WebView, reason: String, backtrace: Option<String>) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            // The page that asked is gone.
            window
                .platform_window()
                .dismiss_embedder_controls_for_webview(webview.id());
            window
                .platform_window()
                .notify_crashed(webview, reason, backtrace);
        }
    }

    fn show_console_message(&self, webview: WebView, level: ConsoleLogLevel, message: String) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window
                .platform_window()
                .show_console_message(level, &message);
        }
    }

    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    fn user_script_message(
        &self,
        webview: WebView,
        source: servo::user_contents::UserScriptSource,
        message: String,
    ) {
        self.extensions
            .queue(Incoming::Message(webview.id(), source, message));
    }

    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    fn user_script_document_closed(
        &self,
        _webview: WebView,
        document: servo::user_contents::UserScriptDocument,
    ) {
        self.extensions.queue(Incoming::DocumentClosed(document));
    }

    fn notify_accessibility_tree_update(
        &self,
        webview: WebView,
        tree_update: accesskit::TreeUpdate,
    ) {
        if let Some(window) = self.maybe_window_for_webview(&webview) {
            window
                .platform_window()
                .notify_accessibility_tree_update(webview, tree_update);
        }
    }
}

struct ServoShellServoDelegate;
impl ServoDelegate for ServoShellServoDelegate {
    fn notify_devtools_server_started(&self, port: u16, _token: String) {
        info!("Devtools Server running on port {port}");
    }

    fn request_devtools_connection(&self, request: AllowOrDenyRequest) {
        request.allow();
    }

    fn notify_error(&self, error: ServoError) {
        error!("Saw Servo error: {error:?}!");
    }

    fn show_console_message(&self, level: ConsoleLogLevel, message: String) {
        // For messages without a WebView context, apply platform-specific behavior
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        println!("{message}");
        log::log!(level.into(), "{message}");
    }
}
