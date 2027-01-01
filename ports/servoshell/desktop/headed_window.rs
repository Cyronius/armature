/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A winit window implementation.

#![deny(clippy::panic)]
#![deny(clippy::unwrap_used)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use euclid::{Angle, Point2D, Rect, Rotation3D, Scale, Size2D, UnknownUnit, Vector3D};
use keyboard_types::ShortcutMatcher;
use log::{debug, info};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawWindowHandle};
use servo::{
    AuthenticationRequest, BluetoothDeviceSelectionRequest, Cursor, DeviceIndependentIntRect,
    DeviceIndependentPixel, DeviceIntPoint, DeviceIntRect, DeviceIntSize, DevicePixel, DevicePoint,
    EmbedderControl, EmbedderControlId, ImeEvent, InputEvent, InputEventId, InputEventResult,
    InputMethodControl, JSValue, Key, KeyState, KeyboardEvent, Modifiers,
    MouseButton as ServoMouseButton, MouseButtonAction, MouseButtonEvent, MouseLeftViewportEvent,
    MouseMoveEvent, NamedKey, OffscreenRenderingContext, PermissionRequest, RenderingContext,
    ScreenGeometry, Theme, TouchEvent, TouchEventType, TouchId, TouchPointerType,
    WebRenderDebugOption, WebView, WebViewId, WebViewPoint, WheelDelta, WheelEvent, WheelMode,
    WindowRenderingContext, convert_rect_to_css_pixel, shortcut_key,
};
use url::Url;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{
    ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{Key as LogicalKey, ModifiersState, NamedKey as WinitNamedKey};
#[cfg(target_os = "linux")]
use winit::platform::wayland::WindowAttributesExtWayland;
#[cfg(any(target_os = "linux", target_os = "windows"))]
use winit::window::Icon;
#[cfg(target_os = "macos")]
use {
    objc2_app_kit::{NSColorSpace, NSView},
    objc2_foundation::MainThreadMarker,
};

use super::geometry::{winit_position_to_euclid_point, winit_size_to_euclid_size};
use super::keyutils::{CMD_OR_ALT, keyboard_event_from_winit};
use crate::desktop::accelerated_gl_media::setup_gl_accelerated_media;
use crate::desktop::chrome::{Chrome, PageDialog};
use crate::desktop::event_loop::{AppEvent, RepaintEventLoopWaker};
use crate::desktop::file_chooser::FileChooser;
use crate::desktop::gui::Gui;
use crate::desktop::keyutils::CMD_OR_CONTROL;
use crate::desktop::passkey_flow::PasskeyFlow;
#[cfg(target_os = "windows")]
use crate::desktop::title_bar::{TitleBar, TitleBarEvent};
use crate::prefs::ServoShellPreferences;
use crate::running_app_state::{RunningAppState, UserInterfaceCommand};
use crate::window::{
    LINE_HEIGHT, LINE_WIDTH, MIN_WINDOW_INNER_SIZE, PlatformWindow, ServoShellWindow,
    ServoShellWindowId, TopLevelWebViewCreationRequest,
};

pub(crate) const INITIAL_WINDOW_TITLE: &str = "Armature";

pub struct HeadedWindow {
    /// The [`EventLoopProxy`] for this [`HeadedWindow`].
    event_loop_proxy: EventLoopProxy<AppEvent>,
    /// The egui interface that is responsible for showing the user interface elements of
    /// this headed `Window`.
    gui: RefCell<Gui>,
    chrome: RefCell<Option<Chrome>>,
    chrome_focused: Cell<bool>,
    /// Whether the system asked for the accessibility tree of this window.
    accessibility_active: Cell<bool>,
    /// Recognises the lone Alt that calls up the web chrome.
    alt_tap: super::chrome::AltTap,
    /// When the last file was dropped on the window.
    last_drop: Cell<Option<std::time::Instant>>,
    /// Whether the pointer is resting in the corner that calls up the web chrome.
    pointer_in_corner: Cell<bool>,
    hovered_webview: Cell<Option<WebViewId>>,
    /// A button went down on the web chrome, so its moves and release go there too, as in a browser.
    chrome_pressed: Cell<bool>,
    /// The colour scheme the web chrome gives pages, which overrides the system's.
    page_scheme: Cell<Option<Theme>>,
    screen_size: Size2D<u32, DeviceIndependentPixel>,
    webview_relative_mouse_point: Cell<Point2D<f32, DevicePixel>>,
    /// The inner size of the window in physical pixels which excludes OS decorations.
    /// It equals viewport size + (0, toolbar height).
    inner_size: Cell<PhysicalSize<u32>>,
    fullscreen: Cell<bool>,
    /// The tab whose page fills the screen.
    fullscreen_from_document: Cell<Option<WebViewId>>,
    browser_fullscreen: Cell<bool>,
    device_pixel_ratio_override: Option<f32>,
    xr_window_poses: RefCell<Vec<Rc<XRWindowPose>>>,
    modifiers_state: Cell<ModifiersState>,
    /// The `RenderingContext` of Servo itself. This is used to render Servo results
    /// temporarily until they can be blitted into the egui scene.
    rendering_context: Rc<OffscreenRenderingContext>,
    /// The RenderingContext that renders directly onto the Window. This is used as
    /// the target of egui rendering and also where Servo rendering results are finally
    /// blitted.
    window_rendering_context: Rc<WindowRenderingContext>,
    /// A helper that simulates touch events when the `--simulate-touch-events` flag
    /// is enabled.
    touch_event_simulator: Option<TouchEventSimulator>,
    /// Keyboard events that have been sent to Servo that have still not been handled yet.
    /// When these are handled, they will optionally be used to trigger keybindings that
    /// are overridable by web content.
    pending_keyboard_events: RefCell<HashMap<InputEventId, KeyboardEvent>>,
    /// The title bar that the interface draws in place of the one of Windows.
    #[cfg(target_os = "windows")]
    title_bar: Option<Rc<TitleBar>>,
    // Keep this as the last field of the struct to ensure that the rendering context is
    // dropped first.
    // (https://github.com/servo/servo/issues/36711)
    winit_window: winit::window::Window,
    /// The last title set on this window. We need to store this value here, as `winit::Window::title`
    /// is not supported very many platforms.
    last_title: RefCell<String>,
    /// The system file choosers open for pages.
    file_choosers: RefCell<HashMap<WebViewId, Vec<FileChooser>>>,
    /// The [`EmbedderControlId`] of the currently showing [`InputMethod`] interfaces,
    /// if one is showing.
    visible_input_method: Cell<Option<EmbedderControlId>>,
    /// The position of the mouse cursor after the most recent `MouseMove` event.
    last_mouse_position: Cell<Option<Point2D<f32, DeviceIndependentPixel>>>,
}

/// Where the element with the keyboard is, inside the part of the page that shows.
const FOCUS_POINT: &str = r#"(() => {
    const element = document.activeElement, own = element && element !== document.body && element !== document.documentElement;
    if (own) element.scrollIntoView({block: "nearest", behavior: "instant"});
    const box = own ? element.getClientRects()[0] || element.getBoundingClientRect() : {left: 0, top: 0, width: 24, height: 24};
    const inside = (value, end) => Math.max(1, Math.min(value, end - 1));
    return [inside(box.left + Math.min(12, box.width / 2), innerWidth), inside(box.top + box.height / 2, innerHeight)];
})()"#;

/// Open the page's context menu for the keyboard, as a right click on the focused element does.
pub(super) fn open_page_menu(webview: &WebView) {
    let view = webview.clone();
    webview.evaluate_javascript(FOCUS_POINT, move |result| {
        let Ok(JSValue::Array(point)) = result else {
            return;
        };
        let [JSValue::Number(x), JSValue::Number(y)] = point[..] else {
            return;
        };
        for action in [MouseButtonAction::Down, MouseButtonAction::Up] {
            view.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                action,
                ServoMouseButton::Secondary,
                WebViewPoint::Page(Point2D::new(x as f32, y as f32)),
            )));
        }
    });
}

impl HeadedWindow {
    /// Take the window off the screen at once, because its pages can need some time to close.
    pub(crate) fn hide(&self) {
        self.winit_window.set_visible(false);
    }

    #[servo::servo_tracing::instrument(level = "debug", name = "HeadedWindow::new", skip_all)]
    pub(crate) fn new(
        servoshell_preferences: &ServoShellPreferences,
        event_loop: &ActiveEventLoop,
        event_loop_proxy: EventLoopProxy<AppEvent>,
    ) -> Rc<Self> {
        let no_native_titlebar =
            servoshell_preferences.no_native_titlebar && !servoshell_preferences.web_chrome;
        let inner_size = servoshell_preferences.initial_window_size;
        let min_height = MIN_WINDOW_INNER_SIZE.height;
        let window_attr = winit::window::Window::default_attributes()
            .with_title(INITIAL_WINDOW_TITLE.to_string())
            .with_decorations(!no_native_titlebar)
            .with_transparent(no_native_titlebar)
            .with_inner_size(LogicalSize::new(inner_size.width, inner_size.height))
            .with_min_inner_size(LogicalSize::new(MIN_WINDOW_INNER_SIZE.width, min_height))
            // Must be invisible at startup; accesskit_winit setup needs to
            // happen before the window is shown for the first time.
            .with_visible(false);

        // Set a name so it can be pinned to taskbars in Linux.
        #[cfg(target_os = "linux")]
        let window_attr = window_attr.with_name("org.armature.Browser", "Armature");

        #[allow(deprecated)]
        let winit_window = event_loop
            .create_window(window_attr)
            .expect("Failed to create window.");

        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::{IconExtWindows, WindowExtWindows};
            // The program file holds a sharp picture for each of these sizes.
            let icon = |points: f64| {
                let side = (points * winit_window.scale_factor()).round() as u32;
                Icon::from_resource(1, Some(winit::dpi::PhysicalSize::new(side, side))).ok()
            };
            winit_window.set_window_icon(icon(16.));
            winit_window.set_taskbar_icon(icon(32.));
        }
        #[cfg(target_os = "linux")]
        {
            let icon_bytes = include_bytes!("../../../resources/armature_64.png");
            winit_window.set_window_icon(Some(load_icon(icon_bytes)));
        }

        let window_handle = winit_window
            .window_handle()
            .expect("winit window did not have a window handle");
        HeadedWindow::force_srgb_color_space(window_handle.as_raw());

        #[cfg(target_os = "windows")]
        let title_bar = match window_handle.as_raw() {
            RawWindowHandle::Win32(handle) if servoshell_preferences.web_chrome => TitleBar::new(
                handle.hwnd.get(),
                u64::from(winit_window.id()).into(),
                event_loop_proxy.clone(),
                servoshell_preferences.device_pixel_ratio_override,
            ),
            _ => None,
        };

        let monitor = winit_window
            .current_monitor()
            .or_else(|| winit_window.available_monitors().nth(0))
            .expect("No monitor detected");

