/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::mem;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
use std::sync::Once;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use serde_json::{Value, json};
use servo::{
    AuthenticationRequest, BluetoothDeviceSelectionRequest, ColorPicker, ConsoleLogLevel,
    ContextMenu, ContextMenuItem, Cursor, EmbedderControl, EmbedderControlId, JSValue, LoadStatus,
    NavigationRequest, OffscreenRenderingContext, PermissionFeature, PermissionRequest, RgbColor,
    SelectElement, SelectElementOption, SelectElementOptionOrOptgroup, SimpleDialog,
    WebAuthnPrompt, WebView, WebViewBuilder, WebViewDelegate, WebViewId,
};
use url::Url;
use winit::event_loop::EventLoopProxy;

use super::event_loop::AppEvent;
use super::session::{SavedTab, SavedWindow};
use crate::desktop::passkey_flow::PasskeyFlow;
use crate::running_app_state::{RunningAppState, UserInterfaceCommand};
use crate::window::ServoShellWindow;

/// The pointer resting this close to the top-left corner of the window asks the interface to
/// show the Armature mark there.
pub(crate) const CORNER: f32 = 24.0;
/// The pointer has to move this far from the corner before the mark leaves again.
pub(crate) const CORNER_LEAVE: f32 = 72.0;

/// The width the drawer opens at until the user drags it.
const DRAWER_WIDTH: f32 = 280.0;
/// The drawer cannot be dragged narrower than this.
const DRAWER_MIN_WIDTH: f64 = 220.0;

/// A surface draws at most this many regions.
pub(crate) const MAX_REGIONS: usize = 8;

/// The rectangle the interface wants to be drawn in. The interface draws nothing at rest, so
/// the default surface is empty and the page has the whole window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Surface {
    /// Centred along the top edge of the window when true, otherwise against the left edge.
    pub(crate) centered: bool,
    /// A popup's top-left corner in the window, which overrides `centered`.
    pub(crate) at: Option<(f32, f32)>,
    pub(crate) width: f32,
    /// `None` fills the height of the window.
    pub(crate) height: Option<f32>,
    /// Lay the page out beside the surface instead of drawing the surface over the page.
    pub(crate) reserve: bool,
    /// The parts of the surface that are drawn, as `(x, y, width, height)` from its corner.
    pub(crate) regions: [Option<(f32, f32, f32, f32, bool)>; MAX_REGIONS],
    /// Space the page stays clear of at the top and left of the window, as `(top, left)`.
    pub(crate) inset: (f32, f32),
}

impl Default for Surface {
    /// Nothing to draw.
    fn default() -> Self {
        Self {
            centered: false,
            at: None,
            width: 0.0,
            height: Some(0.0),
            reserve: false,
            regions: [None; MAX_REGIONS],
            inset: (0.0, 0.0),
        }
    }
}

impl Surface {
    pub(crate) fn from_request(request: &Value) -> Self {
        let length = |value: &Value| {
            value
                .as_f64()
                .map(|length| length.clamp(0.0, 8192.0) as f32)
        };
        let at = (request["anchor"] == "at")
            .then(|| Some((length(&request["x"])?, length(&request["y"])?)))
            .flatten();
        let mut regions = [None; MAX_REGIONS];
        if let Some(list) = request["regions"].as_array() {
            for (slot, region) in regions.iter_mut().zip(list) {
                let side = |name: &str| length(&region[name]).unwrap_or_default();
                *slot = Some((
                    side("x"),
                    side("y"),
                    side("width"),
                    side("height"),
                    region["passThrough"] != true,
                ));
            }
        }
        let inset = &request["inset"];
        Self {
            centered: request["anchor"] == "center",
            at,
            width: length(&request["width"]).unwrap_or_default(),
            height: if request["height"] == "full" {
                None
            } else {
                Some(length(&request["height"]).unwrap_or_default())
            },
            reserve: request["reserve"] == true,
            regions,
            inset: (
                length(&inset["top"]).unwrap_or_default(),
                length(&inset["left"]).unwrap_or_default(),
            ),
        }
    }

    /// The rectangle of this surface inside a window of the given size, as `(x, y, width,
    /// height)`. A surface never extends past the window.
    pub(crate) fn rect_in(&self, window_width: f32, window_height: f32) -> (f32, f32, f32, f32) {
        let width = self.width.min(window_width).max(0.0);
        let height = self
            .height
            .unwrap_or(window_height)
            .min(window_height)
            .max(0.0);
        if let Some((x, y)) = self.at {
            // A popup near the right or bottom edge moves back inside the window.
            let x = x.min(window_width - width).max(0.0);
            let y = y.min(window_height - height).max(0.0);
            return (x, y, width, height);
        }
        let x = if self.centered {
            ((window_width - width) / 2.0).round()
        } else {
            0.0
        };
        (x, 0.0, width, height)
    }

    /// The visible rectangles and whether each participates in pointer hit testing.
    pub(crate) fn regions_in(
        &self,
        window_width: f32,
        window_height: f32,
    ) -> Vec<(f32, f32, f32, f32, bool)> {
        let (x, y, width, height) = self.rect_in(window_width, window_height);
        if width <= 0.0 || height <= 0.0 {
            return Vec::new();
        }
        if self.regions[0].is_none() {
            return vec![(x, y, width, height, true)];
        }
        self.regions
            .iter()
            .flatten()
            .filter_map(|&(left, top, region_width, region_height, interactive)| {
                let right = (left + region_width).min(width);
                let bottom = (top + region_height).min(height);
                (right > left && bottom > top)
                    .then(|| (x + left, y + top, right - left, bottom - top, interactive))
            })
            .collect()
    }

    /// Where the page's top-left corner is in a window of the given size, as `(x, y)`.
    pub(crate) fn page_origin_in(&self, window_width: f32, window_height: f32) -> (f32, f32) {
        let (_, _, width, height) = self.rect_in(window_width, window_height);
        let reserved = if self.reserve && height > 0.0 {
            width
        } else {
            0.0
        };
        (
            self.inset.1.max(reserved).min(window_width),
            self.inset.0.min(window_height),
        )
    }
}

/// A dialog a page opened. The interface shows it over its tab until the user answers it.
pub(crate) enum PageDialog {
    Simple(SimpleDialog),
    /// A context menu, with its top-left corner in window coordinates.
    ContextMenu(ContextMenu, (f32, f32)),
    /// A `<select>` popup, with the element's rectangle in window coordinates.
    Select(SelectElement, euclid::default::Box2D<f32>),
    /// HTTP authentication for a site or a proxy.
    Login(AuthenticationRequest),
    /// An `<input type=color>` picker, with the element's rectangle in window coordinates.
    Color(ColorPicker, euclid::default::Box2D<f32>),
    /// Creating or using a passkey, or setting up the passkey vault.
    Passkey(WebAuthnPrompt, Box<PasskeyFlow>),
    /// A site asking to use a feature. It waits for an answer without holding the page.
    Permission(PermissionRequest),
    /// Choosing a Bluetooth device for a site.
    Device(BluetoothDeviceSelectionRequest),
}

impl PageDialog {
    fn control_id(&self) -> Option<EmbedderControlId> {
        match self {
            Self::Simple(dialog) => Some(dialog.id()),
            Self::ContextMenu(menu, _) => Some(menu.id()),
            Self::Select(select, _) => Some(select.id()),
            Self::Login(_) => None,
            Self::Color(picker, _) => Some(picker.id()),
            Self::Passkey(prompt, _) => Some(prompt.id()),
            Self::Permission(_) | Self::Device(_) => None,
        }
    }

    /// A modal dialog holds back input to its page. A popup closes when the page is pressed.
    fn is_modal(&self) -> bool {
        matches!(
            self,
            Self::Simple(_) | Self::Login(_) | Self::Passkey(..) | Self::Device(_)
        )
    }

    /// A popup belongs to the moment it opened in, so it closes when its tab is left.
    fn is_popup(&self) -> bool {
        matches!(
            self,
            Self::ContextMenu(..) | Self::Select(..) | Self::Color(..)
        )
    }

    /// What the interface needs to draw the dialog. Message text comes from the page.
    fn describe(&self) -> Value {
        match self {
            Self::Simple(dialog) => {
                let (kind, value) = match dialog {
                    SimpleDialog::Alert(_) => ("alert", None),
                    SimpleDialog::Confirm(_) => ("confirm", None),
                    SimpleDialog::Prompt(prompt) => ("prompt", Some(prompt.current_value())),
                };
                json!({ "kind": kind, "message": dialog.message(), "value": value })
            },
            Self::ContextMenu(menu, (x, y)) => {
                let items: Vec<_> = menu
                    .items()
                    .iter()
                    .map(|item| match item {
                        ContextMenuItem::Item { label, enabled, .. } => {
                            json!({ "label": label, "enabled": enabled })
                        },
                        ContextMenuItem::Separator => json!({ "separator": true }),
                    })
                    .collect();
                json!({ "kind": "menu", "x": x, "y": y, "items": items })
            },
            Self::Select(select, rect) => {
                let option = |option: &SelectElementOption, grouped: bool| {
                    json!({
                        "id": option.id,
                        "label": option.label,
                        "enabled": !option.is_disabled,
                        "grouped": grouped,
                    })
                };
                let mut items = Vec::new();
                for entry in select.options() {
                    match entry {
                        SelectElementOptionOrOptgroup::Option(entry) => {
                            items.push(option(entry, false))
                        },
                        SelectElementOptionOrOptgroup::Optgroup { label, options } => {
                            items.push(json!({ "group": label }));
                            items.extend(options.iter().map(|entry| option(entry, true)));
                        },
                    }
                }
                json!({
                    "kind": "select",
                    "x": rect.min.x,
                    "y": rect.max.y,
                    "top": rect.min.y,
                    "width": rect.width(),
                    "multiple": select.allow_select_multiple(),
                    "selected": select.selected_options(),
                    "items": items,
                })
            },
            Self::Login(request) => {
                let url = request.url();
                json!({
                    "kind": "login",
                    "origin": url.origin().ascii_serialization(),
                    "proxy": request.for_proxy(),
                    "secure": url.scheme() == "https",
                })
            },
            Self::Color(picker, rect) => {
                let color = picker.current_color().map(|color| {
                    format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
                });
                json!({
                    "kind": "color",
                    "x": rect.min.x,
                    "y": rect.max.y,
                    "top": rect.min.y,
                    "width": rect.width(),
                    "color": color,
                })
            },
            Self::Passkey(prompt, flow) => flow.describe(prompt.request()),
            Self::Permission(request) => json!({
                "kind": "permission",
                "origin": request.origin(),
                "feature": permission_wording(request.feature()),
            }),
            Self::Device(request) => {
                let devices: Vec<_> = request
                    .devices()
                    .iter()
                    .map(|device| json!({ "name": device.name, "address": device.address }))
                    .collect();
                json!({ "kind": "device", "devices": devices })
            },
        }
    }