        let (screen_size, screen_scale) = servoshell_preferences.screen_size_override.map_or_else(
            || (monitor.size(), winit_window.scale_factor()),
            |size| (PhysicalSize::new(size.width, size.height), 1.0),
        );
        let screen_scale: Scale<f64, DeviceIndependentPixel, DevicePixel> =
            Scale::new(screen_scale);
        let screen_size = (winit_size_to_euclid_size(screen_size).to_f64() / screen_scale).to_u32();
        let inner_size = winit_window.inner_size();

        let display_handle = event_loop
            .display_handle()
            .expect("could not get display handle from window");
        let window_handle = winit_window
            .window_handle()
            .expect("could not get window handle from window");
        let window_rendering_context = Rc::new(
            WindowRenderingContext::new(display_handle, window_handle, inner_size)
                .expect("Could not create RenderingContext for Window"),
        );

        // Setup for GL accelerated media handling. This is only active on certain Linux platforms
        // and Windows.
        {
            let details = window_rendering_context.surfman_details();
            setup_gl_accelerated_media(details.0, details.1);
        }

        // Make sure the gl context is made current.
        window_rendering_context
            .make_current()
            .expect("Could not make window RenderingContext current");
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        stop_swap_from_waiting();

        let rendering_context = Rc::new(window_rendering_context.offscreen_context(inner_size));
        let gui = RefCell::new(Gui::new(
            &winit_window,
            event_loop,
            event_loop_proxy.clone(),
            rendering_context.clone(),
        ));

        debug!("Created window {:?}", winit_window.id());
        Rc::new(HeadedWindow {
            event_loop_proxy,
            gui,
            chrome: RefCell::new(None),
            chrome_focused: Cell::new(false),
            accessibility_active: Cell::new(false),
            alt_tap: Default::default(),
            last_drop: Cell::default(),
            pointer_in_corner: Cell::new(false),
            hovered_webview: Cell::new(None),
            chrome_pressed: Cell::new(false),
            page_scheme: Cell::new(None),
            #[cfg(target_os = "windows")]
            title_bar,
            winit_window,
            webview_relative_mouse_point: Cell::new(Point2D::zero()),
            fullscreen: Cell::new(false),
            fullscreen_from_document: Cell::new(None),
            browser_fullscreen: Cell::new(false),
            inner_size: Cell::new(inner_size),
            screen_size,
            device_pixel_ratio_override: servoshell_preferences.device_pixel_ratio_override,
            xr_window_poses: RefCell::new(vec![]),
            modifiers_state: Cell::new(ModifiersState::empty()),
            window_rendering_context,
            touch_event_simulator: servoshell_preferences
                .simulate_touch_events
                .then(Default::default),
            pending_keyboard_events: Default::default(),
            rendering_context,
            last_title: RefCell::new(String::from(INITIAL_WINDOW_TITLE)),
            file_choosers: Default::default(),
            visible_input_method: Default::default(),
            last_mouse_position: Default::default(),
        })
    }

    pub(crate) fn create_chrome(&self, state: &RunningAppState, window: &Rc<ServoShellWindow>) {
        self.window_rendering_context
            .make_current()
            .expect("Could not make window RenderingContext current");
        // The interface starts with nothing to show. Its view is resized to fit each surface it
        // asks for, so the first size only has to be something it can lay out in.
        let scale = self.hidpi_scale_factor().get();
        let size = PhysicalSize::new((640.0 * scale).ceil() as u32, (480.0 * scale).ceil() as u32);
        let context = Rc::new(self.window_rendering_context.offscreen_context(size));
        let chrome = Chrome::new(state, window, context, self.event_loop_proxy.clone());
        chrome.view.set_focused(false);
        chrome
            .view
            .set_accessibility_active(self.accessibility_active.get());
        self.chrome.replace(Some(chrome));
    }

    /// Give every page this colour scheme, or with `None` the system's again.
    pub(crate) fn set_page_scheme(&self, window: &ServoShellWindow, scheme: Option<Theme>) {
        if self.page_scheme.replace(scheme) == scheme {
            return;
        }
        let theme = self.theme();
        for (_, webview) in window.webviews() {
            webview.notify_theme_change(theme);
        }
    }

    pub(crate) fn chrome(&self) -> std::cell::Ref<'_, Option<Chrome>> {
        self.chrome.borrow()
    }

    pub(crate) fn tick_chrome(&self, window: &Rc<ServoShellWindow>, state: &Rc<RunningAppState>) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.tick(window, state);
            // Nothing can be answered or left while a page without its tab fills the screen.
            let active = window.active_webview().map(|view| view.id());
            if let Some(page) = self.fullscreen_from_document.get() &&
                (active != Some(page) || chrome.asks(page))
            {
                self.leave_page_fullscreen(window);
            }
            if self.is_chrome_hidden() {
                self.focus_chrome(window, false);
            } else if self.page_has_dialog(window) {
                self.focus_chrome(window, true);
            }
            chrome
                .view
                .set_focused(self.chrome_has_focus() && self.winit_window.has_focus());
        }
    }

    pub(super) fn chrome_cursor_changed(&self, view: WebViewId, cursor: Cursor) {
        if self.hovered_webview.get() == Some(view) {
            self.set_cursor(cursor);
        }
    }

    fn visible_chrome_view(&self) -> Option<WebView> {
        if self.is_chrome_hidden() {
            return None;
        }
        self.chrome
            .borrow()
            .as_ref()
            .map(|chrome| chrome.view.clone())
    }

    /// The theme of the system, without the one that the interface chose for pages.
    pub(crate) fn system_is_dark(&self) -> bool {
        self.winit_window.theme() == Some(winit::window::Theme::Dark)
    }

    /// Whether the interface has not said yet which space it takes. The page would jump then.
    pub(crate) fn interface_awaited(&self) -> bool {
        !self.is_chrome_hidden() &&
            self.chrome
                .borrow()
                .as_ref()
                .is_some_and(|chrome| chrome.is_awaited())
    }

    /// Whether the active tab has a dialog open in the interface, which holds back input to its page.
    fn page_held(&self, window: &ServoShellWindow) -> bool {
        if self.interface_awaited() {
            return true;
        }
        window.active_webview().is_some_and(|view| {
            self.chrome
                .borrow()
                .as_ref()
                .is_some_and(|chrome| chrome.has_modal_dialog(view.id()))
        })
    }

    fn can_step(&self, view: &WebView, back: bool) -> bool {
        match self.chrome.borrow().as_ref() {
            Some(chrome) => chrome.can_step(view, back),
            None if back => view.can_go_back(),
            None => view.can_go_forward(),
        }
    }

    /// Whether the interface shows something for the active tab that needs the keyboard.
    fn page_has_dialog(&self, window: &ServoShellWindow) -> bool {
        window.active_webview().is_some_and(|view| {
            self.chrome
                .borrow()
                .as_ref()
                .is_some_and(|chrome| chrome.has_dialog(view.id()))
        })
    }

    fn focused_webview(&self, window: &ServoShellWindow) -> Option<WebView> {
        if self.chrome_focused.get() &&
            let Some(chrome) = self.visible_chrome_view()
        {
            return Some(chrome);
        }
        window.active_webview()
    }

    fn open_chrome_panel(&self, panel: &str) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.open_panel(panel);
        }
    }

    fn hold_close(&self, window: &ServoShellWindow, quit: bool) -> bool {
        let chrome = self.chrome.borrow();
        let held = chrome
            .as_ref()
            .is_some_and(|chrome| chrome.hold_close(quit));
        drop(chrome);
        if held {
            // The question must be in view, also over a video or in a window that was put away.
            self.leave_page_fullscreen(window);
            self.winit_window.set_minimized(false);
            self.winit_window.focus_window();
        }
        held
    }

    /// Whether Escape stops the page on its way, which it does only when nothing else is open.
    fn waits_for_page(&self, view: WebViewId) -> bool {
        let chrome = self.chrome.borrow();
        !self.chrome_focused.get() &&
            !self.is_fullscreen_from_document() &&
            chrome
                .as_ref()
                .is_some_and(|chrome| chrome.is_waiting(view))
    }

    /// `background` tells that a tab this press opens stays behind the page.
    fn note_page_press(&self, page: WebViewId, background: bool) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.press_opens_behind.set(background);
            chrome.note_press(page);
        }
    }

    /// The person pressed something in a page. `background` is as for `note_page_press`.
    fn use_page(&self, webview: &WebView, background: bool) {
        // A press on the page puts away whatever the web chrome had open.
        self.chrome_event("dismiss");
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            let now = std::time::Instant::now();
            chrome.last_use.set(Some((webview.id(), now)));
        }
        self.note_page_press(webview.id(), background);
    }

    /// Switch tabs in the order the interface draws them, or in the window's own order without it.
    fn go_to_tab(
        &self,
        window: &ServoShellWindow,
        name: &str,
        index_of: impl Fn(usize, usize) -> usize,
    ) {
        if self.chrome.borrow().is_some() {
            self.open_chrome_panel(name);
        } else if let Some(index) = window.get_active_webview_index() {
            window.activate_webview_by_index(index_of(index, window.webviews().len()));
        }
    }

    pub(crate) fn chrome_has_focus(&self) -> bool {
        self.chrome_focused.get() && !self.is_chrome_hidden()
    }

    pub(super) fn focus_chrome(&self, window: &ServoShellWindow, focused: bool) {
        if self.chrome_focused.replace(focused) == focused {
            return;
        }
        if let Some(chrome) = self.visible_chrome_view() {
            chrome.set_focused(focused && self.winit_window.has_focus());
        }
        // A page closes its `<select>` list when it loses focus, so its popups leave focus alone.
        let popup = window.active_webview().is_some_and(|view| {
            self.chrome
                .borrow()
                .as_ref()
                .is_some_and(|chrome| chrome.has_popup(view.id()))
        });
        if !popup {
            window
                .webview_collection
                .borrow_mut()
                .set_focused(!focused && self.winit_window.has_focus());
        }
    }

    pub(crate) fn bring_forward(&self) {
        self.winit_window.set_minimized(false);
        self.winit_window.focus_window();
    }

    fn reload(&self, view: &WebView) {
        match self.chrome.borrow().as_ref() {
            Some(chrome) => chrome.reload(view),
            None => view.reload(),
        }
    }

    pub(crate) fn focus_new_tab_address(&self, window: &ServoShellWindow) {
        // The interface cannot take the keyboard while a page fills the screen.
        self.leave_page_fullscreen(window);
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            self.focus_chrome(window, true);
            chrome
                .address_focus_pending
                .set(Some(super::chrome::now_millis()));
        }
    }

    fn view_offset(&self, view: WebViewId) -> euclid::Vector2D<f32, DeviceIndependentPixel> {
        if self
            .chrome
            .borrow()
            .as_ref()
            .is_some_and(|chrome| chrome.view.id() == view)
        {
            self.gui.borrow().chrome_origin()
        } else {
            self.gui.borrow().page_origin()
        }
    }

    fn chrome_contains(&self, point: Point2D<f32, DeviceIndependentPixel>) -> bool {
        self.gui.borrow().chrome_contains(point)
    }

    fn chrome_event(&self, name: &str) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.event(name);
        }
    }

    /// Whether the interface draws the title bar of this window.
    pub(crate) fn has_own_title_bar(&self) -> bool {
        #[cfg(target_os = "windows")]
        return self.title_bar.is_some();
        #[cfg(not(target_os = "windows"))]
        false
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn place_title_bar(&self, request: &serde_json::Value) {
        if let Some(title_bar) = &self.title_bar {
            title_bar.place(request);
            self.tell_window_state();
        }
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn give_title_bar_back(&self) {
        if let Some(title_bar) = &self.title_bar {
            title_bar.give_back();
        }
    }

    /// Minimize, maximize or close the window for a press on a button of the interface.
    #[cfg(target_os = "windows")]
    pub(crate) fn act_on_window(&self, action: &str) {
        if action == "maximize" && self.browser_fullscreen.get() {
            self.toggle_browser_fullscreen();
        } else if let Some(title_bar) = &self.title_bar {
            title_bar.act(action);
        }
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn handle_title_bar_event(&self, event: TitleBarEvent) {
        match event {
            TitleBarEvent::Changed => self.tell_window_state(),
            TitleBarEvent::Press => {
                self.alt_tap.cancel();
                self.chrome_event("titlePress");
            },
            TitleBarEvent::MiddleClick => self.chrome_event("titleMiddle"),
        }
    }

    #[cfg(target_os = "windows")]
    fn tell_window_state(&self) {
        if let Some(title_bar) = &self.title_bar &&
            let Some(chrome) = self.chrome.borrow().as_ref()
        {
            let mut state = title_bar.describe();
            if self.browser_fullscreen.get() {
                state["maximized"] = true.into();
            }
            chrome.window_state(&state);
        }
    }

    /// The web chrome draws nothing at rest. A lone tap of Alt, or the pointer resting in the
    /// top-left corner of the window, asks it to show itself.
    fn track_chrome_summons(&self, window: &ServoShellWindow, event: &WindowEvent) {
        if self.chrome.borrow().is_none() || self.is_chrome_hidden() {
            return;
        }
        match event {
            WindowEvent::KeyboardInput { event: key, .. } => {
                let modifiers = self.modifiers_state.get();
                let other_modifiers =
                    modifiers.control_key() || modifiers.shift_key() || modifiers.super_key();
                let is_alt = matches!(key.logical_key, LogicalKey::Named(WinitNamedKey::Alt));
                let pressed = key.state == ElementState::Pressed;
                if self
                    .alt_tap
                    .key(is_alt, pressed, key.repeat, other_modifiers)
                {
                    self.focus_chrome(window, true);
                    self.chrome_event("summon");
                }
            },
            WindowEvent::MouseInput { .. } |
            WindowEvent::MouseWheel { .. } |
            WindowEvent::Focused(false) => self.alt_tap.cancel(),
            WindowEvent::CursorMoved { .. } => {
                let Some(point) = self.last_mouse_position.get() else {
                    return;
                };
                let within = |distance: f32| {
                    point.x >= 0.0 && point.y >= 0.0 && point.x < distance && point.y < distance
                };
                if within(super::chrome::CORNER) {
                    if !self.pointer_in_corner.replace(true) {
                        self.chrome_event("corner");
                    }
                } else if !within(super::chrome::CORNER_LEAVE) &&
                    self.pointer_in_corner.replace(false)
                {
                    self.chrome_event("cornerLeave");
                }
            },
            WindowEvent::CursorLeft { .. } => {
                if self.pointer_in_corner.replace(false) {
                    self.chrome_event("cornerLeave");
                }
            },
            _ => {},
        }
    }

    /// While the web chrome drags something, such as the edge of its drawer, the pointer leaves
    /// its view. It is told where the pointer is until the button comes up, and the page is not.
    /// Returns true when the event has been dealt with.
    fn forward_captured_pointer(&self, event: &WindowEvent) -> bool {
        let chrome = self.chrome.borrow();
        let Some(chrome) = chrome.as_ref().filter(|chrome| chrome.capture.get()) else {
            return false;
        };
        let point = self.last_mouse_position.get().unwrap_or_default();
        match event {
            WindowEvent::CursorMoved { .. } => {
                chrome.pointer("pointer", point.x, point.y);
                true
            },
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            } |
            WindowEvent::CursorLeft { .. } |
            WindowEvent::Focused(false) => {
                chrome.capture.set(false);
                chrome.pointer("pointerUp", point.x, point.y);
                // The interface saw none of the moves, so it still thinks the pointer is on it.
                if !self.chrome_contains(point) {
                    chrome
                        .view
                        .notify_input_event(InputEvent::MouseLeftViewport(
                            MouseLeftViewportEvent::default(),
                        ));
                    self.hovered_webview.set(None);
                }
                false
            },
            _ => false,
        }
    }

    pub(crate) fn winit_window(&self) -> &winit::window::Window {
        &self.winit_window
    }

    fn handle_keyboard_input(
        &self,
        state: Rc<RunningAppState>,
        window: &Rc<ServoShellWindow>,
        winit_event: KeyEvent,
    ) {
        // First, handle servoshell key bindings that are not overridable by, or visible to, the page.
        let keyboard_event = keyboard_event_from_winit(&winit_event, self.modifiers_state.get());
        let old_tab = window.active_webview().map(|view| view.id());
        if self.handle_intercepted_key_bindings(state, window, &keyboard_event) {
            if self.chrome_has_focus() && old_tab != window.active_webview().map(|view| view.id()) {
                self.focus_chrome(window, false);
            }
            return;
        }

        let Some(webview) = self.focused_webview(window) else {
            return;
        };

        for xr_window_pose in self.xr_window_poses.borrow().iter() {
            xr_window_pose.handle_xr_rotation(&winit_event, self.modifiers_state.get());
            xr_window_pose.handle_xr_translation(&keyboard_event);
        }

        let id = webview.notify_input_event(InputEvent::Keyboard(keyboard_event.clone()));
        if window
            .active_webview()
            .is_some_and(|page| page.id() == webview.id())
        {
            if let Some(chrome) = self.chrome.borrow().as_ref() &&
                keyboard_event.event.key != Key::Named(NamedKey::Escape)
            {
                chrome
                    .last_use
                    .set(Some((webview.id(), std::time::Instant::now())));
            }
            if keyboard_event.event.key == Key::Named(NamedKey::Enter) ||
                (keyboard_event.event.key == Key::Character(" ".into()) &&
                    !keyboard_event.event.repeat)
            {
                self.note_page_press(webview.id(), false);
            }
            self.pending_keyboard_events
                .borrow_mut()
                .insert(id, keyboard_event);
        }
        self.expect_answer(&webview, id);
    }

    fn zoom(&self, webview: &WebView, step: Option<f32>) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.change_zoom(webview.id(), step);
        } else {
            webview.set_page_zoom(step.map_or(1.0, |step| webview.page_zoom() + step));
        }
    }

    fn expect_answer(&self, webview: &WebView, id: InputEventId) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.expect_answer(webview, Some(id));
        }
    }

    /// Helper function to handle a click
    fn handle_mouse_button_event(
        &self,
        webview: &WebView,
        button: MouseButton,
        action: ElementState,
    ) {
        // `point` can be outside viewport, such as at toolbar with negative y-coordinate.
        let point = self.webview_relative_mouse_point.get();
        let webview_rect: Rect<_, _> = webview.size().into();
        if !webview_rect.contains(point) {
            return;
        }

        if self
            .touch_event_simulator
            .as_ref()
            .is_some_and(|touch_event_simulator| {
                touch_event_simulator
                    .maybe_consume_move_button_event(webview, button, action, point)
            })
        {
            return;
        }

        let mouse_button = match &button {
            MouseButton::Left => ServoMouseButton::Primary,
            MouseButton::Right => ServoMouseButton::Secondary,
            MouseButton::Middle => ServoMouseButton::Auxiliary,
            MouseButton::Back => ServoMouseButton::Back,
            MouseButton::Forward => ServoMouseButton::Forward,
            MouseButton::Other(value) => ServoMouseButton::Other(*value),
        };

        let action = match action {
            ElementState::Pressed => MouseButtonAction::Down,
            ElementState::Released => MouseButtonAction::Up,
        };

        let id = webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
            action,
            mouse_button,
            point.into(),
        )));
        self.expect_answer(webview, id);
    }

    /// Helper function to handle mouse move events.
    fn handle_mouse_move_event(&self, webview: &WebView, position: PhysicalPosition<f64>) {
        let mut point = winit_position_to_euclid_point(position).to_f32();
        point -= self.view_offset(webview.id()) * self.hidpi_scale_factor();

        let previous_point = self.webview_relative_mouse_point.get();
        self.webview_relative_mouse_point.set(point);

        let webview_rect: Rect<_, _> = webview.size().into();
        if !webview_rect.contains(point) {
            if webview_rect.contains(previous_point) {
                webview.notify_input_event(InputEvent::MouseLeftViewport(
                    MouseLeftViewportEvent::default(),
                ));
            }
            return;
        }

        if self
            .touch_event_simulator
            .as_ref()
            .is_some_and(|touch_event_simulator| {
                touch_event_simulator.maybe_consume_mouse_move_event(webview, point)
            })
        {
            return;
        }

        webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(point.into())));
    }

    /// Handle key events before sending them to Servo.
    fn handle_intercepted_key_bindings(
        &self,
        state: Rc<RunningAppState>,
        window: &Rc<ServoShellWindow>,
        key_event: &KeyboardEvent,
    ) -> bool {
        let Some(active_webview) = window.active_webview() else {
            return false;
        };

        // A key that is held down must not close or open one tab after the other.
        let shortcut = shortcut_key(&key_event.event);
        let is_switch = match &shortcut {
            Key::Character(key) => {
                key_event.event.modifiers.contains(CMD_OR_CONTROL) &&
                    matches!(key.to_lowercase().as_str(), "w" | "t" | "n" | "p" | "q")
            },
            Key::Named(NamedKey::F11) => true,
            _ => false,
        };
        if key_event.event.repeat && is_switch {
            return true;
        }

        // The home page and Settings show no zoom, so the keys must not change it unseen.
        let zooms = self.chrome_has_focus() &&
            active_webview
                .url()
                .is_none_or(|url| !url.as_str().starts_with("servo:newtab"));
        let mut handled = true;
        ShortcutMatcher::new(key_event.event.state, shortcut, key_event.event.modifiers)
            .shortcut(CMD_OR_CONTROL, 'W', || {
                if window.webviews().len() > 1 || !self.hold_close(window, false) {
                    window.close_tab(active_webview.id());
                }
            })
            .optional_shortcut(
                self.chrome.borrow().is_some(),
                Modifiers::empty(),
                Key::Named(NamedKey::F11),
                || {
                    if self.is_fullscreen_from_document() {
                        self.leave_page_fullscreen(window);
                    } else {
                        self.toggle_browser_fullscreen();
                    }
                },
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                CMD_OR_CONTROL,
                'F',
                || {
                    self.focus_chrome(window, true);
                    if let Some(chrome) = self.chrome.borrow().as_ref() {
                        chrome.open_panel("find");
                    }
                },
            )
            .optional_shortcut(
                self.chrome.borrow().is_some(),
                CMD_OR_CONTROL | Modifiers::SHIFT,
                'T',
                || {
                    if let Some(chrome) = self.chrome.borrow().as_ref() {
                        chrome.reopen_tab(window, &state);
                    }
                },
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some() && self.chrome_has_focus(),
                CMD_OR_CONTROL | Modifiers::SHIFT,
                'B',
                || {
                    if let Some(chrome) = self.chrome.borrow().as_ref() {
                        chrome.open_panel("bookmarksBar");
                    }
                },
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some() && self.chrome_has_focus(),
                CMD_OR_CONTROL,
                'B',
                || {
                    if let Some(chrome) = self.chrome.borrow().as_ref() {
                        chrome.open_panel("bookmarks");
                    }
                },
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some() && self.chrome_has_focus(),
                CMD_OR_CONTROL,
                'H',
                || {
                    if let Some(chrome) = self.chrome.borrow().as_ref() {
                        chrome.open_panel("history");
                    }
                },
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                CMD_OR_CONTROL | Modifiers::SHIFT,
                'A',
                || {
                    self.focus_chrome(window, true);
                    if let Some(chrome) = self.chrome.borrow().as_ref() {
                        chrome.open_panel("switcher");
                    }
                },
            )
            .shortcut(Modifiers::CONTROL, Key::Named(NamedKey::F9), || {
                active_webview.capture_webrender();
            })
            .shortcut(Modifiers::CONTROL, Key::Named(NamedKey::F10), || {
                active_webview.toggle_webrender_debugging(WebRenderDebugOption::RenderTargetDebug);
            })
            .shortcut(Modifiers::CONTROL, Key::Named(NamedKey::F11), || {
                active_webview.toggle_webrender_debugging(WebRenderDebugOption::TextureCacheDebug);
            })
            .shortcut(Modifiers::CONTROL, Key::Named(NamedKey::F12), || {
                active_webview.toggle_webrender_debugging(WebRenderDebugOption::Profiler);
            })
            .shortcut(CMD_OR_ALT, Key::Named(NamedKey::ArrowRight), || {
                if !self.can_step(&active_webview, false) {
                    return;
                }
                self.dismiss_embedder_controls_for_webview(active_webview.id());
                window.queue_user_interface_command(UserInterfaceCommand::Forward);
            })
            .optional_shortcut(
                cfg!(not(target_os = "windows")),
                CMD_OR_CONTROL,
                ']',
                || {
                    active_webview.go_forward(1);
                },
            )
            .shortcut(CMD_OR_ALT, Key::Named(NamedKey::ArrowLeft), || {
                if !self.can_step(&active_webview, true) {
                    return;
                }
                self.dismiss_embedder_controls_for_webview(active_webview.id());
                window.queue_user_interface_command(UserInterfaceCommand::Back);
            })
            .optional_shortcut(
                self.waits_for_page(active_webview.id()),
                Modifiers::empty(),
                Key::Named(NamedKey::Escape),
                || {
                    if let Some(chrome) = self.chrome.borrow().as_ref() {
                        chrome.stop(&active_webview);
                    }
                    window.set_needs_update();
                },
            )
            .optional_shortcut(
                cfg!(not(target_os = "windows")),
                CMD_OR_CONTROL,
                '[',
                || {
                    active_webview.go_back(1);
                },
            )
            .optional_shortcut(
                self.is_fullscreen_from_document(),
                Modifiers::empty(),
                Key::Named(NamedKey::Escape),
                || self.leave_page_fullscreen(window),
            )
            // Select the first 8 tabs via shortcuts
            .shortcut(CMD_OR_CONTROL, '1', || {
                self.go_to_tab(window, "tab1", |_, _| 0)
            })
            .shortcut(CMD_OR_CONTROL, '2', || {
                self.go_to_tab(window, "tab2", |_, _| 1)
            })
            .shortcut(CMD_OR_CONTROL, '3', || {
                self.go_to_tab(window, "tab3", |_, _| 2)
            })
            .shortcut(CMD_OR_CONTROL, '4', || {
                self.go_to_tab(window, "tab4", |_, _| 3)
            })
            .shortcut(CMD_OR_CONTROL, '5', || {
                self.go_to_tab(window, "tab5", |_, _| 4)
            })
            .shortcut(CMD_OR_CONTROL, '6', || {
                self.go_to_tab(window, "tab6", |_, _| 5)
            })
            .shortcut(CMD_OR_CONTROL, '7', || {
                self.go_to_tab(window, "tab7", |_, _| 6)
            })
            .shortcut(CMD_OR_CONTROL, '8', || {
                self.go_to_tab(window, "tab8", |_, _| 7)
            })
            // Cmd/Ctrl 9 is a bit different in that it focuses the last tab instead of the 9th
            .shortcut(CMD_OR_CONTROL, '9', || {
                self.go_to_tab(window, "tabLast", |_, len| len - 1)
            })
            .shortcut(Modifiers::CONTROL, Key::Named(NamedKey::PageDown), || {
                self.go_to_tab(window, "tabNext", |index, len| (index + 1) % len)
            })
            .shortcut(Modifiers::CONTROL, Key::Named(NamedKey::PageUp), || {
                self.go_to_tab(window, "tabPrevious", |index, len| (index + len - 1) % len)
            })
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                Modifiers::CONTROL | Modifiers::SHIFT,
                Key::Named(NamedKey::PageDown),
                || self.open_chrome_panel("moveTabForward"),
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                Modifiers::CONTROL | Modifiers::SHIFT,
                Key::Named(NamedKey::PageUp),
                || self.open_chrome_panel("moveTabBack"),
            )
            .shortcut(Modifiers::CONTROL, Key::Named(NamedKey::Tab), || {
                self.go_to_tab(window, "tabNext", |index, len| (index + 1) % len)
            })
            .shortcut(
                Modifiers::CONTROL | Modifiers::SHIFT,
                Key::Named(NamedKey::Tab),
                || self.go_to_tab(window, "tabPrevious", |index, len| (index + len - 1) % len),
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                Modifiers::empty(),
                Key::Named(NamedKey::F6),
                || {
                    if self.chrome_has_focus() && !self.page_has_dialog(window) {
                        self.open_chrome_panel("leave");
                        self.focus_chrome(window, false);
                    } else {
                        self.focus_chrome(window, true);
                        self.open_chrome_panel("enter");
                    }
                },
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                CMD_OR_CONTROL,
                'N',
                || {
                    let url = Url::parse("servo:newtab").expect("valid new tab URL");
                    window.queue_user_interface_command(UserInterfaceCommand::NewWindow(
                        TopLevelWebViewCreationRequest::WithUrl(url),
                    ));
                },
            )
            .shortcut(CMD_OR_CONTROL, 'T', || {
                window.queue_user_interface_command(UserInterfaceCommand::NewWebViewBeside);
            })
            .optional_shortcut(
                self.chrome.borrow().is_some(),
                CMD_OR_CONTROL | Modifiers::SHIFT,
                'P',
                || {
                    window.queue_user_interface_command(UserInterfaceCommand::NewPrivacyWindow);
                },
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                CMD_OR_CONTROL,
                'L',
                || {
                    self.focus_chrome(window, true);
                    if let Some(chrome) = self.chrome.borrow().as_ref() {
                        chrome.focus_address(super::chrome::now_millis());
                    }
                },
            )
            .optional_shortcut(
                self.chrome.borrow().is_some(),
                CMD_OR_CONTROL | Modifiers::SHIFT,
                'W',
                || {
                    if !self.hold_close(window, false) {
                        window.schedule_close();
                    }
                },
            )
            .optional_shortcut(self.chrome_has_focus(), CMD_OR_CONTROL, 'R', || {
                self.reload(&active_webview)
            })
            .optional_shortcut(
                self.chrome_has_focus(),
                Modifiers::empty(),
                Key::Named(NamedKey::F5),
                || self.reload(&active_webview),
            )
            // The page is asked first about these keys, but only while it has the keyboard.
            .optional_shortcut(zooms, CMD_OR_CONTROL, '=', || {
                self.zoom(&active_webview, Some(0.1));
            })
            .optional_shortcut(zooms, CMD_OR_CONTROL, '+', || {
                self.zoom(&active_webview, Some(0.1));
            })
            // Many keyboards have the plus sign on a key that needs Shift.
            .optional_shortcut(zooms, CMD_OR_CONTROL | Modifiers::SHIFT, '+', || {
                self.zoom(&active_webview, Some(0.1));
            })
            .optional_shortcut(zooms, CMD_OR_CONTROL, '-', || {
                self.zoom(&active_webview, Some(-0.1));
            })
            .optional_shortcut(zooms, CMD_OR_CONTROL, '0', || {
                self.zoom(&active_webview, None);
            })
            .optional_shortcut(
                self.chrome_has_focus() && !key_event.event.repeat,
                CMD_OR_CONTROL,
                'D',
                || {
                    self.open_chrome_panel("bookmark");
                },
            )
            .optional_shortcut(
                self.chrome_has_focus(),
                Modifiers::empty(),
                Key::Named(NamedKey::F3),
                || self.open_chrome_panel("findNext"),
            )
            .optional_shortcut(
                self.chrome_has_focus(),
                Modifiers::SHIFT,
                Key::Named(NamedKey::F3),
                || self.open_chrome_panel("findPrevious"),
            )
            .optional_shortcut(self.chrome_has_focus(), CMD_OR_CONTROL, 'G', || {
                self.open_chrome_panel("findNext");
            })
            .optional_shortcut(
                self.chrome_has_focus(),
                CMD_OR_CONTROL | Modifiers::SHIFT,
                'G',
                || self.open_chrome_panel("findPrevious"),
            )
            .optional_shortcut(self.chrome_has_focus(), CMD_OR_CONTROL, 'J', || {
                self.open_chrome_panel("downloads");
            })
            .shortcut(CMD_OR_CONTROL, 'Q', || {
                let held = || {
                    state.windows().iter().any(|window| {
                        let platform = window.platform_window();
                        platform
                            .as_headed_window()
                            .is_some_and(|headed| headed.hold_close(window, true))
                    })
                };
                // The window with the keyboard asks first, for all windows that share its downloads.
                if !self.hold_close(window, true) && !held() {
                    state.schedule_exit();
                }
            })
            .otherwise(|| handled = false);
        handled
    }

    #[cfg_attr(not(target_os = "macos"), expect(unused_variables))]
    fn force_srgb_color_space(window_handle: RawWindowHandle) {
        #[cfg(target_os = "macos")]
        {
            if let RawWindowHandle::AppKit(handle) = window_handle {
                assert!(MainThreadMarker::new().is_some());
                unsafe {
                    let view = handle.ns_view.cast::<NSView>().as_ref();
                    view.window()
                        .expect("Should have a window")
                        .setColorSpace(Some(&NSColorSpace::sRGBColorSpace()));
                }
            }
        }
    }

    fn show_ime(
        &self,
        webview: WebViewId,
        control_id: EmbedderControlId,
        input_method: InputMethodControl,
    ) {
        self.visible_input_method.set(Some(control_id));

        let position = input_method.position();
        self.winit_window.set_ime_allowed(true);
        self.winit_window.set_ime_cursor_area(
            LogicalPosition::new(
                position.min.x + self.view_offset(webview).x as i32,
                position.min.y + self.view_offset(webview).y as i32,
            ),
            LogicalSize::new(
                position.max.x - position.min.x,
                position.max.y - position.min.y,
            ),
        );
    }

    /// Answers each page whose file chooser has closed.
    pub(crate) fn poll_file_choosers(&self) {
        let mut file_choosers = self.file_choosers.borrow_mut();
        for choosers in file_choosers.values_mut() {
            choosers.retain_mut(FileChooser::poll);
        }
        file_choosers.retain(|_, choosers| !choosers.is_empty());
    }

    fn has_file_chooser(&self, webview_id: WebViewId) -> bool {
        self.file_choosers.borrow().contains_key(&webview_id)
    }

    pub(crate) fn handle_winit_window_event(
        &self,
        state: Rc<RunningAppState>,
        window: Rc<ServoShellWindow>,
        event: WindowEvent,
    ) {
        // Handle resize events first, so that any subsequent redrawing draws onto a buffer of the
        // correct size.
        let mut resized = false;
        if let WindowEvent::Resized(new_inner_size) = event &&
            self.inner_size.get() != new_inner_size
        {
            self.inner_size.set(new_inner_size);
            self.window_rendering_context.resize(new_inner_size);
            resized = true;
        }

        // If requested to redraw or resized, repaint as soon as possible, so that new buffer
        // contents are available to the window manager.
        if event == WindowEvent::RedrawRequested || resized {
            let mut gui = self.gui.borrow_mut();
            gui.update(&window, self);
            gui.paint(&self.winit_window);
        }

        if let WindowEvent::CursorMoved { position, .. } = event {
            self.last_mouse_position.set(Some(
                winit_position_to_euclid_point(position).to_f32() / self.hidpi_scale_factor(),
            ));
        }
        self.track_chrome_summons(&window, &event);
        if self.forward_captured_pointer(&event) {
            return;
        }
        let chrome_under_pointer = self.visible_chrome_view().filter(|_| {
            self.chrome_pressed.get() ||
                self.last_mouse_position
                    .get()
                    .is_some_and(|point| self.chrome_contains(point))
        });
        match event {
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } => self.chrome_pressed.set(chrome_under_pointer.is_some()),
            // The release still goes to the web chrome: `chrome_under_pointer` is already decided.
            WindowEvent::MouseInput { .. } | WindowEvent::Focused(false) => {
                self.chrome_pressed.set(false)
            },
            _ => {},
        }
        // The page takes no pointer input while its file chooser is open.
        let should_forward_mouse_event_to_egui = || {
            self.focused_webview(&window)
                .is_some_and(|webview| self.has_file_chooser(webview.id()))
        };

        // Handle the event
        let mut consumed = false;
        match event {
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                // Intercept any ScaleFactorChanged events away from EguiGlow::on_window_event, so
                // we can use our own logic for calculating the scale factor and set egui’s
                // scale factor to that value manually.
                let desired_scale_factor = self.hidpi_scale_factor().get();
                let effective_egui_zoom_factor = desired_scale_factor / scale_factor as f32;

                info!(
                    "window scale factor changed to {}, setting egui zoom factor to {}",
                    scale_factor, effective_egui_zoom_factor
                );

                self.gui
                    .borrow()
                    .set_zoom_factor(effective_egui_zoom_factor);

                window.hidpi_scale_factor_changed();

                // Request a winit redraw event, so we can recomposite, update and paint
                // the GUI, and present the new frame.
                self.winit_window.request_redraw();
            },
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Forward,
                ..
            } => {
                window.queue_user_interface_command(UserInterfaceCommand::Forward);
                consumed = true;
            },
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Back,
                ..
            } => {
                window.queue_user_interface_command(UserInterfaceCommand::Back);
                consumed = true;
            },
            WindowEvent::MouseWheel { .. } | WindowEvent::MouseInput { .. }
                if !should_forward_mouse_event_to_egui() =>
            {
                self.gui.borrow().surrender_focus();
            },
            WindowEvent::KeyboardInput { .. } if !self.gui.borrow().has_keyboard_focus() => {
                // Keyboard events should go to the WebView unless some other GUI
                // component has keyboard focus.
            },
            ref event => {
                let response = self
                    .gui
                    .borrow_mut()
                    .on_window_event(&self.winit_window, event);

                if response.repaint && *event != WindowEvent::RedrawRequested {
                    self.winit_window.request_redraw();
                }

                if let WindowEvent::Focused(focused) = event {
                    state.set_window_has_focus(window.clone(), *focused);
                }

                // All CursorMoved events, even when forwarded to the WebView, are also
                // forwarded to Gui (above). This is because egui needs to know when
                // the mouse is moving in other parts of the view in order to properly
                // hide tooltips.
                if (matches!(event, WindowEvent::CursorMoved { .. }) ||
                    (self.chrome.borrow().is_some() && matches!(event, WindowEvent::Touch(_)))) &&
                    !should_forward_mouse_event_to_egui()
                {
                    consumed = false;
                } else {
                    // TODO how do we handle the tab key? (see doc for consumed)
                    // Note that servo doesn’t yet support tabbing through links and inputs
                    consumed = response.consumed;
                }
            },
        }

        let input_webview = match event {
            WindowEvent::MouseInput { .. } |
            WindowEvent::CursorMoved { .. } |
            WindowEvent::MouseWheel { .. } |
            WindowEvent::CursorLeft { .. } => chrome_under_pointer
                .clone()
                .or_else(|| window.active_webview().filter(|_| !self.page_held(&window))),
            WindowEvent::Touch(ref touch) => self
                .visible_chrome_view()
                .filter(|_| {
                    self.chrome_contains(
                        winit_position_to_euclid_point(touch.location).to_f32() /
                            self.hidpi_scale_factor(),
                    )
                })
                .or_else(|| window.active_webview().filter(|_| !self.page_held(&window))),
            WindowEvent::Ime(_) => self.focused_webview(&window),
            _ => window.active_webview(),
        };
        // The page is held while a dialog waits, but a press on it still closes the address field.
        if let WindowEvent::MouseInput {
            state: ElementState::Pressed,
            ..
        } = event &&
            chrome_under_pointer.is_none() &&
            self.page_held(&window)
        {
            self.chrome_event("dismiss");
        }
        if !consumed && let Some(webview) = input_webview {
            match event {
                WindowEvent::KeyboardInput { event, .. } => {
                    self.handle_keyboard_input(state, &window, event)
                },
                WindowEvent::ModifiersChanged(modifiers) => {
                    self.modifiers_state.set(modifiers.state())
                },
                WindowEvent::MouseInput { state, button, .. } => {
                    if state == ElementState::Pressed && self.chrome.borrow().is_some() {
                        if chrome_under_pointer.is_none() {
                            let held = self.modifiers_state.get();
                            self.use_page(
                                &webview,
                                !held.shift_key() &&
                                    (button == MouseButton::Middle ||
                                        (button == MouseButton::Left && held.control_key())),
                            );
                        }
                        self.focus_chrome(&window, chrome_under_pointer.is_some());
                    }
                    if self.chrome.borrow().is_some() &&
                        let Some(point) = self.last_mouse_position.get()
                    {
                        let mut point = point * self.hidpi_scale_factor();
                        point -= self.view_offset(webview.id()) * self.hidpi_scale_factor();
                        self.webview_relative_mouse_point.set(point);
                    }
                    self.handle_mouse_button_event(&webview, button, state);
                },
                WindowEvent::CursorMoved { position, .. } => {
                    if self.chrome.borrow().is_some() &&
                        let Some(previous) = self.hovered_webview.replace(Some(webview.id())) &&
                        previous != webview.id() &&
                        let Some(previous) = window.webview_by_id(previous).or_else(|| {
                            self.visible_chrome_view()
                                .filter(|view| view.id() == previous)
                        })
                    {
                        previous.notify_input_event(InputEvent::MouseLeftViewport(
                            MouseLeftViewportEvent::default(),
                        ));
                    }

                    if self.chrome.borrow().is_some() {
                        self.set_cursor(webview.cursor());
                    }
                    self.handle_mouse_move_event(&webview, position);
                },
                WindowEvent::CursorLeft { .. } => {
                    let webview_rect: Rect<_, _> = webview.size().into();
                    if webview_rect.contains(self.webview_relative_mouse_point.get()) {
                        webview.notify_input_event(InputEvent::MouseLeftViewport(
                            MouseLeftViewportEvent::default(),
                        ));
                    }
                },
                WindowEvent::MouseWheel { delta, .. } => {
                    let (delta_x, delta_y, mode) = match delta {
                        MouseScrollDelta::LineDelta(delta_x, delta_y) => (
                            (delta_x * LINE_WIDTH) as f64,
                            (delta_y * LINE_HEIGHT) as f64,
                            WheelMode::DeltaPixel,
                        ),
                        MouseScrollDelta::PixelDelta(delta) => {
                            (delta.x, delta.y, WheelMode::DeltaPixel)
                        },
                    };

                    // Create wheel event before snapping to the major axis of movement
                    let delta = WheelDelta {
                        x: delta_x,
                        y: delta_y,
                        z: 0.0,
                        mode,
                    };
                    // The page can move under a still pointer when a toolbar or the sidebar changes.
                    if self.chrome.borrow().is_some() &&
                        let Some(point) = self.last_mouse_position.get()
                    {
                        let mut point = point * self.hidpi_scale_factor();
                        point -= self.view_offset(webview.id()) * self.hidpi_scale_factor();
                        self.webview_relative_mouse_point.set(point);
                    }
                    let point = self.webview_relative_mouse_point.get();
                    webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(
                        delta,
                        point.into(),
                    )));
                },
                WindowEvent::Touch(touch) => {
                    if touch.phase == TouchPhase::Started && self.chrome.borrow().is_some() {
                        let in_chrome = self
                            .visible_chrome_view()
                            .is_some_and(|chrome| chrome.id() == webview.id());
                        if !in_chrome {
                            self.use_page(&webview, false);
                        }
                        self.focus_chrome(&window, in_chrome);
                    }
                    let offset = if self.chrome.borrow().is_some() {
                        self.view_offset(webview.id()) * self.hidpi_scale_factor()
                    } else {
                        euclid::Vector2D::zero()
                    };
                    webview.notify_input_event(InputEvent::Touch(TouchEvent::new(
                        winit_phase_to_touch_event_type(touch.phase),
                        TouchId(touch.id as i32),
                        DevicePoint::new(
                            touch.location.x as f32 - offset.x,
                            touch.location.y as f32 - offset.y,
                        )
                        .into(),
                        TouchPointerType::Touch,
                    )));
                },
                WindowEvent::PinchGesture { delta, .. } => {
                    webview.adjust_pinch_zoom(
                        delta as f32 + 1.0,
                        self.webview_relative_mouse_point.get(),
                    );
                },
                WindowEvent::CloseRequested => {
                    // Alt+F4 is not a press of Alt alone, which would open the menu.
                    self.alt_tap.cancel();
                    if !self.hold_close(&window, false) {
                        window.schedule_close();
                    }
                },
                WindowEvent::ThemeChanged(theme) => {
                    // The interface follows the system with its theme "Automatic".
                    window.set_needs_update();
                    if self.page_scheme.get().is_none() {
                        webview.notify_theme_change(match theme {
                            winit::window::Theme::Light => Theme::Light,
                            winit::window::Theme::Dark => Theme::Dark,
                        });
                    }
                },
                WindowEvent::Ime(ime) => match ime {
                    Ime::Enabled => {
                        webview.notify_input_event(InputEvent::Ime(ImeEvent::Composition(
                            servo::CompositionEvent {
                                state: servo::CompositionState::Start,
                                data: String::new(),
                            },
                        )));
                    },
                    Ime::Preedit(text, _) => {
                        webview.notify_input_event(InputEvent::Ime(ImeEvent::Composition(
                            servo::CompositionEvent {
                                state: servo::CompositionState::Update,
                                data: text,
                            },
                        )));
                    },
                    Ime::Commit(text) => {
                        webview.notify_input_event(InputEvent::Ime(ImeEvent::Composition(
                            servo::CompositionEvent {
                                state: servo::CompositionState::Update,
                                data: text.clone(),
                            },
                        )));
                        webview.notify_input_event(InputEvent::Ime(ImeEvent::Composition(
                            servo::CompositionEvent {
                                state: servo::CompositionState::End,
                                data: text,
                            },
                        )));
                    },
                    Ime::Disabled => {
                        // There are two reasons we receive this message from winit:
                        //
                        // 1. The user dismissed the IME. In that case we want to inform Servo
                        //    so it can unfocus the current editable element.
                        // 2. Servo changed focus and requested that we dismiss the IME, which
                        //    in turn triggers this message. We know this is the case when we don't
                        //    expect any IME to be open and shouldn't send any more messages to
                        //    Servo as it might cause unexpected blurring of the newly focused
                        //    element.
                        if self.visible_input_method.take().is_some() {
                            webview.notify_input_event(InputEvent::Ime(ImeEvent::Dismissed));
                        }
                    },
                },
                WindowEvent::DroppedFile(dropped_file) => {
                    if let Ok(url) = Url::from_file_path(&dropped_file) {
                        // Files that are dropped together arrive one by one.
                        let now = std::time::Instant::now();
                        let together = self.last_drop.replace(Some(now)).is_some_and(|last| {
                            now.duration_since(last) < std::time::Duration::from_millis(500)
                        });
                        let chrome = self.chrome.borrow();
                        if together {
                            window.create_toplevel_webview(
                                state.clone(),
                                crate::window::TopLevelWebViewCreationRequest::WithUrl(url),
                            );
                        } else if let Some(chrome) = chrome.as_ref() {
                            // A page cannot take a file yet, and a form on it must not be lost.
                            if webview
                                .url()
                                .is_none_or(|shown| matches!(shown.scheme(), "about" | "servo"))
                            {
                                chrome.navigate(&webview, url);
                            } else {
                                let opened = window.create_toplevel_webview(
                                    state.clone(),
                                    crate::window::TopLevelWebViewCreationRequest::WithUrl(url),
                                );
                                window.activate_webview(opened.id());
                            }
                        } else {
                            webview.load(url);
                        }
                    } else {
                        log::error!(
                            "Failed to create URL for dropped file ({})",
                            dropped_file.display()
                        );
                    }
                },
                _ => {},
            }
        }
    }

    fn set_accessibility_active(&self, window: &ServoShellWindow, active: bool) {
        self.accessibility_active.set(active);
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.view.set_accessibility_active(active);
        }
        for (_, webview) in window.webviews() {
            webview.set_accessibility_active(active);
        }
    }

    pub(crate) fn handle_winit_app_event(
        &self,
        state: Rc<RunningAppState>,
        window: &ServoShellWindow,
        app_event: AppEvent,
    ) {
        if let AppEvent::Accessibility(ref event) = app_event {
            match &event.window_event {
                egui_winit::accesskit_winit::WindowEvent::InitialTreeRequested => {
                    self.set_accessibility_active(window, true);
                },
                egui_winit::accesskit_winit::WindowEvent::ActionRequested(req) => {
                    if req.target_tree != accesskit::TreeId::ROOT {
                        let view = self
                            .gui
                            .borrow()
                            .view_of_accessibility_tree(req.target_tree);
                        if let Some(view) = view &&
                            matches!(
                                req.action,
                                accesskit::Action::Click | accesskit::Action::Focus
                            )
                        {
                            let page = window.webview_by_id(view);
                            // A question holds back this press as it holds back the pointer.
                            if page.is_some() && self.page_held(window) {
                                self.focus_chrome(window, true);
                                return;
                            }
                            if let Some(page) = &page &&
                                req.action == accesskit::Action::Click
                            {
                                self.use_page(page, false);
                            }
                            self.focus_chrome(window, page.is_none());
                        }
                        state.servo().forward_accessibility_action(req.clone());
                    }
                },
                egui_winit::accesskit_winit::WindowEvent::AccessibilityDeactivated => {
                    self.set_accessibility_active(window, false);
                },
            }

            if self
                .gui
                .borrow_mut()
                .handle_accesskit_event(&event.window_event)
            {
                self.winit_window.request_redraw();
            }
        }
    }

    /// The web chrome draws nothing at rest, so browser fullscreen leaves it available. Only a
    /// page that asked for fullscreen itself switches it off.
    pub(crate) fn is_chrome_hidden(&self) -> bool {
        self.is_fullscreen_from_document()
    }

    pub(crate) fn toggle_browser_fullscreen(&self) {
        self.browser_fullscreen.set(!self.browser_fullscreen.get());
        self.apply_fullscreen();
        #[cfg(target_os = "windows")]
        self.tell_window_state();
        self.winit_window.request_redraw();
    }

    fn apply_fullscreen(&self) {
        let state = self.browser_fullscreen.get() || self.is_fullscreen_from_document();
        if self.fullscreen.replace(state) != state {
            self.winit_window.set_fullscreen(state.then(|| {
                winit::window::Fullscreen::Borderless(self.winit_window.current_monitor())
            }));
        }
    }

    pub(crate) fn is_fullscreen_from_document(&self) -> bool {
        self.fullscreen_from_document.get().is_some()
    }

    /// Show the interface again at once. The page is told, but it can be stopped by its own message.
    fn leave_page_fullscreen(&self, window: &ServoShellWindow) {
        let Some(id) = self.fullscreen_from_document.take() else {
            return;
        };
        if let Some(view) = window.webview_by_id(id) {
            view.exit_fullscreen();
        }
        self.open_chrome_panel("pageLeaves");
        self.apply_fullscreen();
        self.winit_window.request_redraw();
    }
}