    /// Answer the page. A passkey prompt can take several answers, so it may come back.
    fn respond(self, response: &Value) -> Option<Self> {
        match self {
            Self::Passkey(prompt, mut flow) => {
                return match flow.answer(prompt.request(), response) {
                    Some(result) => {
                        prompt.respond(result);
                        None
                    },
                    None => Some(Self::Passkey(prompt, flow)),
                };
            },
            Self::Simple(mut dialog) => {
                if response["accept"] != true {
                    dialog.dismiss();
                    return None;
                }
                if let SimpleDialog::Prompt(prompt) = &mut dialog &&
                    let Some(value) = response["value"].as_str()
                {
                    prompt.set_current_value(value);
                }
                dialog.confirm();
            },
            Self::ContextMenu(menu, _) => {
                let action = response["index"]
                    .as_u64()
                    .and_then(|index| menu.items().get(index as usize))
                    .and_then(|item| match item {
                        ContextMenuItem::Item {
                            action,
                            enabled: true,
                            ..
                        } => Some(*action),
                        _ => None,
                    });
                match action {
                    Some(action) if response["accept"] == true => menu.select(action),
                    _ => menu.dismiss(),
                }
            },
            Self::Select(mut select, _) => {
                if response["accept"] == true &&
                    let Some(chosen) = response["selected"].as_array()
                {
                    // Only enabled options the page offered can be chosen.
                    let allowed: Vec<usize> = select
                        .options()
                        .iter()
                        .flat_map(|entry| match entry {
                            SelectElementOptionOrOptgroup::Option(option) => {
                                std::slice::from_ref(option)
                            },
                            SelectElementOptionOrOptgroup::Optgroup { options, .. } => options,
                        })
                        .filter(|option| !option.is_disabled)
                        .map(|option| option.id)
                        .collect();
                    let mut chosen: Vec<usize> = chosen
                        .iter()
                        .filter_map(|id| id.as_u64().map(|id| id as usize))
                        .filter(|id| allowed.contains(id))
                        .collect();
                    if !select.allow_select_multiple() {
                        chosen.truncate(1);
                    }
                    select.select(chosen);
                }
                select.submit();
            },
            // Dropping the request without an answer cancels the sign-in.
            Self::Login(request) => {
                if response["accept"] == true {
                    let field = |name: &str| response[name].as_str().unwrap_or_default().to_owned();
                    request.authenticate(field("username"), field("password"));
                }
            },
            Self::Color(mut picker, _) => {
                if response["accept"] == true &&
                    let Some(color) = response["color"].as_str().and_then(parse_hex_color)
                {
                    picker.select(Some(color));
                }
                picker.submit();
            },
            Self::Permission(request) => {
                if response["accept"] == true {
                    request.allow();
                } else {
                    request.deny();
                }
            },
            Self::Device(request) => {
                let device = response["index"]
                    .as_u64()
                    .and_then(|index| request.devices().get(index as usize).cloned())
                    .filter(|_| response["accept"] == true);
                // A failed send means the page has gone, so there is no one left to tell.
                let _ = match device {
                    Some(device) => request.pick_device(&device),
                    None => request.cancel(),
                };
            },
        }
        None
    }

    /// Let a passkey prompt take in its vault result and check its time limit. Returns the
    /// dialog if it is still open.
    fn poll(self) -> Option<Self> {
        match self {
            Self::Passkey(prompt, mut flow) => match flow.poll() {
                Some(result) => {
                    prompt.respond(result);
                    None
                },
                None => Some(Self::Passkey(prompt, flow)),
            },
            other => Some(other),
        }
    }
}

/// What a site asks to do, worded to follow "wants to".
fn permission_wording(feature: PermissionFeature) -> &'static str {
    match feature {
        PermissionFeature::Geolocation => "know your location",
        PermissionFeature::Notifications => "show notifications",
        PermissionFeature::Push => "send you push messages",
        PermissionFeature::Midi => "use your MIDI devices",
        PermissionFeature::Camera => "use your camera",
        PermissionFeature::Microphone => "use your microphone",
        PermissionFeature::Speaker => "choose your speakers",
        PermissionFeature::DeviceInfo => "see your media devices",
        PermissionFeature::BackgroundSync => "sync in the background",
        PermissionFeature::Bluetooth => "use Bluetooth devices",
        PermissionFeature::PersistentStorage => "keep its data on this device",
        PermissionFeature::ScreenWakeLock(_) => "keep your screen on",
        PermissionFeature::Gamepad => "use your gamepads",
        PermissionFeature::ClipboardRead => "see what you copy",
        PermissionFeature::ClipboardWrite => "change what you copy",
    }
}

/// Reads a `#rrggbb` colour, the only form the interface sends.
pub(crate) fn parse_hex_color(text: &str) -> Option<RgbColor> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some(RgbColor {
        red: channel(0)?,
        green: channel(2)?,
        blue: channel(4)?,
    })
}

/// Recognises Alt pressed and released on its own, which calls up the interface. Holding Alt,
/// or pressing anything else while it is down, is not a tap.
#[derive(Default)]
pub(crate) struct AltTap {
    armed: Cell<bool>,
}

impl AltTap {
    /// Feed every key event through here. Returns true when a lone Alt was just released.
    pub(crate) fn key(
        &self,
        is_alt: bool,
        pressed: bool,
        repeat: bool,
        other_modifiers: bool,
    ) -> bool {
        match (is_alt, pressed) {
            (true, true) => {
                self.armed.set(!repeat && !other_modifiers);
                false
            },
            (true, false) => self.armed.take(),
            (false, true) => {
                self.armed.set(false);
                false
            },
            (false, false) => false,
        }
    }

    /// A pointer button, a scroll or the window losing focus cancels a tap in progress.
    pub(crate) fn cancel(&self) {
        self.armed.set(false);
    }
}
const PREFIX: &str = "armature-chrome:";

#[derive(Default)]
struct Messages {
    requests: RefCell<Vec<Value>>,
    replies: RefCell<Vec<Value>>,
}

struct ChromeDelegate {
    window: Weak<ServoShellWindow>,
    messages: Rc<Messages>,
    frame_ready: Rc<Cell<bool>>,
}

impl WebViewDelegate for ChromeDelegate {
    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        request.deny();
    }

    fn notify_new_frame_ready(&self, _: WebView) {
        self.frame_ready.set(true);
        if let Some(window) = self.window.upgrade() {
            window.set_needs_repaint();
        }
    }

    fn request_focus_traversal(&self, view: WebView, forward: bool) {
        if let Some(window) = self.window.upgrade() &&
            let Some(headed) = window.platform_window().as_headed_window()
        {
            headed.traverse_focus(&window, &view, forward);
        }
    }

    fn notify_cursor_changed(&self, view: WebView, cursor: Cursor) {
        if let Some(window) = self.window.upgrade() &&
            let Some(headed) = window.platform_window().as_headed_window()
        {
            headed.chrome_cursor_changed(view.id(), cursor);
        }
    }

    fn notify_accessibility_tree_update(&self, view: WebView, update: accesskit::TreeUpdate) {
        if let Some(window) = self.window.upgrade() {
            window
                .platform_window()
                .notify_accessibility_tree_update(view, update);
        }
    }

    fn show_embedder_control(&self, view: WebView, control: EmbedderControl) {
        if let Some(window) = self.window.upgrade() {
            window
                .platform_window()
                .show_embedder_control(view.id(), control);
            window.set_needs_repaint();
        }
    }

    fn hide_embedder_control(&self, view: WebView, id: EmbedderControlId) {
        if let Some(window) = self.window.upgrade() {
            window
                .platform_window()
                .hide_embedder_control(view.id(), id);
            window.set_needs_repaint();
        }
    }

    fn show_console_message(&self, _: WebView, _: ConsoleLogLevel, message: String) {
        // Only the bundled, opaque-origin chrome WebView has this delegate.
        if let Some(body) = message.strip_prefix(PREFIX) &&
            let Ok(request) = serde_json::from_str(body)
        {
            self.messages.requests.borrow_mut().push(request);
        }
    }
}

#[derive(Default)]
pub(crate) struct BrowserData {
    history: Vec<Value>,
    bookmarks: Vec<Value>,
    pub(crate) previous: Vec<SavedWindow>,
    sessions: Vec<SavedWindow>,
    /// Same-process window undo. Separate from the persisted session, since
    /// these may contain local files. Never collect from privacy windows.
    closed_windows: Vec<(Instant, ClosedWindow)>,
    pub(crate) tab_history: HashMap<servo::WebViewId, Option<Rc<SavedTab>>>,
    /// The tab that opened each tab, for tabs opened by a page.
    pub(crate) openers: HashMap<servo::WebViewId, servo::WebViewId>,
    /// The width the user dragged the drawer to.
    drawer_width: f32,
    /// Whether the drawer stays open, with the page laid out beside it.
    drawer_pinned: bool,
    /// The tiles the user put on the new tab board, as the interface gave them.
    board: Value,
    /// The interface's own settings, as the interface gave them.
    settings: Value,
    /// The last run ended without closing its windows, so the interface offers its tabs back.
    pub(crate) unclean: bool,
    /// Saved with the profile while the browser runs and cleared when it exits normally.
    running: bool,
    /// Whether the browser was started in privacy mode.
    privacy: bool,
    writer: Option<std::thread::JoinHandle<()>>,
    persist: Option<Sender<Value>>,
}

impl BrowserData {
    pub(crate) fn new(privacy: bool) -> Self {
        let path = (!privacy && !servo::opts::get().temporary_storage)
            .then(|| servo::opts::get().config_dir.as_ref())
            .flatten()
            .map(|dir| dir.join("armature-chrome.json"));
        let saved: Value = path
            .as_ref()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let previous = SavedWindow::read_session(&saved["session"]);
        let mut writer = None;
        let persist = path.and_then(|path| {
            let (sender, receiver) = mpsc::channel::<Value>();
            writer = std::thread::Builder::new()
                .name("Armature profile".into())
                .spawn(move || {
                    for value in receiver {
                        let result = (|| -> std::io::Result<()> {
                            let mut file =
                                tempfile::NamedTempFile::new_in(path.parent().unwrap_or(&path))?;
                            serde_json::to_writer(&mut file, &value)?;
                            file.persist(&path)?;
                            Ok(())
                        })();
                        if let Err(error) = result {
                            log::warn!("Could not save Armature browser state: {error}");
                        }
                    }
                })
                .ok();
            writer.as_ref().map(|_| sender)
        });
        let data = Self {
            history: saved["history"].as_array().cloned().unwrap_or_default(),
            bookmarks: saved["bookmarks"].as_array().cloned().unwrap_or_default(),
            sessions: previous.clone(),
            closed_windows: Vec::new(),
            previous,
            tab_history: HashMap::new(),
            openers: HashMap::new(),
            drawer_width: saved["drawer"]["width"]
                .as_f64()
                .map_or(DRAWER_WIDTH, |width| {
                    width.clamp(DRAWER_MIN_WIDTH, 8192.0) as f32
                }),
            drawer_pinned: saved["drawer"]["pinned"] == true,
            board: saved["board"].clone(),
            settings: saved["settings"].clone(),
            unclean: saved["running"] == true,
            running: true,
            privacy,
            writer,
            persist,
        };
        data.save(false);
        data
    }

    /// Whether shell state must be kept only in memory. Privacy windows do not
    /// write history, bookmarks, board, drawer or session state to the profile.
    fn is_private(privacy: bool) -> bool {
        privacy || servo::opts::get().temporary_storage
    }

    fn save(&self, privacy: bool) {
        if Self::is_private(privacy) || self.privacy {
            return;
        }
        if let Some(sender) = &self.persist {
            let _ = sender.send(
                json!({"history":self.history,"bookmarks":self.bookmarks,"session":self.sessions,
                    "drawer":{"width":self.drawer_width,"pinned":self.drawer_pinned},
                    "board":self.board,"settings":self.settings,"running":self.running}),
            );
        }
    }

    pub(crate) fn remember_window(&mut self, window: &ServoShellWindow) {
        if self.privacy || window.is_privacy() {
            return;
        }
        let platform = window.platform_window();
        let Some(headed) = platform.as_headed_window() else {
            return;
        };
        let chrome = headed.chrome();
        let Some(chrome) = chrome.as_ref() else {
            return;
        };
        let mut tabs = Vec::new();
        let mut selected = 0;
        let mut recovery = Vec::new();
        let active = window.active_webview().map(|view| view.id());
        for id in window.webview_ids() {
            if let Some(view) = window.webview_by_id(id) &&
                let Some(tab) = SavedTab::for_undo(&view)
            {
                if Some(id) == active {
                    selected = tabs.len();
                }
                recovery.push(TabRecovery::capture(chrome, &view, &tab));
                tabs.push(Rc::new(tab));
            }
        }
        // Ctrl+W removes the final view before the window closes. Use only
        // that view. A closing blank tab must not recycle a previous close.
        if tabs.is_empty() &&
            let Some((tab, state)) = chrome.last_tab.take()
        {
            tabs.push(tab);
            recovery.push(state);
        }
        if !tabs
            .iter()
            .any(|tab| matches!(tab.url.scheme(), "file" | "http" | "https"))
        {
            return;
        }
        let lines = chrome.lines.borrow().clone();
        self.closed_windows.push((
            Instant::now(),
            ClosedWindow {
                history: SavedWindow {
                    tabs,
                    selected,
                    lines,
                },
                recovery,
            },
        ));
        if self.closed_windows.len() > 10 {
            self.closed_windows.remove(0);
        }
    }