impl PlatformWindow for HeadedWindow {
    fn platform_manages_focus(&self) -> bool {
        true
    }

    fn as_headed_window(&self) -> Option<&Self> {
        Some(self)
    }

    fn screen_geometry(&self) -> ScreenGeometry {
        let hidpi_factor = self.hidpi_scale_factor();
        let screen_size = self.screen_size.to_f32() * hidpi_factor;

        // FIXME: In reality, this should subtract screen space used by the system interface
        // elements, but it is difficult to get this value with `winit` currently. See:
        // See https://github.com/rust-windowing/winit/issues/2494
        let available_screen_size = screen_size;

        let window_rect = DeviceIntRect::from_origin_and_size(
            winit_position_to_euclid_point(self.winit_window.outer_position().unwrap_or_default()),
            winit_size_to_euclid_size(self.winit_window.outer_size()).to_i32(),
        );

        ScreenGeometry {
            size: screen_size.to_i32(),
            available_size: available_screen_size.to_i32(),
            window_rect,
        }
    }

    fn device_hidpi_scale_factor(&self) -> Scale<f32, DeviceIndependentPixel, DevicePixel> {
        Scale::new(self.winit_window.scale_factor() as f32)
    }

    fn hidpi_scale_factor(&self) -> Scale<f32, DeviceIndependentPixel, DevicePixel> {
        self.device_pixel_ratio_override
            .map(Scale::new)
            .unwrap_or_else(|| self.device_hidpi_scale_factor())
    }