    pub(crate) fn take_closed_window(&mut self) -> Option<ClosedWindow> {
        self.closed_windows.pop().map(|(_, window)| window)
    }

    pub(crate) fn snapshot(&mut self, windows: &[Rc<ServoShellWindow>], exiting: bool) {
        // A privacy window must not replace the saved session with its own
        // tabs, nor leave them behind when the window closes.
        if self.privacy || windows.iter().any(|window| window.is_privacy()) {
            return;
        }
        let closing_all = windows.iter().all(|window| window.should_close());
        let mut session = Vec::new();
        let mut live = std::collections::HashSet::new();
        for window in windows {
            if window.should_close() && !exiting && !closing_all {
                continue;
            }
            let mut tabs = Vec::new();
            let mut selected = 0;
            let active = window.active_webview().map(|view| view.id());
            for id in window.webview_ids() {
                live.insert(id);
                let Some(entry) = self.tab_history.get(&id) else {
                    // Keep the previous complete snapshot while the first navigation commits.
                    return;
                };
                if let Some(tab) = entry {
                    if Some(id) == active {
                        selected = tabs.len();
                    }
                    tabs.push(tab.clone());
                }
            }
            if !tabs.is_empty() {
                // The arrangement of the tabs into lines is kept by the window's interface.
                let platform_window = window.platform_window();
                let lines = platform_window
                    .as_headed_window()
                    .and_then(|headed| {
                        headed
                            .chrome()
                            .as_ref()
                            .map(|chrome| chrome.lines.borrow().clone())
                    })
                    .unwrap_or_default();
                session.push(SavedWindow {
                    tabs,
                    selected,
                    lines,
                });
            }
        }
        self.tab_history.retain(|id, _| live.contains(id));
        self.openers.retain(|id, _| live.contains(id));
        if self.sessions != session {
            self.sessions = session;
            self.save(false);
        }
    }

    pub(crate) fn finish_writes(&mut self) {
        if self.running {
            self.running = false;
            self.save(false);
        }
        self.persist.take();
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

/// The desktop's colour scheme from the settings portal: 1 dark, 2 light, 0 not known.
static PORTAL_SCHEME: AtomicU32 = AtomicU32::new(0);

/// The theme the system asks for, which winit cannot tell on Wayland or X11.
fn system_theme(window: &ServoShellWindow) -> &'static str {
    match PORTAL_SCHEME.load(Ordering::Relaxed) {
        1 => "dark",
        2 => "light",
        _ => match window.platform_window().theme() {
            servo::Theme::Dark => "dark",
            servo::Theme::Light => "light",
        },
    }
}

/// Follow `org.freedesktop.appearance` `color-scheme` on a thread, waking the shell on a change.
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
fn watch_portal_scheme(proxy: EventLoopProxy<AppEvent>) {
    use zbus::zvariant::{OwnedValue, Value as Variant};

    const NAMESPACE: &str = "org.freedesktop.appearance";
    const KEY: &str = "color-scheme";
    static STARTED: Once = Once::new();

    // `Read` wraps its answer in a second variant, and `SettingChanged` does not.
    fn scheme(value: &Variant) -> u32 {
        match value {
            Variant::U32(scheme) => *scheme,
            Variant::Value(inner) => scheme(inner),
            _ => 0,
        }
    }

    STARTED.call_once(|| {
        let watch = move || -> zbus::Result<()> {
            let connection = zbus::blocking::Connection::session()?;
            let settings = zbus::blocking::Proxy::new(
                &connection,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Settings",
            )?;
            let changes = settings.receive_signal("SettingChanged")?;
            let current: OwnedValue = settings.call("Read", &(NAMESPACE, KEY))?;
            PORTAL_SCHEME.store(scheme(&current), Ordering::Relaxed);
            let _ = proxy.send_event(AppEvent::Waker(None));
            for change in changes {
                let body = change.body();
                let Ok((namespace, key, value)) =
                    body.deserialize::<(String, String, OwnedValue)>()
                else {
                    continue;
                };
                if namespace == NAMESPACE && key == KEY {
                    PORTAL_SCHEME.store(scheme(&value), Ordering::Relaxed);
                    let _ = proxy.send_event(AppEvent::Waker(None));
                }
            }
            Ok(())
        };
        let thread = std::thread::Builder::new().name("Armature theme".into());
        let _ = thread.spawn(move || {
            if let Err(error) = watch() {
                log::debug!("Could not read the system colour scheme: {error}");
            }
        });
    });
}

/// Standard base64, for the `data:` URLs site icons are handed to the interface in.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let bits = u32::from(chunk[0]) << 16 |
            u32::from(chunk.get(1).copied().unwrap_or_default()) << 8 |
            u32::from(chunk.get(2).copied().unwrap_or_default());
        let letter = |shift: u32| ALPHABET[(bits >> shift) as usize & 63] as char;
        encoded.push(letter(18));
        encoded.push(letter(12));
        encoded.push(if chunk.len() > 1 { letter(6) } else { '=' });
        encoded.push(if chunk.len() > 2 { letter(0) } else { '=' });
    }
    encoded
}

/// A site's icon as a 32 px PNG in a `data:` URL. The interface may load nothing from outside
/// itself, and the pixels are re-encoded here, so nothing a site sent reaches it as it came.
fn icon_data_url(icon: &servo::Image) -> Option<String> {
    let pixels: Vec<u8> = match icon.format {
        servo::PixelFormat::K8 => icon.data().iter().flat_map(|&k| [k, k, k, 255]).collect(),
        servo::PixelFormat::KA8 => icon
            .data()
            .chunks_exact(2)
            .flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]])
            .collect(),
        servo::PixelFormat::RGB8 => icon
            .data()
            .chunks_exact(3)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
            .collect(),
        servo::PixelFormat::RGBA8 => icon.data().to_vec(),
        servo::PixelFormat::BGRA8 => icon
            .data()
            .chunks_exact(4)
            .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]])
            .collect(),
    };
    let picture = image::RgbaImage::from_raw(icon.width, icon.height, pixels)?;
    let picture = image::imageops::resize(&picture, 32, 32, image::imageops::FilterType::Triangle);
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", base64(png.get_ref())))
}

pub(super) fn web_url(input: &str) -> Option<Url> {
    let mut url = Url::parse(input).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    // A URL stored in history or recovery must not retain embedded credentials.
    url.set_username("").ok()?;
    url.set_password(None).ok()?;
    Some(url)
}

/// A page that can be bookmarked: a web page, or a local file.
fn bookmark_url(input: &str) -> Option<Url> {
    match Url::parse(input).ok()? {
        url if url.scheme() == "file" => Some(url),
        _ => web_url(input),
    }
}

/// What a finished transfer reports: where the file went, how big it is and when it was done.
fn saved_transfer(path: &std::path::Path, bytes: usize) -> Value {
    let finished = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64);
    json!({
        "status": format!("Saved to {}", path.display()), "active": false, "path": path,
        "bytes": bytes, "finished": finished,
    })
}

/// Hand a file or folder to the desktop's default application for it.
fn open_with_desktop(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let program = "xdg-open";
    if let Err(error) = std::process::Command::new(program).arg(path).spawn() {
        log::warn!("Could not open {}: {error}", path.display());
    }
}

// Available only to regular-window reload and undo in this process. Window
// undo keeps these separate from SavedWindow, disk sessions and the chrome bridge.
struct TabResume {
    url: Url,
    links: Option<servo::FollowedLinks>,
    snapshot: Rc<Cell<Option<String>>>,
    captured_at: std::time::Instant,
}

const TAB_STATE: &str = include_str!("tab_state.js");

impl TabResume {
    fn capture_for_undo(view: &WebView) -> Option<Self> {
        let mut snapshot = Self::capture(view)?;
        snapshot.links = view.capture_followed_links();
        Some(snapshot)
    }

    fn capture(view: &WebView) -> Option<Self> {
        let url = view.url()?;
        if view.has_network_error() ||
            !matches!(url.scheme(), "http" | "https" | "file") ||
            !url.username().is_empty() ||
            url.password().is_some()
        {
            return None;
        }
        let snapshot = Rc::new(Cell::new(None));
        let target = Rc::downgrade(&snapshot);
        // Send before CloseWebView or Reload, without retaining the page. Keep the
        // response as untrusted text, with a hard limit even for modified globals.
        view.evaluate_javascript(
            format!("{TAB_STATE}.call(this, {}, null)", json!(url.as_str())),
            move |result| {
                if let Ok(JSValue::String(data)) = result &&
                    data.len() <= 65536 &&
                    let Some(target) = target.upgrade()
                {
                    target.set(Some(data));
                }
            },
        );
        Some(Self {
            url,
            links: None,
            snapshot,
            captured_at: std::time::Instant::now(),
        })
    }

    fn restore(&mut self, view: &WebView) {
        if view.has_network_error() ||
            view.url().as_ref() != Some(&self.url) ||
            self.captured_at.elapsed() > std::time::Duration::from_secs(600)
        {
            return;
        }
        if let Some(links) = self.links.take() {
            view.restore_followed_links(links);
        }
        let Some(data) = self.snapshot.take() else {
            return;
        };
        // Check again in the target global before any page code can access
        // the data. JSON-quote the text, including any page-supplied syntax.
        let expected = json!(self.url.as_str());
        view.evaluate_javascript(
            format!("if (this.location.href === {expected}) {{ {TAB_STATE}.call(this, {expected}, JSON.parse({})); }}", json!(data)),
            |_| {},
        );
    }
}

/// Ephemeral state is never part of SavedWindow or SavedTab. Only an
/// explicit undo in this process can associate it with a new WebView.
pub(crate) struct ClosedWindow {
    pub(crate) history: SavedWindow,
    recovery: Vec<TabRecovery>,
}

impl ClosedWindow {
    pub(crate) fn open(
        mut self,
        state: &Rc<RunningAppState>,
        platform: Rc<dyn crate::window::PlatformWindow>,
    ) {
        self.history
            .open_with(state, platform, |window, index, view, past| {
                if let Some(recovery) = self.recovery.get_mut(index) &&
                    let Some(headed) = window.platform_window().as_headed_window() &&
                    let Some(chrome) = headed.chrome().as_ref()
                {
                    recovery.restore(chrome, view, past);
                }
            });
    }
}

struct TabRecovery {
    resume: Option<TabResume>,
    previous: Option<TabResume>,
    zoom: f32,
}

impl TabRecovery {
    fn capture(chrome: &Chrome, view: &WebView, history: &SavedTab) -> Self {
        Self {
            resume: TabResume::capture_for_undo(view),
            previous: chrome.take_previous(view, history),
            zoom: view.page_zoom(),
        }
    }

    fn restore(&mut self, chrome: &Chrome, view: &WebView, past: usize) {
        if view.page_zoom() != self.zoom {
            view.set_page_zoom(self.zoom);
        }
        if let Some(snapshot) = self.previous.take() &&
            past > 0
        {
            chrome
                .awaiting_back
                .borrow_mut()
                .insert(view.id(), (past - 1, snapshot));
        }
        if let Some(resume) = self.resume.take() {
            chrome.resuming.borrow_mut().insert(view.id(), resume);
        }
    }
}

struct ClosedTab {
    title: Option<String>,
    closed_at: Instant,
    recovery: TabRecovery,
    id: WebViewId,
    index: Option<usize>,
    selected: bool,
    history: Rc<SavedTab>,
    placement: Value,
}