    fn update_user_interface_state(&self, _: &RunningAppState, window: &ServoShellWindow) -> bool {
        let title = window
            .active_webview()
            .and_then(|webview| {
                super::chrome::short_title(&webview)
                    .filter(|title| !title.is_empty())
                    .or_else(|| webview.url().map(super::chrome::address_without_login))
            })
            .unwrap_or_else(|| INITIAL_WINDOW_TITLE.to_string());
        let title = if window.is_privacy() {
            format!("{title} — Privacy window")
        } else {
            title
        };
        if title != *self.last_title.borrow() {
            self.winit_window.set_title(&title);
            *self.last_title.borrow_mut() = title;
        }

        false
    }

    fn request_repaint(&self, _: &ServoShellWindow) {
        self.winit_window.request_redraw();
    }

    fn request_resize(&self, _: &WebView, new_outer_size: DeviceIntSize) -> Option<DeviceIntSize> {
        // Allocate space for the window deocrations, but do not let the inner size get
        // smaller than `MIN_WINDOW_INNER_SIZE` or larger than twice the screen size.
        let inner_size = self.winit_window.inner_size();
        let outer_size = self.winit_window.outer_size();
        let decoration_size: DeviceIntSize = Size2D::new(
            outer_size.width - inner_size.width,
            outer_size.height - inner_size.height,
        )
        .cast();

        let screen_size = (self.screen_size.to_f32() * self.hidpi_scale_factor()).to_i32();
        let new_outer_size =
            new_outer_size.clamp(MIN_WINDOW_INNER_SIZE + decoration_size, screen_size * 2);

        if outer_size.width == new_outer_size.width as u32 &&
            outer_size.height == new_outer_size.height as u32
        {
            return Some(new_outer_size);
        }

        let new_inner_size = new_outer_size - decoration_size;
        // winit adds the height of a title bar that this window does not have.
        #[cfg(target_os = "windows")]
        let new_inner_size = new_inner_size -
            Size2D::new(
                0,
                self.title_bar
                    .as_ref()
                    .map_or(0, |title_bar| title_bar.saved_height()),
            );
        self.winit_window
            .request_inner_size(PhysicalSize::new(
                new_inner_size.width,
                new_inner_size.height,
            ))
            .map(|resulting_size| {
                // `Some` means that winit applied the resize synchronously, in which case it may
                // not emit a subsequent `WindowEvent::Resized`.
                if self.inner_size.get() != resulting_size {
                    self.inner_size.set(resulting_size);
                    self.window_rendering_context.resize(resulting_size);
                }

                DeviceIntSize::new(
                    resulting_size.width as i32 + decoration_size.width,
                    resulting_size.height as i32 + decoration_size.height,
                )
            })
    }

    fn window_rect(&self) -> DeviceIndependentIntRect {
        let outer_size = self.winit_window.outer_size();
        let scale = self.hidpi_scale_factor();

        let outer_size = winit_size_to_euclid_size(outer_size).to_i32();

        let origin = self
            .winit_window
            .outer_position()
            .map(winit_position_to_euclid_point)
            .unwrap_or_default();
        convert_rect_to_css_pixel(
            DeviceIntRect::from_origin_and_size(origin, outer_size),
            scale,
        )
    }

    fn set_position(&self, point: DeviceIntPoint) {
        self.winit_window
            .set_outer_position::<PhysicalPosition<i32>>(PhysicalPosition::new(point.x, point.y))
    }

    fn set_fullscreen(&self, view: WebViewId, state: bool) {
        if state {
            self.fullscreen_from_document.set(Some(view));
            self.open_chrome_panel("pageFills");
        } else if self.fullscreen_from_document.get() == Some(view) {
            self.fullscreen_from_document.set(None);
            self.open_chrome_panel("pageLeaves");
        }
        self.apply_fullscreen();
        self.winit_window.request_redraw();
    }

    fn set_cursor(&self, cursor: Cursor) {
        use winit::window::CursorIcon;

        let winit_cursor = match cursor {
            Cursor::Default => CursorIcon::Default,
            Cursor::Pointer => CursorIcon::Pointer,
            Cursor::ContextMenu => CursorIcon::ContextMenu,
            Cursor::Help => CursorIcon::Help,
            Cursor::Progress => CursorIcon::Progress,
            Cursor::Wait => CursorIcon::Wait,
            Cursor::Cell => CursorIcon::Cell,
            Cursor::Crosshair => CursorIcon::Crosshair,
            Cursor::Text => CursorIcon::Text,
            Cursor::VerticalText => CursorIcon::VerticalText,
            Cursor::Alias => CursorIcon::Alias,
            Cursor::Copy => CursorIcon::Copy,
            Cursor::Move => CursorIcon::Move,
            Cursor::NoDrop => CursorIcon::NoDrop,
            Cursor::NotAllowed => CursorIcon::NotAllowed,
            Cursor::Grab => CursorIcon::Grab,
            Cursor::Grabbing => CursorIcon::Grabbing,
            Cursor::EResize => CursorIcon::EResize,
            Cursor::NResize => CursorIcon::NResize,
            Cursor::NeResize => CursorIcon::NeResize,
            Cursor::NwResize => CursorIcon::NwResize,
            Cursor::SResize => CursorIcon::SResize,
            Cursor::SeResize => CursorIcon::SeResize,
            Cursor::SwResize => CursorIcon::SwResize,
            Cursor::WResize => CursorIcon::WResize,
            Cursor::EwResize => CursorIcon::EwResize,
            Cursor::NsResize => CursorIcon::NsResize,
            Cursor::NeswResize => CursorIcon::NeswResize,
            Cursor::NwseResize => CursorIcon::NwseResize,
            Cursor::ColResize => CursorIcon::ColResize,
            Cursor::RowResize => CursorIcon::RowResize,
            Cursor::AllScroll => CursorIcon::AllScroll,
            Cursor::ZoomIn => CursorIcon::ZoomIn,
            Cursor::ZoomOut => CursorIcon::ZoomOut,
            Cursor::None => {
                self.winit_window.set_cursor_visible(false);
                return;
            },
        };
        self.winit_window.set_cursor(winit_cursor);
        self.winit_window.set_cursor_visible(true);
    }