pub(crate) struct Chrome {
    pub(crate) view: WebView,
    pub(crate) context: Rc<OffscreenRenderingContext>,
    /// The interface has a new frame to paint. Until it does, its last frame is drawn again as it is.
    pub(crate) frame_ready: Rc<Cell<bool>>,
    messages: Rc<Messages>,
    ready: Cell<bool>,
    pub(crate) address_focus_pending: Cell<bool>,
    last_state: RefCell<Value>,
    last_browser: RefCell<Value>,
    visits: RefCell<HashMap<String, String>>,
    last_status: RefCell<Option<String>>,
    validation_visible: Cell<bool>,
    recently_closed: RefCell<Vec<Vec<ClosedTab>>>,
    /// Clear the one-click offer on restore, even if older entries remain.
    undo_offer: Cell<Option<WebViewId>>,
    last_tab: Cell<Option<(Rc<SavedTab>, TabRecovery)>>,
    resuming: RefCell<HashMap<WebViewId, TabResume>>,
    /// A navigation request may be superseded before it enters the pending list.
    preparing: RefCell<HashMap<WebViewId, (Url, usize, TabResume)>>,
    /// One outgoing entry per regular tab. Match both the URL and its exact
    /// history position before carrying it into an explicit undo.
    previous: RefCell<HashMap<WebViewId, (usize, TabResume)>>,
    /// A restored tab may still be showing the page after the draft.
    awaiting_back: RefCell<HashMap<WebViewId, (usize, TabResume)>>,
    /// Where the interface asked to be drawn.
    pub(crate) surface: Cell<Surface>,
    /// The size of the window's content area, which the interface needs to size its surfaces.
    pub(crate) window_size: Cell<(f32, f32)>,
    /// How the interface has arranged this window's tabs into lines. It is opaque to the shell,
    /// which only keeps it with the session.
    pub(crate) lines: RefCell<Value>,
    // Only this active tab can route Ctrl+W to a multi-tab selection.
    pub(crate) selection_owner: Cell<Option<WebViewId>>,
    // The keyboard follows the rendered strip. Keep the creation-order snapshot
    // too so a close or a new tab invalidates stale indices immediately.
    pub(crate) strip_order: RefCell<(Vec<WebViewId>, Vec<WebViewId>)>,
    // Cancellation can only remove the exact addition made by this window.
    fresh_bookmark: RefCell<Option<Value>>,
    removed_bookmark: RefCell<Option<(Instant, usize, Value)>>,
    /// The interface is dragging something and wants to be told where the pointer is until the
    /// button comes up, because the pointer leaves its view as it drags.
    pub(crate) capture: Cell<bool>,
    /// Each tab's site, and its icon as the interface is given it. An entry is dropped when the icon
    /// changes, and made again the next time the tabs are described.
    icons: RefCell<HashMap<servo::WebViewId, (Option<String>, Option<String>)>>,
    transfers: RefCell<Vec<Value>>,
    /// Changes to a transfer, merged into its entry: status, active, and once saved its path and size.
    transfer_events: Receiver<(usize, Value)>,
    transfer_sender: Sender<(usize, Value)>,
    /// Answers to `profile.*` requests, which arrive from the profile data thread.
    profile_replies: Receiver<Value>,
    profile_sender: Sender<Value>,
    proxy: EventLoopProxy<AppEvent>,
    /// Dialogs pages have open, oldest first, each with the number the interface answers it by.
    dialogs: RefCell<Vec<(u64, WebViewId, PageDialog)>>,
    next_dialog: Cell<u64>,
}

impl Chrome {
    pub(crate) fn new(
        state: &RunningAppState,
        window: &Rc<ServoShellWindow>,
        context: Rc<OffscreenRenderingContext>,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Self {
        // Percent encode the bundled document without form encoding's special handling of spaces.
        use std::fmt::Write;
        let mut data = String::from("data:text/html;charset=utf-8,");
        for byte in include_bytes!("chrome.html") {
            write!(data, "%{byte:02X}").expect("writing to a String");
        }
        let messages = Rc::new(Messages::default());
        let frame_ready = Rc::new(Cell::new(true));
        let view = WebViewBuilder::new(state.servo(), context.clone())
            .url(Url::parse(&data).expect("valid chrome data URL"))
            .hidpi_scale_factor(window.platform_window().hidpi_scale_factor())
            .hidden_from_devtools(true)
            .delegate(Rc::new(ChromeDelegate {
                window: Rc::downgrade(window),
                messages: messages.clone(),
                frame_ready: frame_ready.clone(),
            }))
            .build();
        view.show();
        let (transfer_sender, transfer_events) = mpsc::channel();
        let (profile_sender, profile_replies) = mpsc::channel();
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        watch_portal_scheme(proxy.clone());
        Self {
            view,
            frame_ready,
            context,
            messages,
            ready: Cell::new(false),
            address_focus_pending: Cell::new(false),
            last_state: RefCell::new(Value::Null),
            last_browser: RefCell::new(Value::Null),
            visits: RefCell::new(HashMap::new()),
            last_status: RefCell::new(None),
            validation_visible: Cell::new(false),
            recently_closed: RefCell::new(Vec::new()),
            undo_offer: Cell::new(None),
            last_tab: Cell::new(None),
            resuming: RefCell::default(),
            preparing: RefCell::default(),
            previous: RefCell::default(),
            awaiting_back: RefCell::default(),
            surface: Cell::default(),
            window_size: Cell::default(),
            lines: RefCell::new(Value::Null),
            selection_owner: Cell::new(None),
            fresh_bookmark: RefCell::default(),
            removed_bookmark: RefCell::default(),
            strip_order: RefCell::default(),
            capture: Cell::new(false),
            icons: RefCell::new(HashMap::new()),
            transfers: RefCell::new(Vec::new()),
            transfer_events,
            transfer_sender,
            profile_replies,
            profile_sender,
            proxy,
            dialogs: RefCell::new(Vec::new()),
            next_dialog: Cell::new(1),
        }
    }

    pub(crate) fn show_dialog(&self, webview: WebViewId, dialog: PageDialog) {
        let id = self.next_dialog.get();
        self.next_dialog.set(id + 1);
        self.dialogs.borrow_mut().push((id, webview, dialog));
    }

    /// The page withdrew a dialog, for example by navigating away.
    pub(crate) fn hide_dialog(&self, control: EmbedderControlId) {
        self.dialogs
            .borrow_mut()
            .retain(|(_, _, dialog)| dialog.control_id() != Some(control));
    }

    pub(crate) fn dismiss_dialogs_for(&self, webview: WebViewId) {
        self.dialogs
            .borrow_mut()
            .retain(|(_, view, _)| *view != webview);
    }

    /// Whether the tab has a modal dialog open, which holds back input to its page.
    pub(crate) fn has_modal_dialog(&self, webview: WebViewId) -> bool {
        self.dialogs
            .borrow()
            .iter()
            .any(|(_, view, dialog)| *view == webview && dialog.is_modal())
    }

    /// Whether the tab has a popup open, such as a `<select>` list.
    pub(crate) fn has_popup(&self, webview: WebViewId) -> bool {
        self.dialogs
            .borrow()
            .iter()
            .any(|(_, view, dialog)| *view == webview && dialog.is_popup())
    }

    /// Whether the interface is showing something for a page that needs the keyboard. A
    /// permission request does not take it from the page.
    pub(crate) fn has_dialog(&self, webview: WebViewId) -> bool {
        self.dialogs.borrow().iter().any(|(_, view, dialog)| {
            *view == webview && !matches!(dialog, PageDialog::Permission(_))
        })
    }

    fn answer_dialog(&self, response: &Value) {
        let Some(id) = response["id"].as_u64() else {
            return;
        };
        let mut dialogs = self.dialogs.borrow_mut();
        if let Some(index) = dialogs.iter().position(|(number, ..)| *number == id) {
            let (number, view, dialog) = dialogs.remove(index);
            drop(dialogs);
            if let Some(dialog) = dialog.respond(response) {
                self.dialogs
                    .borrow_mut()
                    .insert(index, (number, view, dialog));
            }
        }
    }

    pub(crate) fn tick(&self, window: &Rc<ServoShellWindow>, state: &Rc<RunningAppState>) {
        let keep = |id: &WebViewId, entry: &mut (usize, TabResume)| {
            entry.1.captured_at.elapsed() <= std::time::Duration::from_secs(600) &&
                window.webview_by_id(*id).is_some()
        };
        self.preparing.borrow_mut().retain(|id, (_, _, resume)| {
            resume.captured_at.elapsed() < std::time::Duration::from_secs(5) &&
                window.webview_by_id(*id).is_some()
        });
        self.previous.borrow_mut().retain(keep);
        self.awaiting_back.borrow_mut().retain(keep);
        self.resuming.borrow_mut().retain(|id, resume| {
            let Some(view) = window.webview_by_id(*id) else {
                return false;
            };
            if resume.captured_at.elapsed() > std::time::Duration::from_secs(600) {
                return false;
            }
            if view.load_status() != LoadStatus::Complete {
                return true;
            }
            resume.restore(&view);
            false
        });
        for request in self.messages.requests.take() {
            self.handle_request(window, state, request);
        }
        // The inline script can announce readiness before the constellation activates its
        // pipeline. Wait until the WebView has finished loading before evaluating a reply.
        if !self.ready.get() || self.view.load_status() != LoadStatus::Complete {
            return;
        }
        let active = window.active_webview().map(|view| view.id());
        let status = window.active_webview().and_then(|view| view.status_text());
        if *self.last_status.borrow() != status {
            self.deliver("updateStatus", &json!(status));
            self.last_status.replace(status);
        }
        let openers = state.browser_data.borrow().openers.clone();
        // Dropping a dialog whose tab closed gives the page its default answer. A popup closes
        // when its tab stops being the active one.
        self.dialogs.borrow_mut().retain(|(_, view, dialog)| {
            window.webview_by_id(*view).is_some() && (!dialog.is_popup() || Some(*view) == active)
        });
        let open = mem::take(&mut *self.dialogs.borrow_mut());
        let open: Vec<_> = open
            .into_iter()
            .filter_map(|(number, view, dialog)| Some((number, view, dialog.poll()?)))
            .collect();
        self.dialogs.borrow_mut().splice(0..0, open);
        let dialogs = self.dialogs.borrow();
        let tabs: Vec<_> = window.webviews().into_iter().map(|(id, view)| {
            let host = view.url().and_then(|url| url.host_str().map(str::to_owned));
            let mut icons = self.icons.borrow_mut();
            let icon = icons.entry(id).or_insert_with(|| {
                (host.clone(), view.favicon().and_then(|icon| icon_data_url(&icon)))
            });
            // The engine keeps the last site's icon after a move to a site without one.
            if icon.0 != host {
                *icon = (host, None);
            }
            let icon = icon.1.clone();
            drop(icons);
            let dialog = dialogs.iter().find(|(_, view, _)| *view == id).map(|(number, _, dialog)| {
                let mut description = dialog.describe();
                description["id"] = json!(number);
                description
            });
            json!({
                "dialog": dialog,
                "id": id.to_string(),
                "active": Some(id) == active,
                "url": view.url().map(|url| url.to_string()),
                "title": view.page_title(),
                "loading": view.pending_navigation().is_some() || matches!(view.load_status(), LoadStatus::Started | LoadStatus::HeadParsed),
                "pending": view.pending_navigation().map(|mut url| {
                    // Pending text is a destination, not the identity of the current page.
                    if matches!(url.scheme(), "http" | "https") {
                        let _ = url.set_username("");
                        let _ = url.set_password(None);
                        url.to_string()
                    } else {
                        format!("{}:", url.scheme())
                    }
                }),
                "back": view.can_go_back(),
                "forward": view.can_go_forward(),
                "opener": openers.get(&id).map(|opener| opener.to_string()),
                "icon": icon,
            })
        }).collect();
        drop(dialogs);
        for (index, patch) in self.transfer_events.try_iter() {
            if let (Some(transfer), Some(patch)) = (
                self.transfers.borrow_mut().get_mut(index),
                patch.as_object(),
            ) {
                for (key, value) in patch {
                    transfer[key] = value.clone();
                }
            }
        }
        let current = json!(tabs);
        self.icons
            .borrow_mut()
            .retain(|id, _| window.webview_by_id(*id).is_some());
        if *self.last_state.borrow() != current {
            self.deliver("updateChrome", &current);
            self.last_state.replace(current.clone());
        }
        if self.address_focus_pending.take() {
            self.view
                .evaluate_javascript("window.focusNewTab()", |_| {});
        }
        self.update_browser(window, state, &current);
        for reply in self.messages.replies.take() {
            self.deliver("finishChromeRequest", &reply);
        }
        for reply in self.profile_replies.try_iter() {
            self.deliver("finishChromeRequest", &reply);
        }
    }

    pub(crate) fn show_validation_error(
        &self,
        message: String,
        field: Option<[f32; 4]>,
        zoom: f32,
    ) {
        if self.ready.get() {
            self.validation_visible.set(true);
            self.deliver(
                "reportValidation",
                &json!({"message": message, "field": field, "zoom": zoom}),
            );
        }
    }

    pub(crate) fn dismiss_validation_error(&self) {
        if self.validation_visible.replace(false) {
            self.deliver("reportValidation", &Value::Null);
        }
    }

    fn deliver(&self, receiver: &'static str, message: &Value) {
        let encoded = json!(message.to_string());
        self.view.evaluate_javascript(
            format!("window.{receiver}(JSON.parse({encoded}))"),
            move |result| {
                if let Err(error) = result {
                    log::warn!("Could not deliver {receiver} to web chrome: {error:?}");
                }
            },
        );
    }

    fn update_browser(&self, window: &ServoShellWindow, state: &RunningAppState, tabs: &Value) {
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        let profile_data = super::profile::available();
        #[cfg(not(all(target_os = "linux", not(target_env = "ohos"))))]
        let profile_data = false;

        let mut data = state.browser_data.borrow_mut();
        let mut visits = self.visits.borrow_mut();
        let mut changed = false;
        let privacy = window.is_privacy();
        let tabs = tabs.as_array().map(Vec::as_slice).unwrap_or_default();
        visits.retain(|id, _| tabs.iter().any(|tab| tab["id"].as_str() == Some(id)));
        for tab in tabs {
            let (Some(id), Some(url)) = (tab["id"].as_str(), tab["url"].as_str().and_then(web_url))
            else {
                continue;
            };
            if privacy {
                continue;
            }
            if tab["loading"] == true {
                continue;
            }
            let url = url.to_string();
            if visits.get(id) != Some(&url) {
                visits.insert(id.to_owned(), url.clone());
                data.history.retain(|entry| entry["url"] != url);
                data.history
                    .insert(0, json!({"url":url,"title":tab["title"]}));
                data.history.truncate(100);
                changed = true;
            }
        }
        if changed {
            data.save(privacy);
        }
        let page = window.active_webview().and_then(|view| view.url());
        let url = page.as_ref().and_then(|url| web_url(url.as_str()));
        let bookmark = page.as_ref().and_then(|url| bookmark_url(url.as_str()));
        let closed = self.recently_closed.borrow();
        let closed_urls: Vec<_> = closed
            .iter()
            .rev()
            .flatten()
            .filter(|tab| matches!(tab.history.url.scheme(), "http" | "https"))
            .map(|tab| tab.history.url.as_str())
            .take(20)
            .collect();
        let current = json!({
            "privacy":privacy, "history":data.history, "bookmarks":data.bookmarks,
            "origin":url.as_ref().map(|url|url.origin().ascii_serialization()),
            "scheme":url.as_ref().map(Url::scheme),
            "networkError":window.active_webview().is_some_and(|view| view.has_network_error()),
            "canReopenWindow":!privacy && !data.closed_windows.is_empty(),
            "zoom":window.active_webview().map(|view| (view.page_zoom() * 100.0).round() as u32),
            "canBookmark":!privacy && bookmark.is_some(),
            "bookmarked":bookmark.is_some_and(|url| data.bookmarks.iter().any(|item|item["url"]==url.as_str())),
            "downloads":*self.transfers.borrow(),
            "profileData":profile_data,
            "canRestore":!data.previous.is_empty(),
            "unclean":data.unclean && !data.previous.is_empty(), "canReopen":!closed.is_empty(),
            "reopenCount":closed.last().map_or(0, Vec::len),
            "reopenTitle":closed.last().and_then(|tabs| match tabs.as_slice() {
                [tab] => tab.title.as_deref().filter(|title| *title != tab.history.url.as_str()),
                _ => None,
            }),
            "reopenBatch":self.undo_offer.get().map(|id| id.to_string()),
            "window":[self.window_size.get().0.round(), self.window_size.get().1.round()],
            "drawer":{"width":data.drawer_width, "pinned":data.drawer_pinned},
            "lines":*self.lines.borrow(),
            "board":data.board,
            "settings":data.settings,
            "systemTheme":system_theme(window),
            "closed":closed_urls,
            "previous":{"windows":data.previous.len(),
                "tabs":data.previous.iter().map(|window| window.tabs.len()).sum::<usize>()},
        });
        if *self.last_browser.borrow() != current {
            self.deliver("updateBrowser", &current);
            self.last_browser.replace(current);
        }
    }

    fn remember_closed(&self, tabs: Vec<ClosedTab>) {
        if tabs.is_empty() {
            return;
        }
        let mut closed = self.recently_closed.borrow_mut();
        self.undo_offer.set(Some(tabs[0].id));
        closed.push(tabs);
        // Keep the most recent action intact even when it alone exceeds the usual limit.
        while closed.len() > 1 && closed.iter().map(Vec::len).sum::<usize>() > 20 {
            closed.remove(0);
        }
    }

    fn can_resume(&self, view: &WebView, window: &ServoShellWindow) -> bool {
        !window.is_privacy() && self.strip_order.borrow().1.contains(&view.id())
    }

    pub(crate) fn prepare_navigation(
        &self,
        view: &WebView,
        window: &ServoShellWindow,
        destination: &Url,
    ) {
        self.preparing.borrow_mut().remove(&view.id());
        if !self.can_resume(view, window) ||
            !matches!(destination.scheme(), "http" | "https" | "file") ||
            !destination.username().is_empty() ||
            destination.password().is_some()
        {
            return;
        }
        // Queue evaluation before the approval response on the same channel.
        // Otherwise a fast local load can replace the outgoing document before
        // the pending notification reaches us. Never wait for page script.
        if let Some(snapshot) = TabResume::capture(view) {
            let (_, index) = view.navigation_history();
            self.preparing
                .borrow_mut()
                .insert(view.id(), (destination.clone(), index, snapshot));
        }
    }

    pub(crate) fn leaving_page(&self, view: &WebView, window: &ServoShellWindow) {
        if !self.can_resume(view, window) {
            return;
        }
        let Some(destination) = view.pending_navigation() else {
            return;
        };
        let id = view.id();
        let prepared = self.preparing.borrow_mut().remove(&id);
        if self
            .awaiting_back
            .borrow()
            .get(&id)
            .is_some_and(|(_, entry)| entry.url == destination)
        {
            return;
        }
        self.awaiting_back.borrow_mut().remove(&id);
        self.previous.borrow_mut().remove(&id);
        if !matches!(destination.scheme(), "http" | "https" | "file") {
            return;
        }
        // Browser-initiated loads may not have had an approval request.
        let (_, index) = view.navigation_history();
        let snapshot = prepared
            .filter(|(target, position, state)| {
                *target == destination &&
                    *position == index &&
                    view.url().as_ref() == Some(&state.url)
            })
            .map(|(_, _, state)| state)
            .or_else(|| TabResume::capture(view));
        if let Some(snapshot) = snapshot {
            self.previous.borrow_mut().insert(id, (index, snapshot));
        }
    }

    pub(crate) fn history_changed(&self, id: WebViewId, entries: &[Url], current: usize) {
        let mut waiting = self.awaiting_back.borrow_mut();
        let Some((index, snapshot)) = waiting.get(&id) else {
            return;
        };
        // On traversal to an evicted entry the history cursor can move
        // before the replacement pipeline is ready. Its first projection
        // reports the outgoing URL at both positions. Wait for the real URL.
        if current == *index && entries.get(current) == entries.get(current + 1) {
            return;
        }
        if entries.get(*index) != Some(&snapshot.url) || current > *index + 1 {
            waiting.remove(&id);
        } else if current == *index &&
            let Some((_, snapshot)) = waiting.remove(&id)
        {
            self.resuming.borrow_mut().insert(id, snapshot);
        }
    }

    fn take_previous(&self, view: &WebView, history: &SavedTab) -> Option<TabResume> {
        let (index, snapshot) = self
            .previous
            .borrow_mut()
            .remove(&view.id())
            .or_else(|| self.awaiting_back.borrow_mut().remove(&view.id()))?;
        let (entries, current) = view.navigation_history();
        (current == index + 1 &&
            entries.get(index) == Some(&snapshot.url) &&
            history.past.last() == Some(&snapshot.url))
        .then_some(snapshot)
    }

    pub(crate) fn record_closed(&self, view: &WebView, window: &ServoShellWindow) {
        if window.is_privacy() {
            return;
        }
        let Some(history) = SavedTab::for_undo(view) else {
            return;
        };
        if !matches!(history.url.scheme(), "file" | "http" | "https") {
            return;
        }
        let history = Rc::new(history);
        let recovery = TabRecovery::capture(self, view, &history);
        if window.webview_ids().len() == 1 {
            self.last_tab.set(Some((history, recovery)));
            return;
        }
        self.remember_closed(vec![ClosedTab {
            title: view
                .page_title()
                .map(|title| title.chars().take(128).collect()),
            closed_at: Instant::now(),
            recovery,
            id: view.id(),
            index: window.webview_ids().iter().position(|id| *id == view.id()),
            selected: true,
            history,
            placement: Value::Null,
        }]);
    }

    pub(crate) fn reload(&self, view: &WebView) {
        // The snapshot request and reload reach the old document in order.
        // WebView::reload marks the load Started synchronously so tick waits
        // for the new document before consuming this one-shot snapshot.
        if self.last_browser.borrow()["privacy"] == false &&
            !self.strip_order.borrow().1.is_empty() &&
            view.load_status() == LoadStatus::Complete &&
            view.pending_navigation().is_none() &&
            let Some(resume) = TabResume::capture_for_undo(view)
        {
            self.resuming.borrow_mut().insert(view.id(), resume);
        }
        view.reload();
    }

    fn close_tabs(
        &self,
        window: &Rc<ServoShellWindow>,
        state: &Rc<RunningAppState>,
        request: &Value,
    ) {
        let Some(targets) = request["tabs"].as_object() else {
            return;
        };
        let active = window.active_webview().map(|view| view.id());
        let ids = window.webview_ids();
        let mut closed = Vec::new();
        let mut remove = Vec::new();
        for (index, id) in ids.iter().copied().enumerate() {
            let Some(placement) = targets.get(&id.to_string()) else {
                continue;
            };
            remove.push(id);
            if window.is_privacy() {
                continue;
            }
            if let Some(view) = window.webview_by_id(id) &&
                let Some(history) = SavedTab::for_undo(&view)
            {
                closed.push(ClosedTab {
                    title: view
                        .page_title()
                        .map(|title| title.chars().take(128).collect()),
                    closed_at: Instant::now(),
                    recovery: TabRecovery::capture(self, &view, &history),
                    id,
                    index: Some(index),
                    selected: Some(id) == active,
                    history: Rc::new(history),
                    placement: placement.clone(),
                });
            }
        }
        if remove.is_empty() {
            return;
        }
        // Leave the user a window in which to undo closing the last group.
        if remove.len() == ids.len() {
            Self::open_tab(
                window,
                state,
                Url::parse("servo:newtab").expect("valid new tab URL"),
            );
        } else if let Some(active) = active &&
            remove.contains(&active)
        {
            // Pick once, before any removal invalidates the published strip
            // order. Prefer the next visible survivor, then walk left.
            let order = self.strip_order.borrow();
            if order.0 == ids &&
                let Some(index) = order.1.iter().position(|id| *id == active) &&
                let Some(next) = order.1[index + 1..]
                    .iter()
                    .chain(order.1[..index].iter().rev())
                    .find(|id| !targets.contains_key(&id.to_string()))
            {
                window.activate_webview(*next);
            }
        }
        self.remember_closed(closed);
        for id in remove {
            window.remove_webview(id);
        }
        // A range selected with the pointer leaves keyboard ownership in
        // the strip. When the selection closes, return it to the surviving
        // page, just as a direct tab activation does. A new tab keeps its
        // address editor, and background closes leave focus alone.
        if let Some(view) = window.active_webview() &&
            active != Some(view.id()) &&
            ids.contains(&view.id())
        {
            focus_page(window);
        }
    }

    pub(crate) fn reopen_latest(&self, window: &Rc<ServoShellWindow>, state: &Rc<RunningAppState>) {
        if window.is_privacy() {
            return;
        }
        if state
            .browser_data
            .borrow()
            .closed_windows
            .last()
            .is_some_and(|(when, _)| {
                self.recently_closed
                    .borrow()
                    .last()
                    .and_then(|tabs| tabs.first())
                    .is_none_or(|tab| *when > tab.closed_at)
            })
        {
            window.queue_user_interface_command(UserInterfaceCommand::RestoreWindow);
        } else {
            self.reopen_tab(window, state);
        }
    }

    fn reopen_tab(&self, window: &Rc<ServoShellWindow>, state: &Rc<RunningAppState>) {
        let Some(tabs) = self.recently_closed.borrow_mut().pop() else {
            return;
        };
        self.undo_offer.set(None);
        let mut selected = window.active_webview().map(|view| view.id());
        let mut restored = Vec::new();
        for mut tab in tabs {
            use crate::window::TopLevelWebViewCreationRequest;
            let past = tab.history.past.len();
            let creation = TopLevelWebViewCreationRequest::Restored(tab.history);
            let view = window.create_toplevel_webview(state.clone(), creation);
            tab.recovery.restore(self, &view, past);
            if tab.selected || selected.is_none() {
                selected = Some(view.id());
            }
            if let Some(index) = tab.index {
                // Creation appends each view. Put it back between surviving neighbors.
                let mut collection = window.webview_collection.borrow_mut();
                if index < collection.creation_order.len() {
                    collection.creation_order[index..].rotate_right(1);
                }
            }
            restored.push(json!({
                "old": tab.id.to_string(),
                "id": view.id().to_string(),
                "placement": tab.placement,
            }));
        }
        if let Some(id) = selected {
            window.activate_webview(id);
            // The button that reopened a tab can still own keyboard
            // routing even if the page restored its focused editor.
            if !self.strip_order.borrow().1.is_empty() {
                focus_page(window);
            }
        }
        if !restored.is_empty() {
            self.deliver("restoreTabPlacements", &json!(restored));
        }
    }

    fn open_tab(window: &Rc<ServoShellWindow>, state: &Rc<RunningAppState>, url: Url) {
        window.create_and_activate_toplevel_webview(
            state.clone(),
            crate::window::TopLevelWebViewCreationRequest::WithUrl(url),
        );
    }

    pub(crate) fn open_panel(&self, name: &str) {
        self.view
            .evaluate_javascript(format!("window.openBrowserPanel({})", json!(name)), |_| {});
    }

    fn download(&self, state: &RunningAppState, input: &str) {
        let (Some(url), Some(directory)) = (web_url(input), dirs::download_dir()) else {
            return;
        };
        let file_name = url
            .path_segments()
            .and_then(|parts| parts.last())
            .filter(|name| !name.is_empty() && !matches!(*name, "." | ".."))
            .unwrap_or("download")
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .take(120)
            .collect::<String>();
        let index = self.transfers.borrow().len();
        self.transfers.borrow_mut().push(json!({
            "name": file_name, "status":"Starting", "active":true, "url":url.as_str(),
        }));
        let sender = self.transfer_sender.clone();
        let proxy = self.proxy.clone();
        let (tx, rx) = mpsc::channel::<servo::DownloadEvent>();
        let worker = std::thread::Builder::new()
            .name("Armature download".into())
            .spawn(move || {
                let notify = |patch: Value| {
                    let _ = sender.send((index, patch));
                    let _ = proxy.send_event(AppEvent::Waker(None));
                };
                let mut bytes = 0usize;
                let result = (|| -> Result<PathBuf, String> {
                    let mut file =
                        tempfile::NamedTempFile::new_in(&directory).map_err(|e| e.to_string())?;
                    let mut last_update = std::time::Instant::now();
                    loop {
                        match rx.recv().map_err(|_| "Transfer interrupted")? {
                            servo::DownloadEvent::Data(chunk) => {
                                file.write_all(&chunk).map_err(|e| e.to_string())?;
                                bytes += chunk.len();
                                if last_update.elapsed() >= std::time::Duration::from_millis(150) {
                                    notify(json!({
                                        "status": format!("{:.1} MB received", bytes as f64 / 1_000_000.0),
                                        "active": true,
                                    }));
                                    last_update = std::time::Instant::now();
                                }
                            },
                            servo::DownloadEvent::Finished(result) => {
                                result?;
                                break;
                            },
                        }
                    }
                    for suffix in 0..1000 {
                        let name = if suffix == 0 {
                            file_name.clone()
                        } else {
                            format!("{suffix}-{file_name}")
                        };
                        let path = directory.join(name);
                        match file.persist_noclobber(&path) {
                            Ok(_) => return Ok(path),
                            Err(error)
                                if error.error.kind() == std::io::ErrorKind::AlreadyExists =>
                            {
                                file = error.file
                            },
                            Err(error) => return Err(error.error.to_string()),
                        }
                    }
                    Err("No unused filename".to_owned())
                })();
                notify(match result {
                    Ok(path) => saved_transfer(&path, bytes),
                    Err(error) => json!({"status": format!("Failed: {error}"), "active": false}),
                });
            });
        if let Err(error) = worker {
            self.transfers.borrow_mut()[index]["status"] = json!(format!("Failed: {error}"));
            self.transfers.borrow_mut()[index]["active"] = json!(false);
            return;
        }
        state.servo().network_manager().download(url, move |event| {
            let _ = tx.send(event);
        });
    }

    fn save_page(&self, view: &WebView) {
        let Some(directory) = dirs::download_dir() else {
            return;
        };
        let name = view
            .page_title()
            .unwrap_or_else(|| "Armature page".into())
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .take(80)
            .collect::<String>();
        let name = if name.trim().is_empty() {
            "Armature page".to_owned()
        } else {
            name
        };
        let index = self.transfers.borrow().len();
        self.transfers
            .borrow_mut()
            .push(json!({"name":format!("{name}.html"),"status":"Saving","active":true}));
        let sender = self.transfer_sender.clone();
        let proxy = self.proxy.clone();
        view.evaluate_javascript(
            "new XMLSerializer().serializeToString(document)",
            move |result| {
                let finish = move |patch| {
                    let _ = sender.send((index, patch));
                    let _ = proxy.send_event(AppEvent::Waker(None));
                };
                let Ok(JSValue::String(html)) = result else {
                    finish(json!({"status": "Could not read the page", "active": false}));
                    return;
                };
                std::thread::spawn(move || {
                    let result = (|| -> std::io::Result<PathBuf> {
                        for suffix in 0..1000 {
                            let file_name = if suffix == 0 {
                                format!("{name}.html")
                            } else {
                                format!("{name} ({suffix}).html")
                            };
                            let path = directory.join(file_name);
                            match OpenOptions::new().write(true).create_new(true).open(&path) {
                                Ok(mut file) => {
                                    if let Err(error) = file.write_all(html.as_bytes()) {
                                        drop(file);
                                        let _ = fs::remove_file(&path);
                                        return Err(error);
                                    }
                                    return Ok(path);
                                },
                                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                                },
                                Err(error) => return Err(error),
                            }
                        }
                        Err(std::io::Error::other("No unused filename"))
                    })();
                    finish(match result {
                        Ok(path) => saved_transfer(&path, html.len()),
                        Err(error) => {
                            json!({"status": format!("Save failed: {error}"), "active": false})
                        },
                    });
                });
            },
        );
    }