    fn id(&self) -> ServoShellWindowId {
        let id: u64 = self.winit_window.id().into();
        id.into()
    }

    #[cfg(feature = "webxr")]
    fn new_glwindow(&self, event_loop: &ActiveEventLoop) -> Rc<dyn servo::webxr::GlWindow> {
        let size = self.winit_window.outer_size();

        let window_attr = winit::window::Window::default_attributes()
            .with_title("Armature XR".to_string())
            .with_inner_size(size)
            .with_visible(false);

        let winit_window = event_loop
            .create_window(window_attr)
            .expect("Failed to create window.");

        let pose = Rc::new(XRWindowPose {
            xr_rotation: Cell::new(Rotation3D::identity()),
            xr_translation: Cell::new(Vector3D::zero()),
        });
        self.xr_window_poses.borrow_mut().push(pose.clone());
        Rc::new(XRWindow { winit_window, pose })
    }

    fn rendering_context(&self) -> Rc<dyn RenderingContext> {
        self.rendering_context.clone()
    }

    fn theme(&self) -> servo::Theme {
        if let Some(scheme) = self.page_scheme.get() {
            return scheme;
        }
        match self.winit_window.theme() {
            Some(winit::window::Theme::Dark) => servo::Theme::Dark,
            Some(winit::window::Theme::Light) | None => servo::Theme::Light,
        }
    }

    fn maximize(&self, _webview: &WebView) {
        self.winit_window.set_maximized(true);
    }

    /// Handle servoshell key bindings that may have been prevented by the page in the active webview.
    fn notify_input_event_handled(
        &self,
        webview: &WebView,
        id: InputEventId,
        result: InputEventResult,
    ) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.note_answer(webview.id(), id);
        }
        let Some(keyboard_event) = self.pending_keyboard_events.borrow_mut().remove(&id) else {
            return;
        };
        if result.intersects(InputEventResult::DefaultPrevented | InputEventResult::Consumed) {
            return;
        }

        // These keys switch something, so one that is held does it once.
        let switches = self.visible_chrome_view().is_some() && !keyboard_event.event.repeat;
        let event = keyboard_event.event;
        ShortcutMatcher::new(event.state, shortcut_key(&event), event.modifiers)
            .shortcut(CMD_OR_CONTROL, '=', || {
                self.zoom(&webview, Some(0.1));
            })
            .shortcut(CMD_OR_CONTROL, '+', || {
                self.zoom(&webview, Some(0.1));
            })
            .shortcut(CMD_OR_CONTROL | Modifiers::SHIFT, '+', || {
                self.zoom(&webview, Some(0.1));
            })
            .shortcut(CMD_OR_CONTROL, '-', || {
                self.zoom(&webview, Some(-0.1));
            })
            .shortcut(CMD_OR_CONTROL, '0', || {
                self.zoom(&webview, None);
            })
            .shortcut(CMD_OR_CONTROL, 'R', || self.reload(webview))
            .shortcut(
                Modifiers::empty(),
                Key::Named(NamedKey::ContextMenu),
                || open_page_menu(webview),
            )
            .shortcut(Modifiers::SHIFT, Key::Named(NamedKey::F10), || {
                open_page_menu(webview)
            })
            .shortcut(Modifiers::empty(), Key::Named(NamedKey::F5), || {
                self.reload(&webview)
            })
            // A page may use these keys itself (bold, for one), so they open panels only if it does not.
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                Modifiers::empty(),
                Key::Named(NamedKey::F3),
                || self.open_chrome_panel("findNext"),
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                Modifiers::SHIFT,
                Key::Named(NamedKey::F3),
                || self.open_chrome_panel("findPrevious"),
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                CMD_OR_CONTROL,
                'G',
                || self.open_chrome_panel("findNext"),
            )
            .optional_shortcut(
                self.visible_chrome_view().is_some(),
                CMD_OR_CONTROL | Modifiers::SHIFT,
                'G',
                || self.open_chrome_panel("findPrevious"),
            )
            .optional_shortcut(switches, CMD_OR_CONTROL | Modifiers::SHIFT, 'B', || {
                self.open_chrome_panel("bookmarksBar")
            })
            .optional_shortcut(switches, CMD_OR_CONTROL, 'B', || {
                self.open_chrome_panel("bookmarks")
            })
            .optional_shortcut(switches, CMD_OR_CONTROL, 'H', || {
                self.open_chrome_panel("history")
            })
            .optional_shortcut(switches, CMD_OR_CONTROL, 'D', || {
                self.open_chrome_panel("bookmark")
            })
            .optional_shortcut(switches, CMD_OR_CONTROL, 'J', || {
                self.open_chrome_panel("downloads")
            });
    }

    fn has_platform_focus(&self) -> bool {
        self.winit_window.has_focus()
    }

    // Without the web chrome (it is created just after the window) a request is dropped, which
    // answers it the way headless runs do.
    fn show_embedder_control(&self, webview_id: WebViewId, embedder_control: EmbedderControl) {
        let control_id = embedder_control.id();
        let chrome = self.chrome.borrow();
        if self.is_chrome_hidden() && matches!(embedder_control, EmbedderControl::ContextMenu(_)) {
            return;
        }
        // Only a person's own press opens a picker, and never over the address they are typing.
        if matches!(
            embedder_control,
            EmbedderControl::FilePicker(_) | EmbedderControl::ColorPicker(_)
        ) && (self.has_file_chooser(webview_id) ||
            chrome.as_ref().is_some_and(|chrome| {
                self.chrome_focused.get() || !chrome.page_was_used(webview_id)
            }))
        {
            return;
        }
        let dialog = match embedder_control {
            EmbedderControl::InputMethod(input_method_control) => {
                self.show_ime(webview_id, control_id, input_method_control);
                return;
            },
            EmbedderControl::FilePicker(file_picker) => {
                let waker = RepaintEventLoopWaker::new(self.event_loop_proxy.clone(), self.id());
                self.file_choosers
                    .borrow_mut()
                    .entry(webview_id)
                    .or_default()
                    .push(FileChooser::open(file_picker, &self.winit_window, waker));
                return;
            },
            EmbedderControl::SelectElement(prompt) => {
                // Script reports these rectangles in CSS pixels, whatever their type says.
                let rect = prompt.position().to_f32().cast_unit();
                let rect = rect.translate(self.view_offset(webview_id)).to_untyped();
                PageDialog::Select(prompt, rect)
            },
            EmbedderControl::ColorPicker(color_picker) => {
                let rect = color_picker.position().to_f32().cast_unit();
                let rect = rect.translate(self.view_offset(webview_id)).to_untyped();
                PageDialog::Color(color_picker, rect)
            },
            EmbedderControl::SimpleDialog(simple_dialog) => PageDialog::Simple(simple_dialog),
            EmbedderControl::ContextMenu(prompt) => {
                let corner =
                    prompt.position().min.to_f32().cast_unit() + self.view_offset(webview_id);
                PageDialog::ContextMenu(prompt, (corner.x, corner.y))
            },
            EmbedderControl::WebAuthn(prompt) => {
                let flow = PasskeyFlow::for_profile(prompt.request());
                PageDialog::Passkey(prompt, Box::new(flow))
            },
        };
        if let Some(chrome) = chrome.as_ref() {
            chrome.show_dialog(webview_id, dialog);
        }
    }

    fn hide_embedder_control(&self, _: WebViewId, embedder_control_id: EmbedderControlId) {
        if self.visible_input_method.get() == Some(embedder_control_id) {
            self.visible_input_method.set(None);
            self.winit_window.set_ime_allowed(false);
            return;
        }
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.hide_dialog(embedder_control_id);
        }
    }

    fn show_bluetooth_device_dialog(
        &self,
        webview_id: WebViewId,
        request: BluetoothDeviceSelectionRequest,
    ) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.show_dialog(webview_id, PageDialog::Device(request));
        }
    }

    fn show_permission_dialog(&self, webview_id: WebViewId, permission_request: PermissionRequest) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.show_dialog(
                webview_id,
                PageDialog::Permission(permission_request, vec![]),
            );
        }
    }

    fn show_http_authentication_dialog(
        &self,
        webview_id: WebViewId,
        authentication_request: AuthenticationRequest,
    ) {
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.show_dialog(webview_id, PageDialog::Login(authentication_request));
        }
    }

    fn dismiss_embedder_controls_for_webview(&self, webview_id: WebViewId) {
        self.file_choosers.borrow_mut().remove(&webview_id);
        if let Some(chrome) = self.chrome.borrow().as_ref() {
            chrome.dismiss_dialogs_for(webview_id);
        }
    }

    fn show_console_message(&self, level: servo::ConsoleLogLevel, message: &str) {
        println!("{message}");
        log::log!(level.into(), "{message}");
    }

    fn notify_accessibility_tree_update(
        &self,
        webview: WebView,
        tree_update: accesskit::TreeUpdate,
    ) {
        self.gui
            .borrow_mut()
            .notify_accessibility_tree_update(webview.id(), tree_update);
        // A change such as a state can come without a new picture.
        self.winit_window.request_redraw();
    }

    fn accessibility_active(&self) -> bool {
        self.accessibility_active.get()
    }
}