    fn handle_request(
        &self,
        window: &Rc<ServoShellWindow>,
        state: &Rc<RunningAppState>,
        request: Value,
    ) {
        match request["op"].as_str() {
            Some("ready") => self.ready.set(true),
            #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
            Some(op) if op.starts_with("profile.") => {
                let id = request["id"].clone();
                let sender = self.profile_sender.clone();
                let proxy = self.proxy.clone();
                super::profile::handle(
                    op,
                    &request,
                    Box::new(move |result| {
                        let reply = match result {
                            Ok(value) => json!({ "id": id, "result": value }),
                            Err(error) => json!({ "id": id, "error": error }),
                        };
                        let _ = sender.send(reply);
                        let _ = proxy.send_event(AppEvent::Waker(None));
                    }),
                );
            },
            Some("navigate") => {
                if let Some(url) = request["url"].as_str() {
                    focus_page(window);
                    window.queue_user_interface_command(UserInterfaceCommand::Go(url.to_owned()));
                }
            },
            Some("drawer") => {
                let mut data = state.browser_data.borrow_mut();
                if let Some(width) = request["width"].as_f64() {
                    data.drawer_width = width.clamp(DRAWER_MIN_WIDTH, 8192.0) as f32;
                }
                data.drawer_pinned = request["pinned"] == true;
                data.save(window.is_privacy());
            },
            Some("tabSelection") => {
                self.selection_owner
                    .set(target_view(window, &request["tab"]).map(|view| view.id()));
            },
            Some("tabOrder") => {
                let all = window.webview_ids();
                let mut by_id: HashMap<_, _> = all.iter().map(|id| (id.to_string(), *id)).collect();
                let visible = request["visible"]
                    .as_array()
                    .and_then(|list| {
                        list.iter()
                            .map(|entry| by_id.remove(entry.as_str()?))
                            .collect::<Option<Vec<_>>>()
                    })
                    .unwrap_or_default();
                if request["count"].as_u64() == Some(all.len() as u64) {
                    self.strip_order.replace((all, visible));
                }
            },
            Some("lines") => {
                self.lines.replace(request["data"].clone());
                // The arrangement is saved with the session, so the session has changed.
                window.set_needs_update();
            },
            Some("board") => {
                let mut data = state.browser_data.borrow_mut();
                data.board = request["data"].clone();
                data.save(window.is_privacy());
            },
            Some("settings") => {
                let mut data = state.browser_data.borrow_mut();
                if data.settings != request["data"] && request["data"].to_string().len() <= 65536 {
                    data.settings = request["data"].clone();
                    data.save(window.is_privacy());
                }
            },
            Some("pageScheme") => {
                let scheme = match request["scheme"].as_str() {
                    Some("dark") => Some(servo::Theme::Dark),
                    Some("light") => Some(servo::Theme::Light),
                    _ => None,
                };
                if let Some(headed) = window.platform_window().as_headed_window() {
                    headed.set_page_scheme(window, scheme);
                }
            },
            Some("capture") => self.capture.set(true),
            Some("release") => self.capture.set(false),
            Some("surface") => {
                let surface = Surface::from_request(&request);
                if self.surface.replace(surface) != surface {
                    window.set_needs_repaint();
                }
            },
            Some("openTab") => {
                if let Some(input) = request["url"].as_str() &&
                    let Some(url) = crate::parser::location_bar_input_to_url(
                        input,
                        &state.servoshell_preferences.searchpage,
                    )
                {
                    Self::open_tab(window, state, url.into_url());
                    focus_page(window);
                }
            },
            Some("fullscreen") => {
                if let Some(headed) = window.platform_window().as_headed_window() {
                    headed.toggle_browser_fullscreen();
                }
            },
            Some(op @ ("resetZoom" | "zoomIn" | "zoomOut")) => {
                if let Some(view) = window.active_webview() {
                    view.set_page_zoom(match op {
                        "zoomIn" => view.page_zoom() + 0.1,
                        "zoomOut" => view.page_zoom() - 0.1,
                        _ => 1.0,
                    });
                    window.set_needs_update();
                }
            },
            Some("tabHistory") => {
                let mut items = Vec::new();
                if let Some(view) = window.active_webview() &&
                    request["tab"] == view.id().to_string()
                {
                    let (urls, current) = view.navigation_history();
                    let back = request["direction"] == "back";
                    for step in 1..=15 {
                        let index = if back {
                            current.checked_sub(step)
                        } else {
                            current.checked_add(step)
                        };
                        let Some((index, url)) =
                            index.and_then(|i| urls.get(i).map(|url| (i, url)))
                        else {
                            break;
                        };
                        if let Some(url) = bookmark_url(url.as_str()) {
                            items.push(json!({"index": index, "url": url, "current": current}));
                        }
                    }
                }
                self.messages
                    .replies
                    .borrow_mut()
                    .push(json!({"id": request["id"], "result": items}));
            },
            Some("traverseTab") => {
                if let Some(view) = window.active_webview() &&
                    request["tab"] == view.id().to_string() &&
                    let Some(index) = request["index"]
                        .as_u64()
                        .and_then(|i| usize::try_from(i).ok())
                {
                    let (urls, current) = view.navigation_history();
                    if request["current"] != current ||
                        index == current ||
                        !urls
                            .get(index)
                            .and_then(|url| bookmark_url(url.as_str()))
                            .is_some_and(|url| request["url"] == url.as_str())
                    {
                        return;
                    }
                    if index < current {
                        view.go_back(current - index);
                    } else {
                        view.go_forward(index - current);
                    }
                    focus_page(window);
                }
            },
            Some("otherTabs") => {
                let mut tabs = Vec::new();
                // Never transfer tab titles, URLs or focus between private and regular windows.
                if !window.is_privacy() {
                    for (number, other) in state
                        .windows()
                        .iter()
                        .filter(|other| {
                            !other.should_close() &&
                                !other.is_privacy() &&
                                other.id() != window.id()
                        })
                        .enumerate()
                    {
                        for (id, view) in other.webviews() {
                            tabs.push(json!({"id":id.to_string(), "window":number+1,
                                "url":view.url().map(|url|url.to_string()), "title":view.page_title()}));
                        }
                    }
                }
                self.messages
                    .replies
                    .borrow_mut()
                    .push(json!({"id":request["id"], "result":tabs}));
            },
            Some("switchWindowTab") if !window.is_privacy() => {
                let mut selected = false;
                for other in state.windows().iter() {
                    if other.id() == window.id() || other.is_privacy() || other.should_close() {
                        continue;
                    }
                    if let Some(view) = target_view(other, &request["tab"]) &&
                        let Some(headed) = other.platform_window().as_headed_window()
                    {
                        other.activate_webview(view.id());
                        focus_page(other);
                        let target = headed.winit_window();
                        if target.is_minimized() == Some(true) {
                            target.set_minimized(false);
                        }
                        target.focus_window();
                        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
                        if let Some(source) = window.platform_window().as_headed_window() {
                            request_activation(source.winit_window(), target, true);
                        }
                        selected = true;
                        break;
                    }
                }
                if request["id"].is_number() {
                    self.messages
                        .replies
                        .borrow_mut()
                        .push(json!({"id":request["id"],"result":selected}));
                }
            },
            Some("windowHasFocus") => {
                let focused = window
                    .platform_window()
                    .as_headed_window()
                    .is_some_and(|headed| headed.winit_window().has_focus());
                self.messages
                    .replies
                    .borrow_mut()
                    .push(json!({"id":request["id"],"result":focused}));
            },
            Some("copyBookmarkAddress") => {
                let mut copied = false;
                if !window.is_privacy() &&
                    let Some(url) = request["url"].as_str().and_then(bookmark_url) &&
                    state
                        .browser_data
                        .borrow()
                        .bookmarks
                        .iter()
                        .any(|entry| entry["url"] == url.as_str()) &&
                    let Some(view) = window.active_webview()
                {
                    view.clipboard_delegate().set_text(view, url.to_string());
                    copied = true;
                }
                self.messages
                    .replies
                    .borrow_mut()
                    .push(json!({"id":request["id"],"result":copied}));
            },
            Some("removeSavedBookmark") => {
                if !window.is_privacy() &&
                    let Some(url) = request["url"].as_str().and_then(bookmark_url)
                {
                    let mut data = state.browser_data.borrow_mut();
                    if let Some(index) = data
                        .bookmarks
                        .iter()
                        .position(|entry| entry["url"] == url.as_str())
                    {
                        let removed = data.bookmarks.remove(index);
                        self.removed_bookmark
                            .replace(Some((Instant::now(), index, removed)));
                        data.save(false);
                    }
                }
            },
            Some("restoreBookmark") if !window.is_privacy() => {
                if let Some((when, index, removed)) = self.removed_bookmark.take() &&
                    when.elapsed() < std::time::Duration::from_secs(60) &&
                    request["url"] == removed["url"]
                {
                    let mut data = state.browser_data.borrow_mut();
                    if !data
                        .bookmarks
                        .iter()
                        .any(|entry| entry["url"] == removed["url"])
                    {
                        let index = index.min(data.bookmarks.len());
                        data.bookmarks.insert(index, removed);
                        data.save(false);
                    }
                }
            },
            Some("renameBookmark") => {
                if !window.is_privacy() &&
                    let Some(url) = request["url"].as_str().and_then(bookmark_url) &&
                    let Some(title) = request["title"].as_str().map(str::trim) &&
                    !title.is_empty()
                {
                    let mut data = state.browser_data.borrow_mut();
                    if let Some(item) = data
                        .bookmarks
                        .iter_mut()
                        .find(|entry| entry["url"] == url.as_str())
                    {
                        item["title"] = json!(title.chars().take(512).collect::<String>());
                        data.save(false);
                    }
                }
            },
            Some("bookmark") => {
                // Bookmarks are profile data, so a privacy window cannot add to them.
                if window.is_privacy() {
                    return;
                }
                if let Some(view) = window.active_webview() &&
                    let Some(url) = view.url().and_then(|url| bookmark_url(url.as_str()))
                {
                    if ["add", "remove"]
                        .iter()
                        .any(|key| !request[*key].is_null() && request[*key] != url.as_str())
                    {
                        return;
                    }
                    let mut data = state.browser_data.borrow_mut();
                    let fresh = self.fresh_bookmark.take();
                    if let Some(index) = data
                        .bookmarks
                        .iter()
                        .position(|item| item["url"] == url.as_str())
                    {
                        if request["add"].is_null() &&
                            (request["cancel"] != true ||
                                fresh.as_ref() == data.bookmarks.get(index))
                        {
                            data.bookmarks.remove(index);
                        }
                    } else if request["remove"].is_null() {
                        let entry = json!({"url":url.as_str(),"title":view.page_title()});
                        if !request["add"].is_null() {
                            self.fresh_bookmark.replace(Some(entry.clone()));
                        }
                        data.bookmarks.insert(0, entry);
                    }
                    data.save(false);
                }
            },
            Some("newPrivacyWindow") => {
                window.queue_user_interface_command(UserInterfaceCommand::NewPrivacyWindow)
            },
            Some("closeTabs") => self.close_tabs(window, state, &request),
            Some("reopenWindow") if !window.is_privacy() => {
                window.queue_user_interface_command(UserInterfaceCommand::RestoreWindow)
            },
            Some("reopenTab") => {
                // A delayed click on Undo must not reopen a newer close.
                if let Some(batch) = request["batch"].as_str() &&
                    !self
                        .recently_closed
                        .borrow()
                        .last()
                        .and_then(|tabs| tabs.first())
                        .is_some_and(|tab| tab.id.to_string() == batch)
                {
                    return;
                }
                self.reopen_tab(window, state);
            },
            Some("dismissUnclean") => state.browser_data.borrow_mut().unclean = false,
            Some("restoreTabs") => {
                window.queue_user_interface_command(UserInterfaceCommand::RestoreSession)
            },
            Some("finishFind") => {
                if let Some(view) = window.active_webview() &&
                    request["tab"] == view.id().to_string()
                {
                    view.finish_find();
                }
            },
            Some("focusPage") => {
                focus_page(window);
                if let Some(forward) = request["forward"].as_bool() &&
                    let Some(view) = window.active_webview()
                {
                    view.focus_sequentially(forward);
                }
            },
            Some("dialogResponse") => self.answer_dialog(&request),
            Some("focusChrome") => {
                if let Some(headed) = window.platform_window().as_headed_window() {
                    headed.focus_chrome(window, true);
                }
            },
            Some("download") => {
                if let Some(url) = request["url"].as_str() {
                    self.download(state, url);
                }
            },
            Some("openDownload" | "showDownload") => {
                let path = request["index"].as_u64().and_then(|index| {
                    self.transfers.borrow().get(index as usize)?["path"]
                        .as_str()
                        .map(PathBuf::from)
                });
                // Only a file this window saved, and only once it is finished, is handed out.
                if let Some(path) = path.filter(|path| path.exists()) {
                    if request["op"] == "openDownload" {
                        open_with_desktop(&path);
                    } else if let Some(folder) = path.parent() {
                        open_with_desktop(folder);
                    }
                }
            },
            Some("savePage") => {
                if let Some(view) = window.active_webview() {
                    self.save_page(&view);
                }
            },
            Some("find") => {
                if let Some(view) = window.active_webview() &&
                    (request["tab"].is_null() || request["tab"] == view.id().to_string()) &&
                    let Some(text) = request["text"].as_str()
                {
                    let id = request["id"].clone();
                    let finish = request["finish"] == true;
                    let inspect = request["inspect"] == true;
                    let messages = Rc::downgrade(&self.messages);
                    let searched_view = view.clone();
                    view.evaluate_javascript(
                        format!(
                            "({FIND})({}, {}, {}, {}, {}, {}, {}, {inspect})",
                            json!(text),
                            request["backward"] == true,
                            request["restart"] == true,
                            request["resume"].as_u64().unwrap_or_default(),
                            request["advance"] == true,
                            request["matchCase"] == true,
                            request["wholeWords"] == true,
                        ),
                        move |result| {
                            if let Some(messages) = messages.upgrade() &&
                                !id.is_null()
                            {
                                let result = result.map_or(Value::Null, json_value);
                                if result[0].as_f64().is_some_and(|index| index > 0.0) {
                                    if inspect {
                                        searched_view.reopen_find();
                                    } else {
                                        searched_view.resume_focus_at_selection();
                                        if finish {
                                            searched_view.finish_find();
                                        }
                                    }
                                }
                                messages
                                    .replies
                                    .borrow_mut()
                                    .push(json!({ "id": id, "result": result }));
                            }
                        },
                    );
                }
            },
            Some("certificate") => {
                let id = request["id"].clone();
                let page = window
                    .active_webview()
                    .filter(|view| !view.has_network_error())
                    .and_then(|view| view.url());
                let target = page
                    .as_ref()
                    .filter(|url| url.scheme() == "https")
                    .and_then(|url| {
                        Some((url.host_str()?.to_owned(), url.port_or_known_default()?))
                    });
                let sender = self.profile_sender.clone();
                let proxy = self.proxy.clone();
                let _ = std::thread::Builder::new()
                    .name("Armature certificate".into())
                    .spawn(move || {
                        let reply = match target
                            .ok_or_else(|| "Not an encrypted page".to_owned())
                            .and_then(|(host, port)| super::certificate::describe(&host, port))
                        {
                            Ok(value) => json!({ "id": id, "result": value }),
                            Err(error) => json!({ "id": id, "error": error }),
                        };
                        let _ = sender.send(reply);
                        let _ = proxy.send_event(AppEvent::Waker(None));
                    });
            },
            Some("newTab") => window.queue_user_interface_command(UserInterfaceCommand::NewWebView),
            Some("back") => window.queue_user_interface_command(UserInterfaceCommand::Back),
            Some("forward") => window.queue_user_interface_command(UserInterfaceCommand::Forward),
            Some("closeWindow") => {
                if request["count"].as_u64() == Some(window.webview_ids().len() as u64) {
                    window.schedule_close();
                }
            },
            Some("stopNavigation") => {
                if let Some(view) = window.active_webview() &&
                    request["tab"] == view.id().to_string()
                {
                    view.cancel_pending_navigation();
                    focus_page(window);
                }
            },
            Some("reload") if request.get("tab").is_some() => {
                if let Some(view) = target_view(window, &request["tab"]) {
                    window.set_needs_update();
                    self.reload(&view);
                }
            },
            Some("reload") => window.queue_user_interface_command(UserInterfaceCommand::Reload),
            Some("selectTab" | "closeTab") => {
                if let Some(view) = target_view(window, &request["tab"]) {
                    if request["op"] == "selectTab" {
                        window.activate_webview(view.id());
                        focus_page(window);
                    } else {
                        window.close_webview(view.id());
                    }
                }
            },
            Some("queryDOM" | "mutateDOM" | "evaluateScript") => {
                let Some(id) = request["id"].as_u64() else {
                    return;
                };
                if let Err(error) = self.evaluate(window, &request, id) {
                    self.messages
                        .replies
                        .borrow_mut()
                        .push(json!({ "id": id, "error": error }));
                }
            },
            _ => {},
        }
    }

    fn evaluate(
        &self,
        window: &ServoShellWindow,
        request: &Value,
        id: u64,
    ) -> Result<(), &'static str> {
        let target = &request["target"];
        if target["frame"] != "top" {
            return Err("Only the top-level frame is supported");
        }
        let view = target_view(window, &target["tab"]).ok_or("Tab no longer exists")?;
        let document = match target["document"].as_str() {
            Some(document) => Some(document.parse().map_err(|_| "Invalid document ID")?),
            None if request["op"] == "queryDOM" && target["document"].is_null() => None,
            None => return Err("A document ID is required"),
        };
        let script = match request["op"].as_str() {
            Some("queryDOM") => {
                format!("({QUERY})({}, {})", request["selector"], request["fields"],)
            },
            Some("mutateDOM") => format!("({MUTATE})({})", request["operations"]),
            Some("evaluateScript") => {
                let script = request["script"].as_str().ok_or("Expected a script body")?;
                format!(
                    "(function() {{\n{script}\n}}).apply(undefined, {})",
                    request["args"]
                )
            },
            _ => return Err("Unknown operation"),
        };
        let messages = Rc::downgrade(&self.messages);
        view.evaluate_javascript_in_document(document, script, move |result| {
            if let Some(messages) = messages.upgrade() {
                let reply = match result {
                    Ok(value) => json!({ "id": id, "result": json_value(value) }),
                    Err(error) => json!({ "id": id, "error": format!("{error:?}") }),
                };
                messages.replies.borrow_mut().push(reply);
            }
        });
        Ok(())
    }

    pub(crate) fn focus_address(&self) {
        self.view
            .evaluate_javascript("window.focusAddress()", |_| {});
    }

    /// Tell the interface that the shell saw something it draws a surface for: `summon` (the
    /// lone Alt), `corner` and `cornerLeave` (the pointer), or `dismiss` (a press on the page).
    pub(crate) fn event(&self, name: &str) {
        if self.ready.get() {
            self.deliver("chromeEvent", &json!({ "type": name }));
        }
    }

    /// A tab's site icon changed, so it has to be encoded again.
    pub(crate) fn forget_icon(&self, view: servo::WebViewId) {
        self.icons.borrow_mut().remove(&view);
    }

    /// Tell the interface where the pointer is while it holds the capture: `pointer` as it moves
    /// and `pointerUp` when the drag ends. The position is in the window's coordinates.
    pub(crate) fn pointer(&self, name: &str, x: f32, y: f32) {
        self.deliver("chromeEvent", &json!({ "type": name, "x": x, "y": y }));
    }
}