fn winit_phase_to_touch_event_type(phase: TouchPhase) -> TouchEventType {
    match phase {
        TouchPhase::Started => TouchEventType::Down,
        TouchPhase::Moved => TouchEventType::Move,
        TouchPhase::Ended => TouchEventType::Up,
        TouchPhase::Cancelled => TouchEventType::Cancel,
    }
}

#[cfg(target_os = "linux")]
fn load_icon(icon_bytes: &[u8]) -> Icon {
    let (icon_rgba, icon_width, icon_height) = {
        use image::{GenericImageView, Pixel};
        let image = image::load_from_memory(icon_bytes).expect("Failed to load icon");
        let (width, height) = image.dimensions();
        let mut rgba = Vec::with_capacity((width * height) as usize * 4);
        for (_, _, pixel) in image.pixels() {
            rgba.extend_from_slice(&pixel.to_rgba().0);
        }
        (rgba, width, height)
    };
    Icon::from_rgba(icon_rgba, icon_width, icon_height).expect("Failed to load icon")
}

#[cfg(feature = "webxr")]
struct XRWindow {
    winit_window: winit::window::Window,
    pose: Rc<XRWindowPose>,
}

struct XRWindowPose {
    xr_rotation: Cell<Rotation3D<f32, UnknownUnit, UnknownUnit>>,
    xr_translation: Cell<Vector3D<f32, UnknownUnit>>,
}

#[cfg(feature = "webxr")]
impl servo::webxr::GlWindow for XRWindow {
    fn get_render_target(
        &self,
        device: &mut surfman::Device,
        _context: &mut surfman::Context,
    ) -> servo::webxr::GlWindowRenderTarget {
        self.winit_window.set_visible(true);
        let window_handle = self
            .winit_window
            .window_handle()
            .expect("could not get window handle from window");
        let size = self.winit_window.inner_size();
        let size = Size2D::new(size.width as i32, size.height as i32);
        let native_widget = device
            .connection()
            .create_native_widget_from_window_handle(window_handle, size)
            .expect("Failed to create native widget");
        servo::webxr::GlWindowRenderTarget::NativeWidget(native_widget)
    }

    fn get_rotation(&self) -> Rotation3D<f32, UnknownUnit, UnknownUnit> {
        self.pose.xr_rotation.get()
    }

    fn get_translation(&self) -> Vector3D<f32, UnknownUnit> {
        self.pose.xr_translation.get()
    }

    fn get_mode(&self) -> servo::webxr::GlWindowMode {
        use servo::pref;
        if pref!(dom_webxr_glwindow_red_cyan) {
            servo::webxr::GlWindowMode::StereoRedCyan
        } else if pref!(dom_webxr_glwindow_left_right) {
            servo::webxr::GlWindowMode::StereoLeftRight
        } else if pref!(dom_webxr_glwindow_spherical) {
            servo::webxr::GlWindowMode::Spherical
        } else if pref!(dom_webxr_glwindow_cubemap) {
            servo::webxr::GlWindowMode::Cubemap
        } else {
            servo::webxr::GlWindowMode::Blit
        }
    }

    fn display_handle(&self) -> raw_window_handle::DisplayHandle<'_> {
        self.winit_window
            .display_handle()
            .expect("Every window should have a display handle")
    }
}

impl XRWindowPose {
    fn handle_xr_translation(&self, input: &KeyboardEvent) {
        if input.event.state != KeyState::Down {
            return;
        }
        const NORMAL_TRANSLATE: f32 = 0.1;
        const QUICK_TRANSLATE: f32 = 1.0;
        let mut x = 0.0;
        let mut z = 0.0;
        match input.event.key {
            Key::Character(ref k) => match &**k {
                "w" => z = -NORMAL_TRANSLATE,
                "W" => z = -QUICK_TRANSLATE,
                "s" => z = NORMAL_TRANSLATE,
                "S" => z = QUICK_TRANSLATE,
                "a" => x = -NORMAL_TRANSLATE,
                "A" => x = -QUICK_TRANSLATE,
                "d" => x = NORMAL_TRANSLATE,
                "D" => x = QUICK_TRANSLATE,
                _ => return,
            },
            _ => return,
        };
        let (old_x, old_y, old_z) = self.xr_translation.get().to_tuple();
        let vec = Vector3D::new(x + old_x, old_y, z + old_z);
        self.xr_translation.set(vec);
    }

    fn handle_xr_rotation(&self, input: &KeyEvent, modifiers: ModifiersState) {
        if input.state != ElementState::Pressed {
            return;
        }
        let mut x = 0.0;
        let mut y = 0.0;
        match input.logical_key {
            LogicalKey::Named(WinitNamedKey::ArrowUp) => x = 1.0,
            LogicalKey::Named(WinitNamedKey::ArrowDown) => x = -1.0,
            LogicalKey::Named(WinitNamedKey::ArrowLeft) => y = 1.0,
            LogicalKey::Named(WinitNamedKey::ArrowRight) => y = -1.0,
            _ => return,
        };
        if modifiers.shift_key() {
            x *= 10.0;
            y *= 10.0;
        }
        let x: Rotation3D<_, UnknownUnit, UnknownUnit> = Rotation3D::around_x(Angle::degrees(x));
        let y: Rotation3D<_, UnknownUnit, UnknownUnit> = Rotation3D::around_y(Angle::degrees(y));
        let rotation = self.xr_rotation.get().then(&x).then(&y);
        self.xr_rotation.set(rotation);
    }
}

#[derive(Default)]
pub struct TouchEventSimulator {
    pub left_mouse_button_down: Cell<bool>,
}

impl TouchEventSimulator {
    fn maybe_consume_move_button_event(
        &self,
        webview: &WebView,
        button: MouseButton,
        action: ElementState,
        point: DevicePoint,
    ) -> bool {
        if button != MouseButton::Left {
            return false;
        }

        if action == ElementState::Pressed && !self.left_mouse_button_down.get() {
            webview.notify_input_event(InputEvent::Touch(TouchEvent::new(
                TouchEventType::Down,
                TouchId(0),
                point.into(),
                TouchPointerType::Touch,
            )));
            self.left_mouse_button_down.set(true);
        } else if action == ElementState::Released {
            webview.notify_input_event(InputEvent::Touch(TouchEvent::new(
                TouchEventType::Up,
                TouchId(0),
                point.into(),
                TouchPointerType::Touch,
            )));
            self.left_mouse_button_down.set(false);
        }

        true
    }

    fn maybe_consume_mouse_move_event(
        &self,
        webview: &WebView,
        point: Point2D<f32, DevicePixel>,
    ) -> bool {
        if !self.left_mouse_button_down.get() {
            return false;
        }

        webview.notify_input_event(InputEvent::Touch(TouchEvent::new(
            TouchEventType::Move,
            TouchId(0),
            point.into(),
            TouchPointerType::Touch,
        )));
        true
    }
}

// Mesa's Wayland eglSwapBuffers otherwise waits forever for a frame callback a hidden window never gets.
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
fn stop_swap_from_waiting() {
    type GetCurrentDisplay = unsafe extern "C" fn() -> *mut std::ffi::c_void;
    type SwapInterval = unsafe extern "C" fn(*mut std::ffi::c_void, i32) -> u32;
    // SAFETY: surfman has already loaded libEGL (RTLD_NOLOAD only finds it), and the symbols have these signatures.
    unsafe {
        let library = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_NOLOAD);
        if library.is_null() {
            return;
        }
        let get_display = libc::dlsym(library, c"eglGetCurrentDisplay".as_ptr());
        let swap_interval = libc::dlsym(library, c"eglSwapInterval".as_ptr());
        if !get_display.is_null() && !swap_interval.is_null() {
            let get_display: GetCurrentDisplay = std::mem::transmute(get_display);
            let swap_interval: SwapInterval = std::mem::transmute(swap_interval);
            let display = get_display();
            if display.is_null() || swap_interval(display, 0) == 0 {
                log::warn!(
                    "Could not turn off the EGL swap interval; a hidden window may stop responding"
                );
            }
        }
        libc::dlclose(library);
    }
}