/// A newly mapped foreground window can cover the window that still receives
/// keystrokes on standalone X servers. Leave managed desktops to their WM.
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
pub(crate) fn transfer_window_focus(
    source: &ServoShellWindow,
    target: &dyn crate::window::PlatformWindow,
) {
    if let Some(from) = source.platform_window().as_headed_window() &&
        let Some(to) = target.as_headed_window() &&
        from.chrome().is_some()
    {
        request_activation(from.winit_window(), to.winit_window(), false);
    }
}

/// winit sends _NET_ACTIVE_WINDOW on X11. Without a window manager there is
/// no receiver, so perform the user's explicit tab switch ourselves. Never
/// override a manager's focus policy or take focus away from another app.
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
fn request_activation(
    source: &winit::window::Window,
    target: &winit::window::Window,
    notify: bool,
) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::UserAttentionType;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        ConfigureWindowAux, ConnectionExt, EventMask, InputFocus, StackMode,
    };

    let (Ok(from), Ok(to)) = (source.window_handle(), target.window_handle()) else {
        return;
    };
    let (RawWindowHandle::Xlib(from), RawWindowHandle::Xlib(to)) = (from.as_raw(), to.as_raw())
    else {
        // On Wayland focus_window is a no-op. Let the compositor handle xdg-activation.
        if notify {
            target.request_user_attention(Some(UserAttentionType::Informational));
        }
        return;
    };
    let activate = || -> Result<(), Box<dyn std::error::Error>> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        let attrs = conn.get_window_attributes(root)?.reply()?;
        if !attrs
            .all_event_masks
            .contains(EventMask::SUBSTRUCTURE_REDIRECT) &&
            conn.get_input_focus()?.reply()?.focus == from.window as u32
        {
            let id = to.window as u32;
            conn.configure_window(id, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?
                .check()?;
            conn.set_input_focus(InputFocus::PARENT, id, x11rb::CURRENT_TIME)?
                .check()?;
        }
        Ok(())
    };
    if let Err(error) = activate() {
        log::debug!("Could not activate the selected tab's window: {error}");
    }
}

fn focus_page(window: &ServoShellWindow) {
    if let Some(headed) = window.platform_window().as_headed_window() {
        headed.focus_chrome(window, false);
    }
}

fn target_view(window: &ServoShellWindow, tab: &Value) -> Option<WebView> {
    let tab = tab.as_str()?;
    window
        .webviews()
        .into_iter()
        .find_map(|(id, view)| (id.to_string() == tab).then_some(view))
}

fn json_value(value: JSValue) -> Value {
    match value {
        JSValue::Undefined | JSValue::Null => Value::Null,
        JSValue::Boolean(value) => json!(value),
        JSValue::Number(value) => json!(value),
        JSValue::String(value) => json!(value),
        JSValue::Array(values) => values.into_iter().map(json_value).collect(),
        JSValue::Object(values) => Value::Object(
            values
                .into_iter()
                .map(|(k, v)| (k, json_value(v)))
                .collect(),
        ),
        JSValue::Element(id) |
        JSValue::ShadowRoot(id) |
        JSValue::Frame(id) |
        JSValue::Window(id) => json!(id),
    }
}

const QUERY: &str = r#"function(selector, fields) {
    return Array.from(document.querySelectorAll(selector), node => {
        const result = Object.create(null);
        for (const field of fields) {
            switch (field) {
                case "text": result.text = node.textContent; break;
                case "html": result.html = node.outerHTML; break;
                case "value": result.value = node.value ?? null; break;
                case "attributes":
                    result.attributes = Object.fromEntries(
                        Array.from(node.attributes, attr => [attr.name, attr.value]));
                    break;
                default: throw new Error("Unknown DOM field: " + field);
            }
        }
        return result;
    });
}"#;

const MUTATE: &str = r#"function(operations) {
    return operations.map(operation => {
        const node = document.querySelector(operation.selector);
        if (!node) throw new Error("No match for " + operation.selector);
        switch (operation.type) {
            case "setText": node.textContent = operation.value; break;
            case "setAttribute": node.setAttribute(operation.name, operation.value); break;
            case "removeAttribute": node.removeAttribute(operation.name); break;
            case "setValue": node.value = operation.value; break;
            case "appendHTML": node.insertAdjacentHTML("beforeend", operation.value); break;
            case "remove": node.remove(); break;
            default: throw new Error("Unknown DOM mutation: " + operation.type);
        }
        return true;
    });
}"#;

const FIND: &str = r#"function(text, backward, restart, resume, advance, matchCase, wholeWords, inspect) {
    const selection = getSelection();
    const matches = [];
    const field = node => node?.nodeType === Node.ELEMENT_NODE;
    // Only fields with visible, selectable text. Never search passwords or
    // hidden values. A textarea's child text is its default, not its live value.
    const searchable = node => node instanceof HTMLTextAreaElement ||
        (node instanceof HTMLInputElement && ["text", "search", "tel", "url"].includes(node.type));
    const active = document.activeElement;
    const selectedField = searchable(active) && active.selectionStart !== active.selectionEnd;
    function clearField() {
        if (selectedField) active.setSelectionRange(active.selectionEnd, active.selectionEnd);
    }
    if (!text || !document.body) {
        if (restart && !inspect) {
            clearField();
            selection.removeAllRanges();
        }
        return [0, 0];
    }
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
    // Match the literal query on the original string. Lowercasing the whole
    // node can change UTF-16 offsets before a match (for instance, U+0130).
    const literal = text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const word = "[\\p{L}\\p{M}\\p{N}\\p{Pc}]";
    const pattern = new RegExp(wholeWords ? "(?<!" + word + ")" + literal + "(?!" + word + ")" : literal,
        matchCase ? "gu" : "giu");
    for (let node; matches.length < 1000 && (node = walker.nextNode());) {
        const control = field(node);
        if (control ? !searchable(node) || node.disabled : node.parentElement instanceof HTMLTextAreaElement) continue;
        pattern.lastIndex = 0;
        const content = control ? node.value : node.textContent;
        let hit = pattern.exec(content);
        const box = control ? node : node.parentElement;
        if (!hit || !box?.getClientRects().length || getComputedStyle(box).visibility !== "visible") continue;
        for (; hit && matches.length < 1000; hit = pattern.exec(content)) {
            matches.push([node, hit.index]);
        }
    }
    if (!matches.length) {
        if (inspect) return [0, 0];
        clearField();
        selection.removeAllRanges();
        return [0, 0];
    }
    const anchor = selectedField ? active : selection.anchorNode;
    const offset = selectedField ? active.selectionStart : selection.anchorOffset;
    const exact = selectedField ? active.selectionEnd === offset + text.length :
        selection.focusNode === anchor && selection.focusOffset === offset + text.length;
    const current = exact ? matches.findIndex(([node, index]) => anchor === node && offset === index) : -1;
    // Reopening Find should not scroll, focus a field or replace an unrelated
    // selection. Zero with a nonzero total means no current match.
    if (inspect) return [current + 1, matches.length];
    const direction = backward ? -1 : 1;
    const range = document.createRange();
    function rectangle(range) {
        // Text nodes can lack their own fragment in the layout tree.
        const rect = range.getBoundingClientRect();
        return rect.height ? rect : range.startContainer.parentElement?.getBoundingClientRect();
    }
    function bounds([node, index]) {
        if (field(node)) return node.getBoundingClientRect();
        range.setStart(node, index);
        range.setEnd(node, index + text.length);
        return rectangle(range);
    }
    let base = current;
    if (restart && resume > 0 && resume <= matches.length) {
        base = resume - 1;
    } else if (restart) {
        // Keep the reading position across a new query. A visible selection
        // is a better starting point than the top of the viewport.
        const rect = selectedField ? active.getBoundingClientRect() :
            !selection.isCollapsed && selection.rangeCount && rectangle(selection.getRangeAt(0));
        if (rect && rect.bottom > 0 && rect.top < innerHeight) {
            base = matches.findIndex(([node, index]) => anchor === node ? index >= offset :
                anchor.compareDocumentPosition(node) & Node.DOCUMENT_POSITION_FOLLOWING);
        } else {
            base = scrollY ? matches.findIndex(match => bounds(match).bottom > 0) : 0;
        }
    }
    const raw = restart ? Math.max(0, base) + (advance ? direction : 0) :
        current < 0 ? (backward ? matches.length - 1 : 0) : current + direction;
    const wrapped = raw < 0 || raw >= matches.length || (restart && base < 0);
    const next = (raw + matches.length) % matches.length;
    const [target,start] = matches[next];
    if (target !== active) clearField();
    if (field(target)) {
        selection.removeAllRanges();
        target.focus({preventScroll:true});
        target.setSelectionRange(start, start + text.length);
    } else {
        selection.setBaseAndExtent(target,start,target,start + text.length);
    }
    const rect = bounds(matches[next]);
    if (rect.top < 24 || rect.bottom > innerHeight - 24 || rect.left < 0 || rect.right > innerWidth) {
        (field(target) ? target : target.parentElement).scrollIntoView({block:"center",inline:"nearest"});
        // The parent can be much taller than the viewport.
        const hit = bounds(matches[next]);
        if (hit.top < 0 || hit.bottom > innerHeight) scrollBy(0, hit.top - innerHeight / 2);
    }
    return [next + 1, matches.length, wrapped];
}"#;
