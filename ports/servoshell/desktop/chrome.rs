/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::mem;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use servo::{
    AuthenticationRequest, BluetoothDeviceSelectionRequest, ColorPicker, ConsoleLogLevel,
    ContextMenu, ContextMenuAction, ContextMenuItem, Cursor, EmbedderControl, EmbedderControlId,
    FormResendRequest, InputEventId, JSValue, LoadStatus, NavigationRequest,
    OffscreenRenderingContext, PermissionFeature, PermissionRequest, RgbColor, SelectElement,
    SelectElementOption, SelectElementOptionOrOptgroup, SimpleDialog, WebAuthnPrompt, WebView,
    WebViewBuilder, WebViewDelegate, WebViewId,
};
use url::Url;
use winit::event_loop::EventLoopProxy;

use super::event_loop::AppEvent;
use super::history::History;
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
    pub(crate) regions: [Option<(f32, f32, f32, f32)>; MAX_REGIONS],
    /// Space the page stays clear of at the top and left of the window, as `(top, left)`.
    pub(crate) inset: (f32, f32),
    /// Drawn while a page fills the screen, when nothing else of the interface is.
    pub(crate) over_fullscreen: bool,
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
            over_fullscreen: false,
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
                *slot = Some((side("x"), side("y"), side("width"), side("height")));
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
            over_fullscreen: request["fullscreen"] == true,
        }
    }

    /// Whether this surface shows something that `other` has no picture of.
    fn appears_after(&self, other: &Self) -> bool {
        !self.is_empty() && (!self.same_place(other) || self.regions != other.regions)
    }

    fn is_empty(&self) -> bool {
        self.width == 0.0 || self.height == Some(0.0)
    }

    fn same_place(&self, other: &Self) -> bool {
        !other.is_empty() &&
            (self.centered, self.at, self.width) == (other.centered, other.at, other.width)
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

    /// The rectangles of the window this surface draws in and takes the pointer in.
    pub(crate) fn regions_in(
        &self,
        window_width: f32,
        window_height: f32,
    ) -> Vec<(f32, f32, f32, f32)> {
        let (x, y, width, height) = self.rect_in(window_width, window_height);
        if width <= 0.0 || height <= 0.0 {
            return Vec::new();
        }
        if self.regions[0].is_none() {
            return vec![(x, y, width, height)];
        }
        self.regions
            .iter()
            .flatten()
            .filter_map(|&(left, top, region_width, region_height)| {
                let right = (left + region_width).min(width);
                let bottom = (top + region_height).min(height);
                (right > left && bottom > top)
                    .then(|| (x + left, y + top, right - left, bottom - top))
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
    /// A site asking to use a feature. It waits for an answer without holding the page. The same
    /// question can come many times, and one answer is enough.
    Permission(PermissionRequest, Vec<PermissionRequest>),
    /// Choosing a Bluetooth device for a site.
    Device(BluetoothDeviceSelectionRequest),
    /// Opening a link in another app, with the kind of app.
    App(Url, &'static str),
    /// The page does not answer, and the user can stop it.
    Silent,
    /// A reload would send a form again.
    Resend(FormResendRequest),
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
            Self::Permission(..) |
            Self::Device(_) |
            Self::App(..) |
            Self::Silent |
            Self::Resend(_) => None,
        }
    }

    /// A modal dialog holds back input to its page. A popup closes when the page is pressed.
    fn is_modal(&self) -> bool {
        matches!(
            self,
            Self::Simple(_) |
                Self::Login(_) |
                Self::Passkey(..) |
                Self::Device(_) |
                Self::App(..) |
                Self::Silent |
                Self::Resend(_)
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
    /// `own` is true for a menu of the interface itself.
    fn describe(&self, own: bool) -> Value {
        match self {
            Self::Simple(dialog) => {
                let (kind, value) = match dialog {
                    SimpleDialog::Alert(_) => ("alert", None),
                    SimpleDialog::Confirm(_) => ("confirm", None),
                    SimpleDialog::Prompt(prompt) => ("prompt", Some(prompt.current_value())),
                };
                let value = value.map(|value| value.chars().take(VALUE_LIMIT).collect::<String>());
                // A page could hold up the interface with a message of many megabytes.
                let message: String = dialog.message().chars().take(MESSAGE_LIMIT).collect();
                json!({ "kind": kind, "message": message, "value": value, "origin": dialog.origin() })
            },
            // The interface's own fields have no page to go back to, so only the editing items count.
            Self::ContextMenu(menu, _) if own => {
                let items: Vec<_> = menu
                    .items()
                    .iter()
                    .enumerate()
                    .filter_map(|(index, item)| match item {
                        ContextMenuItem::Item {
                            label,
                            action,
                            enabled,
                        } if matches!(
                            action,
                            ContextMenuAction::Cut |
                                ContextMenuAction::Copy |
                                ContextMenuAction::Paste |
                                ContextMenuAction::SelectAll
                        ) =>
                        {
                            let label = menu_wording(*action, label).0;
                            Some(json!({ "label": label, "enabled": enabled, "index": index }))
                        },
                        _ => None,
                    })
                    .collect();
                json!({ "type": "fieldMenu", "items": items })
            },
            Self::ContextMenu(menu, (x, y)) => {
                let info = menu.element_info();
                let mut items = Vec::new();
                for (index, item) in menu.items().iter().enumerate() {
                    let ContextMenuItem::Item {
                        label,
                        action,
                        enabled,
                    } = item
                    else {
                        items.push(json!({ "separator": true }));
                        continue;
                    };
                    let (label, needs) = menu_wording(*action, label);
                    items.push(json!({
                        "label": label, "enabled": enabled, "index": index, "needs": needs,
                    }));
                    let file = match action {
                        ContextMenuAction::CopyLink => ("Save link", &info.link_url),
                        ContextMenuAction::CopyImageLink => ("Save image", &info.image_url),
                        _ => continue,
                    };
                    if let (label, Some(url)) = file &&
                        web_url(url.as_str()).is_some()
                    {
                        items.push(json!({ "label": label, "enabled": true, "download": url }));
                    }
                }
                json!({ "kind": "menu", "x": x, "y": y, "items": items })
            },
            Self::Select(select, rect) => {
                let option = |option: &SelectElementOption, grouped: bool| {
                    json!({
                        "id": option.id,
                        "label": option.label.chars().take(LABEL_LIMIT).collect::<String>(),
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
                            let label: String = label.chars().take(LABEL_LIMIT).collect();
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
            Self::Permission(request, _) => json!({
                "kind": "permission",
                "target": request.target(),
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
            Self::App(url, app) => {
                let address: String = url.as_str().chars().take(LABEL_LIMIT).collect();
                json!({ "kind": "app", "app": app, "address": address })
            },
            Self::Silent => json!({ "kind": "silent" }),
            Self::Resend(_) => json!({ "kind": "resend" }),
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
            Self::Permission(request, same) => {
                for request in same.into_iter().chain([request]) {
                    if response["accept"] == true {
                        request.allow();
                    } else {
                        request.deny();
                    }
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
            // `Chrome` opens the link, because it can say that there is no app for it. It also stops the page.
            Self::App(..) | Self::Silent => {},
            Self::Resend(request) => {
                if response["accept"] == true {
                    request.send_again();
                }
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

/// The site that keeps a zoom. Files and pages of the browser keep the zoom of their tab.
fn zoom_site(url: &Url) -> Option<String> {
    matches!(url.scheme(), "http" | "https")
        .then(|| url.host_str().map(str::to_owned))
        .flatten()
}

/// A page that did not answer an input event or a reload yet.
struct Silence {
    since: std::time::Instant,
    event: Option<InputEventId>,
    /// The newest event for the page, which can be the one that it hangs on.
    latest: Option<InputEventId>,
    asked: bool,
    told: bool,
    /// Set when the page answers the question whether it still runs.
    answered: Arc<AtomicBool>,
}

impl Silence {
    fn new(event: Option<InputEventId>) -> Self {
        Self {
            since: std::time::Instant::now(),
            event,
            latest: event,
            asked: false,
            told: false,
            answered: Arc::default(),
        }
    }
}

/// An event can lose its answer, so a silent page is asked once before the user is.
const ASK_AFTER: std::time::Duration = std::time::Duration::from_secs(3);
const SILENT_AFTER: std::time::Duration = std::time::Duration::from_secs(8);

/// The place that a local network question is about.
fn local_place(feature: PermissionFeature) -> Option<&'static str> {
    match feature {
        PermissionFeature::LocalNetwork => Some("network"),
        PermissionFeature::LoopbackNetwork => Some("computer"),
        _ => None,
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
        PermissionFeature::LocalNetwork => "reach a device in your network",
        PermissionFeature::LoopbackNetwork => "reach an app on this computer",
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
    frames: Rc<Cell<u64>>,
}

impl WebViewDelegate for ChromeDelegate {
    fn notify_crashed(&self, _: WebView, reason: String, _: Option<String>) {
        log::error!("The interface crashed: {reason}");
        if let Some(window) = self.window.upgrade() &&
            let Some(headed) = window.platform_window().as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref()
        {
            if !chrome.restart() {
                #[cfg(target_os = "windows")]
                headed.give_title_bar_back();
            }
        }
    }

    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        request.deny();
    }

    fn notify_new_frame_ready(&self, _: WebView) {
        self.frame_ready.set(true);
        self.frames.set(self.frames.get() + 1);
        if let Some(window) = self.window.upgrade() {
            window.set_needs_repaint();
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
            let Ok(mut request) = serde_json::from_str::<Value>(body)
        {
            if matches!(
                request["op"].as_str(),
                Some("surface" | "surfaceResized" | "shows")
            ) {
                request["frame"] = json!(self.frames.get());
            }
            self.messages.requests.borrow_mut().push(request);
        }
    }
}

/// Read the saved state. A file that cannot be understood is kept under another name, and one
/// that cannot be read is not written to, so that neither is replaced by an empty one.
fn read_profile(path: Option<PathBuf>, problem: &Mutex<&'static str>) -> (Value, Option<PathBuf>) {
    let Some(path) = path else {
        return (Value::Null, None);
    };
    if super::single::PROFILE_IN_USE.load(Ordering::Relaxed) {
        *problem.lock().unwrap() = "shared";
        let saved = fs::read(&path).ok();
        let saved = saved.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        return (saved.unwrap_or_default(), None);
    }
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Value::Null, Some(path));
        },
        Err(error) => {
            log::error!("Could not read {}: {error}", path.display());
            *problem.lock().unwrap() = "unreadable";
            return (Value::Null, None);
        },
    };
    match serde_json::from_slice(&bytes) {
        Ok(saved) => (saved, Some(path)),
        Err(error) => {
            *problem.lock().unwrap() = "damaged";
            let kept = path.with_extension(format!("damaged-{}.json", now_millis()));
            log::error!(
                "Could not understand {}: {error}. It is kept as {}",
                path.display(),
                kept.display()
            );
            let path = fs::rename(&path, &kept).is_ok().then_some(path);
            (Value::Null, path)
        },
    }
}

/// Windows of earlier runs that are kept while nobody restores them.
const MAX_OLDER_WINDOWS: usize = 10;

#[derive(Default)]
pub(crate) struct BrowserData {
    history: History,
    bookmarks: Vec<Value>,
    pub(crate) previous: Vec<SavedWindow>,
    /// How many of the previous windows were open in the last run. The others are older, and wait
    /// until they are restored or forgotten.
    pub(crate) last_run: usize,
    /// How many of `previous`, from `last_run` on, closed while this run lasts.
    pub(crate) closed_now: usize,
    /// The closed tabs that can be reopened, the newest last, and those that no window has taken
    /// since the last run.
    closed_tabs: Vec<Rc<SavedTab>>,
    closed_before: Vec<Rc<SavedTab>>,
    /// The downloads under way, so that one that a crash stops is not forgotten.
    unfinished: Vec<Value>,
    /// Finished downloads, the newest last.
    pub(crate) downloads: Vec<Value>,
    /// The transfers of all windows that are not private.
    transfers: Rc<Transfers>,
    sessions: Vec<SavedWindow>,
    /// The windows in `sessions` are gone, and only privacy windows are left.
    sessions_ended: bool,
    pub(crate) tab_history: HashMap<servo::WebViewId, Option<Rc<SavedTab>>>,
    /// The tab that opened each tab, for tabs opened by a page.
    pub(crate) openers: HashMap<servo::WebViewId, servo::WebViewId>,
    /// The tab that was in front when Ctrl+T opened each tab.
    pub(crate) beside: HashMap<servo::WebViewId, servo::WebViewId>,
    /// The address each tab was opened with, to show until its first page arrives.
    pub(crate) opening: HashMap<servo::WebViewId, Url>,
    /// The width the user dragged the drawer to.
    drawer_width: f32,
    /// Whether the drawer stays open, with the page laid out beside it.
    drawer_pinned: bool,
    /// The tiles the user put on the new tab board, as the interface gave them.
    board: Value,
    /// The interface's own settings, as the interface gave them.
    settings: Value,
    /// The sites that can always reach this computer or its network, as `{origin, place}`.
    local_access: Vec<Value>,
    /// The zoom of the sites that are not at their actual size.
    zooms: BTreeMap<String, f32>,
    /// The last run ended without closing its windows, so the interface offers its tabs back.
    pub(crate) unclean: bool,
    /// Saved with the profile while the browser runs and cleared when it exits normally.
    running: bool,
    /// Whether the browser was started in privacy mode.
    privacy: bool,
    /// Sites whose certificate the engine refused in this run. A page of one loads only after
    /// "Continue anyway".
    distrusted: Rc<RefCell<HashSet<String>>>,
    /// What went wrong with the profile, in one word for the interface, or nothing.
    problem: Arc<Mutex<&'static str>>,
    writer: Option<std::thread::JoinHandle<()>>,
    persist: Option<Sender<Value>>,
}

impl BrowserData {
    pub(crate) fn new(privacy: bool) -> Self {
        let path = (!privacy && !servo::opts::get().temporary_storage)
            .then(|| servo::opts::get().config_dir.as_ref())
            .flatten()
            .map(|dir| dir.join("armature-chrome.json"));
        let problem = Arc::new(Mutex::new(""));
        let store = path
            .as_ref()
            .map(|path| path.with_file_name("history.sqlite"));
        let (saved, path) = read_profile(path, &problem);
        let history = History::open(
            store.as_deref(),
            saved["history"].as_array().map_or(&[], Vec::as_slice),
            super::single::PROFILE_IN_USE.load(Ordering::Relaxed),
        );
        if history.damaged {
            *problem.lock().unwrap() = "damaged";
        }
        let mut previous = SavedWindow::read_session(&saved["session"]);
        let last_run = previous.len();
        for window in SavedWindow::read_session(&saved["previous"]) {
            if previous.len() < last_run + MAX_OLDER_WINDOWS && !previous.contains(&window) {
                previous.push(window);
            }
        }
        let mut writer = None;
        let persist = path.and_then(|path| {
            if !super::single::PROFILE_IN_USE.load(Ordering::Relaxed) {
                remove_unfinished_saves(path.parent().unwrap_or(&path));
            }
            let (sender, receiver) = mpsc::channel::<Value>();
            let problem = problem.clone();
            writer = std::thread::Builder::new()
                .name("Armature profile".into())
                .spawn(move || {
                    while let Ok(value) = receiver.recv() {
                        // Only the newest state counts, and an older one would be out of date for longer.
                        let value = receiver.try_iter().last().unwrap_or(value);
                        let result = (|| -> std::io::Result<()> {
                            let mut file =
                                tempfile::NamedTempFile::new_in(path.parent().unwrap_or(&path))?;
                            serde_json::to_writer(&mut file, &value)?;
                            // A power cut must not leave an empty file in its place.
                            file.as_file().sync_all()?;
                            file.persist(&path)?;
                            Ok(())
                        })();
                        let mut problem = problem.lock().unwrap();
                        if let Err(error) = result {
                            log::warn!("Could not save Armature browser state: {error}");
                            *problem = "unsaved";
                        } else if *problem == "unsaved" {
                            *problem = "";
                        }
                    }
                })
                .ok();
            writer.as_ref().map(|_| sender)
        });
        let mut downloads = saved["downloads"].as_array().cloned().unwrap_or_default();
        // Another Armature that has the profile may still be at work on these.
        let unfinished = persist.as_ref().and(saved["unfinished"].as_array());
        for transfer in unfinished.into_iter().flatten() {
            remove_part(transfer);
            let mut stopped = failed_transfer("Failed: Armature closed before the end");
            for key in ["name", "url"] {
                stopped[key] = transfer[key].clone();
            }
            stopped["old"] = json!(true);
            downloads.push(stopped);
        }
        let closed_tabs: Vec<_> = saved["closedTabs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|tab| SavedTab::read(tab).map(Rc::new))
            .collect();
        for (index, transfer) in downloads.iter_mut().enumerate() {
            transfer["index"] = json!(index);
        }
        let data = Self {
            history,
            bookmarks: saved["bookmarks"].as_array().cloned().unwrap_or_default(),
            sessions: previous[..last_run].to_vec(),
            sessions_ended: false,
            previous,
            last_run,
            closed_now: 0,
            closed_before: closed_tabs.clone(),
            closed_tabs,
            unfinished: Vec::new(),
            transfers: Transfers::new(downloads.clone()),
            downloads,
            tab_history: HashMap::new(),
            openers: HashMap::new(),
            beside: HashMap::new(),
            opening: HashMap::new(),
            drawer_width: saved["drawer"]["width"]
                .as_f64()
                .map_or(DRAWER_WIDTH, |width| {
                    width.clamp(DRAWER_MIN_WIDTH, 8192.0) as f32
                }),
            drawer_pinned: saved["drawer"]["pinned"] == true,
            board: saved["board"].clone(),
            settings: saved["settings"].clone(),
            zooms: saved["zooms"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(site, zoom)| Some((site.clone(), zoom.as_f64()? as f32)))
                .collect(),
            local_access: saved["localAccess"].as_array().cloned().unwrap_or_default(),
            // Another copy that still uses the profile did not close at all.
            unclean: saved["running"] == true &&
                !super::single::PROFILE_IN_USE.load(Ordering::Relaxed),
            running: true,
            privacy,
            distrusted: Rc::default(),
            problem,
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

    /// Take the windows to open again: those of the last run, or all of them.
    pub(crate) fn take_previous(&mut self, last_run_only: bool) -> Vec<SavedWindow> {
        let count = if last_run_only {
            self.last_run.min(self.previous.len())
        } else {
            self.previous.len()
        };
        let taken = self.previous.drain(..count).collect();
        self.last_run = 0;
        self.closed_now = 0;
        self.unclean = false;
        self.save(false);
        taken
    }

    /// Take the window that closed last, while this run lasts.
    pub(crate) fn take_closed(&mut self) -> Option<SavedWindow> {
        if self.closed_now == 0 || self.last_run >= self.previous.len() {
            return None;
        }
        self.closed_now -= 1;
        let taken = self.previous.remove(self.last_run);
        self.save(false);
        Some(taken)
    }

    fn keep_download(&mut self, transfer: &Value) {
        self.unfinished
            .retain(|other| other["index"] != transfer["index"]);
        self.downloads
            .retain(|other| other["index"] != transfer["index"]);
        let mut kept = transfer.clone();
        kept["old"] = json!(true);
        if let Some(kept) = kept.as_object_mut() {
            kept.remove("finished");
        }
        self.downloads.push(kept);
        let extra = self.downloads.len().saturating_sub(MAX_DOWNLOADS);
        self.downloads.drain(..extra);
        self.save(false);
    }

    /// Write down a download under way, and again when its name or its file on the disk is known.
    fn note_unfinished(&mut self, transfer: &Value) {
        let mut noted = json!({"index": transfer["index"]});
        for key in ["name", "url", "part"] {
            noted[key] = transfer[key].clone();
        }
        if self.unfinished.contains(&noted) {
            return;
        }
        self.unfinished
            .retain(|other| other["index"] != noted["index"]);
        self.unfinished.push(noted);
        self.save(false);
    }

    fn forget_download(&mut self, index: usize) {
        self.downloads.retain(|kept| kept["index"] != index);
        self.save(false);
    }

    fn save(&self, privacy: bool) {
        if Self::is_private(privacy) || self.privacy {
            return;
        }
        if let Some(sender) = &self.persist {
            let _ = sender.send(
                json!({"bookmarks":self.bookmarks,"session":self.sessions,
                    "drawer":{"width":self.drawer_width,"pinned":self.drawer_pinned},
                    "previous":self.previous,"downloads":self.downloads,"board":self.board,"settings":self.settings,
                    "localAccess":self.local_access, "zooms":self.zooms, "closedTabs":self.closed_tabs,
                    "unfinished":self.unfinished,
                    "running":self.running}),
            );
        }
    }

    /// Whether the person always lets this site reach the place that it asks for.
    pub(crate) fn allows_local(&self, request: &PermissionRequest) -> bool {
        local_place(request.feature()).is_some_and(|place| {
            self.local_access
                .contains(&json!({"origin":request.origin(), "place":place}))
        })
    }

    pub(crate) fn snapshot(&mut self, windows: &[Rc<ServoShellWindow>], exiting: bool) {
        // The tabs of a privacy window are never saved. Without another window, the session stays
        // as the last one left it.
        let mut live = std::collections::HashSet::new();
        let (private, windows): (Vec<_>, Vec<_>) =
            windows.iter().partition(|window| window.is_privacy());
        if self.privacy || windows.is_empty() {
            return;
        }
        live.extend(private.iter().flat_map(|window| window.webview_ids()));
        let closing_all = windows.iter().all(|window| window.should_close());
        let mut session = Vec::new();
        let mut closed = Vec::new();
        // What was closed in a window that goes can be opened again from any other one.
        for window in windows.iter().filter(|window| window.should_close()) {
            if let Some(headed) = window.platform_window().as_headed_window() &&
                let Some(chrome) = headed.chrome().as_ref()
            {
                let tabs = chrome.recently_closed.take();
                self.closed_before
                    .extend(tabs.into_iter().map(|closed| closed.tab));
            }
        }
        let extra = self.closed_before.len().saturating_sub(MAX_CLOSED_TABS);
        self.closed_before.drain(..extra);
        let mut closed_tabs = self.closed_before.clone();
        for window in &windows {
            if let Some(headed) = window.platform_window().as_headed_window() &&
                let Some(chrome) = headed.chrome().as_ref()
            {
                let tabs = chrome.recently_closed.borrow();
                closed_tabs.extend(tabs.iter().map(|closed| closed.tab.clone()));
            }
        }
        closed_tabs.drain(..closed_tabs.len().saturating_sub(MAX_CLOSED_TABS));
        // The windows that closed before this one opened can be restored, as any closed window.
        if closing_all && !exiting {
            self.sessions_ended = private.iter().any(|window| !window.should_close());
        } else if std::mem::take(&mut self.sessions_ended) {
            closed.append(&mut self.sessions);
        }
        for window in windows {
            let closes = window.should_close() && !exiting && !closing_all;
            let mut tabs = Vec::new();
            let mut kept = Vec::new();
            let mut ids = Vec::new();
            let mut selected = 0;
            let active = window.active_webview().map(|view| view.id());
            let platform_window = window.platform_window();
            let headed = platform_window.as_headed_window();
            for id in window.webview_ids() {
                live.insert(id);
                ids.push(id.to_string());
                // A tab whose first page has not answered is saved with the address it waits for.
                let stopped = headed.and_then(|headed| headed.chrome().as_ref()?.stopped_tab(id));
                let entry = stopped.or_else(|| {
                    self.tab_history.get(&id).cloned().unwrap_or_else(|| {
                        let url = self.opening.get(&id)?;
                        SavedTab::from_history(std::slice::from_ref(url), 0).map(Rc::new)
                    })
                });
                // An address that is on its way is not lost either.
                let awaited = headed.and_then(|headed| headed.chrome().as_ref()?.awaits(id));
                let entry = match awaited {
                    // The engine has already moved in the history, whose page is still the old one.
                    Some((url, true)) => entry.map(|tab| {
                        Rc::new(SavedTab {
                            url,
                            title: None,
                            ..(*tab).clone()
                        })
                    }),
                    Some((url, false)) if entry.as_ref().is_none_or(|tab| tab.url != url) => {
                        let past = entry.map(|tab| {
                            let mut past = tab.past.clone();
                            past.push(tab.url.clone());
                            past
                        });
                        Some(Rc::new(SavedTab {
                            url,
                            past: past.unwrap_or_default(),
                            future: Vec::new(),
                            title: None,
                            closed: None,
                        }))
                    },
                    _ => {
                        let title = window.webview_by_id(id).and_then(|view| short_title(&view));
                        entry.map(|tab| match title {
                            Some(title) if tab.title.as_ref() != Some(&title) => {
                                Rc::new(SavedTab {
                                    title: Some(title),
                                    ..(*tab).clone()
                                })
                            },
                            _ => tab,
                        })
                    },
                };
                kept.push(entry.is_some());
                if let Some(tab) = entry {
                    if Some(id) == active {
                        selected = tabs.len();
                    }
                    let file_is_next = headed.is_some_and(|headed| {
                        let chrome = headed.chrome();
                        chrome
                            .as_ref()
                            .is_some_and(|chrome| chrome.file_is_next(id))
                    });
                    tabs.push(if file_is_next {
                        Rc::new(SavedTab {
                            future: Vec::new(),
                            ..(*tab).clone()
                        })
                    } else {
                        tab.clone()
                    });
                }
            }
            if !tabs.is_empty() {
                // The arrangement of the tabs into lines is kept by the window's interface.
                let lines = headed
                    .and_then(|headed| {
                        headed
                            .chrome()
                            .as_ref()
                            .map(|chrome| chrome.lines.borrow().clone())
                    })
                    .unwrap_or_default();
                let saved = SavedWindow {
                    tabs,
                    selected,
                    lines: super::session::lines_of_tabs(lines, &ids, &kept),
                };
                // A window that closes while others stay can be restored later.
                if closes {
                    closed.push(saved);
                } else {
                    session.push(saved);
                }
            }
        }
        let blank = |window: &SavedWindow| {
            window
                .tabs
                .iter()
                .all(|tab| super::session::reopenable_url(tab.url.as_str()).is_none())
        };
        closed.retain(|window| !blank(window) && !self.previous.contains(window));
        let kept_more = !closed.is_empty();
        for window in closed {
            let at = self.last_run.min(self.previous.len());
            self.previous.insert(at, window);
            self.closed_now += 1;
        }
        self.previous.truncate(self.last_run + MAX_OLDER_WINDOWS);
        self.closed_now = self
            .closed_now
            .min(self.previous.len().saturating_sub(self.last_run));
        self.tab_history.retain(|id, _| live.contains(id));
        self.openers.retain(|id, _| live.contains(id));
        self.beside.retain(|id, _| live.contains(id));
        self.opening.retain(|id, _| live.contains(id));
        if self.sessions != session || self.closed_tabs != closed_tabs || kept_more {
            self.closed_tabs = closed_tabs;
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
        _ if window
            .platform_window()
            .as_headed_window()
            .is_some_and(|headed| headed.system_is_dark()) =>
        {
            "dark"
        },
        _ => "light",
    }
}

const INTERFACE: &str = include_str!("chrome.html");

/// The ground colour of a theme, from the list of themes in the interface.
fn theme_ground(id: &str) -> Option<[u8; 3]> {
    let theme = INTERFACE.split_once(&format!("{{id: \"{id}\","))?.1;
    let colour = theme.split_once(" ground: \"#")?.1.get(..6)?;
    let part = |at: usize| u8::from_str_radix(&colour[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

fn first_ground(state: &RunningAppState, window: &ServoShellWindow) -> [u8; 3] {
    let own = state.browser_data.borrow().settings["theme"]
        .as_str()
        .and_then(theme_ground);
    let system = if system_theme(window) == "dark" {
        "slate"
    } else {
        "daylight"
    };
    own.or_else(|| theme_ground(system)).unwrap_or_default()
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
    // A picture that is not square keeps its shape in the middle.
    let longer = icon.width.max(icon.height).max(1);
    let side = |length: u32| ((length * 32 + longer / 2) / longer).max(1);
    let (width, height) = (side(icon.width), side(icon.height));
    let shape = image::imageops::resize(
        &picture,
        width,
        height,
        image::imageops::FilterType::Triangle,
    );
    let mut picture = image::RgbaImage::new(32, 32);
    let (x, y) = ((32 - width) / 2, (32 - height) / 2);
    image::imageops::replace(&mut picture, &shape, x.into(), y.into());
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", base64(png.get_ref())))
}

/// A context menu item in the interface's own words, and the tab state it needs to be of use.
fn menu_wording(action: ContextMenuAction, label: &str) -> (&str, Option<&'static str>) {
    match action {
        ContextMenuAction::OpenLinkInNewWebView => ("Open link in new tab", None),
        ContextMenuAction::CopyLink => ("Copy link", None),
        ContextMenuAction::OpenImageInNewView => ("Open image in new tab", None),
        ContextMenuAction::CopyImageLink => ("Copy image link", None),
        ContextMenuAction::SelectAll => ("Select all", None),
        ContextMenuAction::GoBack => ("Back", Some("back")),
        ContextMenuAction::GoForward => ("Forward", Some("forward")),
        _ => (label, None),
    }
}

/// How long a press on a page can explain a navigation the page then starts.
const PRESS_EXPLAINS: std::time::Duration = std::time::Duration::from_secs(1);
/// How long a press can explain that the page moves to another address by itself.
const PRESS_EXPLAINS_A_MOVE: std::time::Duration = std::time::Duration::from_secs(10);
/// A navigation that never ends in a page, such as an empty reply, stops showing as one after this.
const NAVIGATION_LIMIT: std::time::Duration = std::time::Duration::from_secs(90);
/// How long a page stays silent after a step in the history that brings no other page.
const STEP_LIMIT: std::time::Duration = std::time::Duration::from_secs(2);

struct Transfers {
    list: RefCell<Vec<Value>>,
    /// Set to stop a transfer that is under way, by its place in `list`.
    stops: RefCell<HashMap<usize, (Arc<AtomicBool>, servo::Download)>>,
    /// Changes to a transfer, merged into its entry: status, active, and once saved its path and size.
    events: Receiver<(usize, Value)>,
    sender: Sender<(usize, Value)>,
    /// When a window last asked before it closed over a transfer, and whether all were to close.
    asked: Cell<Option<(std::time::Instant, bool)>>,
}

impl Default for Transfers {
    fn default() -> Self {
        let (sender, events) = mpsc::channel();
        Self {
            list: RefCell::default(),
            stops: RefCell::default(),
            events,
            sender,
            asked: Cell::new(None),
        }
    }
}

impl Transfers {
    fn new(kept: Vec<Value>) -> Rc<Self> {
        let transfers = Self::default();
        transfers.list.replace(kept);
        Rc::new(transfers)
    }

    /// Make a place at the end of the list.
    fn add(&self) -> usize {
        let mut list = self.list.borrow_mut();
        list.push(Value::Null);
        list.len() - 1
    }
}

/// A navigation the engine has not answered with a new document yet.
struct Navigation {
    started: std::time::Instant,
    /// The page the tab was on.
    from: Option<Url>,
    /// The address that was asked for, which the field shows until its page is here.
    asked: Option<Url>,
    /// Whether the page asked for it. Such an address stays out of the field until it answers.
    by_page: bool,
    /// For a step in the history to a page that must load again: how far, below zero for back.
    step: Option<isize>,
    /// The link that started it.
    link: Option<Url>,
    /// Whether the page the tab was on still loaded.
    unfinished: bool,
}

/// The page as text that opens from a file: its links and pictures keep their full address.
const SAVED_PAGE: &str = r##"(() => {
    if (document.contentType !== "text/html") return new XMLSerializer().serializeToString(document);
    const copy = document.documentElement.cloneNode(true), full = address => {
        try { return address.startsWith("#") ? address : new URL(address, document.baseURI).href; } catch { return address; }
    };
    for (const name of ["href", "src", "action", "poster"])
        for (const element of [...copy.querySelectorAll(`[${name}]`)]) element.setAttribute(name, full(element.getAttribute(name).trim()));
    for (const element of copy.querySelectorAll("[srcset]"))
        element.setAttribute("srcset", element.getAttribute("srcset").replace(/(^|,)(\s*)([^\s,]\S*)/g, (_, comma, space, address) => comma + space + full(address)));
    for (const element of copy.querySelectorAll("meta[charset], meta[http-equiv=content-type i]")) element.remove();
    copy.querySelector("head")?.insertAdjacentHTML("afterbegin", '<meta charset="utf-8">');
    const type = document.doctype;
    return (type ? new XMLSerializer().serializeToString(type) + "\n" : "") + copy.outerHTML;
})()"##;

/// How long after a visit a new title of the page goes to the history, in milliseconds.
const TITLE_SETTLES: u64 = 10_000;

/// How many pages of the history the interface can ask for at a time.
const MOST_FOUND: u64 = 5_000;
const MOST_ICONS: usize = 200;

/// The last page of a tab that went into the history.
struct Visit {
    url: String,
    title: String,
    time: u64,
    /// The page went to this address by itself.
    by_page: bool,
}

/// How many finished downloads the list keeps.
const MAX_DOWNLOADS: usize = 50;
/// How many closed tabs can be reopened.
const MAX_CLOSED_TABS: usize = 60;
const PART_PREFIX: &str = "Unfinished download ";

/// How many characters of a page's message are shown.
const MESSAGE_LIMIT: usize = 10_000;
const VALUE_LIMIT: usize = 100_000;
const LABEL_LIMIT: usize = 1_000;
/// How many tabs pages can open after a press.
const PAGE_TABS: u32 = 3;
/// How many files a page can save after a press.
const PAGE_FILES: u32 = 10;
/// A page can give itself an address of many megabytes, which would hold up the interface.
pub(super) const ADDRESS_LIMIT: usize = 65_536;

fn shown_address(url: &Url) -> &str {
    // The text of a parsed address is ASCII, so it can be cut anywhere.
    &url.as_str()[..url.as_str().len().min(ADDRESS_LIMIT)]
}

/// The engine shows this page in place of a file it cannot display.
const PAGE_KIND: &str = r#"(function() {
    const body = document.body;
    if (!body) return "";
    // The tab can have moved on, so the page itself says which address this is about.
    if (document.querySelector("main > svg.mark + h1 + #explain ~ details"))
        return (document.getElementById("bytes")?.textContent ? "certificate " : "error ") + location.href;
    return body.childElementCount === 1 && !document.title &&
        /^Unknown content type \(.+\)\.$/.test(body.textContent.trim()) ? "file " + location.href : "";
})()"#;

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

/// The page's title, cut so that a page cannot slow the interface or fill the profile with it.
pub(super) fn short_title(view: &WebView) -> Option<String> {
    // Direction marks would let a page turn round the text that follows its title.
    let title = view.page_title()?.replace(
        |mark| matches!(mark, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'),
        "",
    );
    match title.char_indices().nth(300) {
        Some((end, _)) => Some(title[..end].to_owned()),
        None => Some(title),
    }
}

/// An address for a place that everyone can see, such as the title of the window.
pub(super) fn address_without_login(mut url: Url) -> String {
    let _ = url.set_username("");
    let _ = url.set_password(None);
    let (name, page) = match url.as_str().strip_prefix("servo:") {
        Some(page) => ("armature:", page),
        None => ("", url.as_str()),
    };
    name.chars().chain(page.chars()).take(300).collect()
}

pub(super) fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

/// Tell Windows that a file came from the web, so that it warns before it runs a program.
fn mark_from_web(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        // A drive that is not NTFS has no place for the mark.
        if let Err(error) = fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n") {
            log::warn!("Could not mark a download as from the web: {error}");
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = path;
}

/// What a finished transfer reports: where the file went, how big it is and when it was done.
fn saved_transfer(path: &std::path::Path, bytes: usize) -> Value {
    json!({
        "name": path.file_name().unwrap_or_default().to_string_lossy(),
        "status": format!("Saved to {}", path.display()), "active": false, "path": path,
        "bytes": bytes, "finished": now_millis(),
    })
}

/// Delete the file that a crash left behind, but nothing else that the profile could name.
fn remove_part(transfer: &Value) {
    let Some(path) = transfer["part"].as_str().map(std::path::Path::new) else {
        return;
    };
    let ours = path.parent() == dirs::download_dir().as_deref() &&
        path.extension().is_some_and(|end| end == "part") &&
        path.file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(PART_PREFIX));
    if ours && let Err(error) = fs::remove_file(path) {
        log::warn!("Could not remove an unfinished download: {error}");
    }
}

const NO_FOLDER: &str = "Failed: this computer has no Downloads folder";

fn failed_transfer(status: &str) -> Value {
    json!({"status": status, "active": false, "finished": now_millis()})
}

/// Hand a file or folder to the desktop's default application for it.
#[cfg(not(target_os = "windows"))]
fn open_with_desktop(path: &std::path::Path) -> bool {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(target_os = "macos"))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .is_ok()
}

/// The words for the interface when no app of the system takes a link.
fn no_app(url: &Url) -> String {
    let address: String = url.as_str().chars().take(LABEL_LIMIT).collect();
    format!("otherApp:{address}")
}

/// Open a path or a link as the Windows desktop does, and say later whether that worked.
#[cfg(target_os = "windows")]
pub(crate) fn shell_open(target: &std::ffi::OsStr, done: impl FnOnce(bool) + Send + 'static) {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    let wide = |text: &std::ffi::OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, target) = (wide("open".as_ref()), wide(target));
    // Windows can show a dialog first, whose own message loop must not run inside that of the browser.
    let thread = std::thread::Builder::new().name("DesktopOpen".to_owned());
    let started = thread.spawn(move || {
        const SW_SHOWNORMAL: i32 = 1;
        const CANCELLED: i32 = 1223;
        // SAFETY: Both strings end in a null and live until the call returns, and COM is left as often
        // as it was entered.
        let opened = unsafe {
            let flags = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
            let entered = CoInitializeEx(std::ptr::null(), flags as u32) >= 0;
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                lpVerb: verb.as_ptr(),
                lpFile: target.as_ptr(),
                nShow: SW_SHOWNORMAL,
                ..std::mem::zeroed()
            };
            // A person who closes the choice of an app has their answer.
            let opened = ShellExecuteExW(&mut info) != 0 ||
                std::io::Error::last_os_error().raw_os_error() == Some(CANCELLED);
            if entered {
                CoUninitialize();
            }
            opened
        };
        done(opened);
    });
    if let Err(error) = started {
        log::warn!("Could not start a thread to open a file: {error}");
    }
}

/// A crash in the middle of a save leaves a copy of the profile behind.
fn remove_unfinished_saves(dir: &std::path::Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        // The names that `tempfile` makes.
        if name.to_str().is_some_and(|name| {
            name.len() == 10 &&
                name.strip_prefix(".tmp")
                    .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_alphanumeric()))
        }) && entry.metadata().is_ok_and(|about| {
            // A file that is young can belong to another program that starts now.
            let age = about.modified().ok().and_then(|time| time.elapsed().ok());
            about.is_file() && age.is_some_and(|age| age.as_secs() > 60)
        }) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

struct ClosedTab {
    tab: Rc<SavedTab>,
    id: String,
}

pub(crate) struct Chrome {
    pub(crate) view: WebView,
    pub(crate) context: Rc<OffscreenRenderingContext>,
    /// The interface has a new frame to paint. Until it does, its last frame is drawn again as it is.
    pub(crate) frame_ready: Rc<Cell<bool>>,
    /// How many frames the interface has drawn.
    frames: Rc<Cell<u64>>,
    /// The next surface, and the frame after which it is drawn.
    next_surface: Cell<Option<(Surface, u64)>>,
    /// Whether the interface has taken its place in this window, or has said that it shows nothing.
    placed: Cell<bool>,
    /// The colour of the window until then.
    pub(crate) ground: Cell<[u8; 3]>,
    /// The theme that `ground` belongs to.
    ground_theme: RefCell<(Value, &'static str)>,
    empty_since: Cell<Option<(WebViewId, std::time::Instant)>>,
    /// The tab that the interface says it shows, and the frame after which it does.
    shows: Cell<Option<(WebViewId, u64)>>,
    /// The tab in front, and since when it took the place of another one.
    in_front: Cell<Option<(WebViewId, Option<std::time::Instant>)>>,
    /// The size the interface was last asked to take.
    laid_out: Cell<(f32, f32)>,
    /// The last of those sizes that it has taken, and the last frame before it said so.
    sized: Cell<(f32, f32)>,
    sized_frame: Cell<u64>,
    /// When a new window's interface first had a place.
    first_place: Cell<Option<std::time::Instant>>,
    messages: Rc<Messages>,
    ready: Cell<bool>,
    /// When a new tab asked for the address field, until the field has the keyboard.
    pub(super) address_focus_pending: Cell<Option<u64>>,
    last_state: RefCell<Value>,
    /// How many states the interface has not answered yet. The next one waits, so that a burst of changes makes no queue.
    unanswered: Rc<Cell<u32>>,
    last_browser: RefCell<Value>,
    visits: RefCell<HashMap<String, Visit>>,
    /// Tabs with a new page that the person asked for, by their id.
    asked_pages: RefCell<HashSet<String>>,
    /// Tabs whose first page was stopped, which are new tabs again.
    emptied: RefCell<HashSet<WebViewId>>,
    /// Tabs whose page was stopped or left before it was complete.
    left_unfinished: RefCell<HashSet<WebViewId>>,
    /// Tabs that came back and whose first page was stopped. They keep the address and the history.
    stopped: RefCell<HashMap<WebViewId, Rc<SavedTab>>>,
    /// The address of a new tab's first page that was stopped, which goes back to its address field.
    unsent: RefCell<HashMap<WebViewId, Url>>,
    /// How many documents each tab loaded, which tells a new page from one that renames itself.
    loads: RefCell<HashMap<WebViewId, u32>>,
    /// Tabs that go back (or forward) as soon as the engine knows their restored history.
    late_steps: RefCell<HashMap<WebViewId, bool>>,
    /// Steps in the history that the engine has not begun: how far, below zero for back, and where
    /// from and to.
    steps: RefCell<HashMap<WebViewId, VecDeque<(isize, Option<Url>, Option<Url>)>>>,
    /// Addresses that were files, so a step forward to them has no page to show.
    skipped_addresses: RefCell<HashSet<Url>>,
    /// Tabs that go back from a page for a file: its address and the one they return to.
    returns: RefCell<HashMap<WebViewId, (Url, Url)>>,
    /// Tabs with a page that never said it started, as the page for a file does.
    odd_pages: RefCell<HashSet<WebViewId>>,
    /// Since when a page that still loads can be read.
    readable_since: RefCell<HashMap<WebViewId, std::time::Instant>>,
    /// The press that already explained a page's own move to another address.
    press_used: Cell<Option<std::time::Instant>>,
    recently_closed: RefCell<Vec<ClosedTab>>,
    /// The number the interface gave the tabs it closes together, or 0.
    closing_batch: Cell<u64>,
    /// Reopened tabs, with the id each one had before.
    reopened: RefCell<HashMap<WebViewId, String>>,
    /// The group that each reopened tab had when it closed.
    regrouped: RefCell<HashMap<WebViewId, Value>>,
    /// Each tab's history as of the last update, for a tab that is closed and then reopened.
    tab_history: RefCell<HashMap<WebViewId, Option<Rc<SavedTab>>>>,
    /// Tabs that show an engine page in place of the address they asked for, with that address.
    failed: Rc<RefCell<HashMap<WebViewId, HashSet<Url>>>>,
    /// Tabs whose page has not yet said whether it is a real one.
    unchecked: Rc<RefCell<HashSet<WebViewId>>>,
    distrusted: Rc<RefCell<HashSet<String>>>,
    /// The page each open dialog belongs to.
    dialog_pages: RefCell<HashMap<u64, Option<String>>>,
    navigations: RefCell<HashMap<WebViewId, Navigation>>,
    /// When the user last pressed the pointer or Enter on the page.
    /// The last press was a middle click or Ctrl+click, which opens a tab behind the page.
    pub(crate) press_opens_behind: Cell<bool>,
    pub(crate) last_press: Cell<Option<std::time::Instant>>,
    /// The page of that press, as a press in one page gives nothing to another one.
    pub(crate) pressed_page: Cell<Option<WebViewId>>,
    /// When the person last pressed a key or a button in a page, and in which one.
    pub(crate) last_use: Cell<Option<(WebViewId, std::time::Instant)>>,
    /// How many tabs pages opened since that press, and whether a notice said that they stopped.
    pub(crate) page_tabs: RefCell<HashMap<WebViewId, (u32, bool)>>,
    /// How many files pages saved since the last press, and whether a notice said that they stopped.
    pub(crate) page_files: RefCell<HashMap<WebViewId, (u32, bool)>>,
    /// Where the interface asked to be drawn.
    pub(crate) surface: Cell<Surface>,
    /// The size of the window's content area, which the interface needs to size its surfaces.
    pub(crate) window_size: Cell<(f32, f32)>,
    /// How the interface has arranged this window's tabs into lines. It is opaque to the shell,
    /// which only keeps it with the session.
    pub(crate) lines: RefCell<Value>,
    /// The interface is dragging something and wants to be told where the pointer is until the
    /// button comes up, because the pointer leaves its view as it drags.
    pub(crate) capture: Cell<bool>,
    /// Each tab's site, and its icon as the interface is given it. An entry is dropped when the icon
    /// changes, and made again the next time the tabs are described.
    icons: RefCell<HashMap<servo::WebViewId, (Option<String>, Option<String>)>>,
    /// The last title of each tab that came back and has not loaded its page yet.
    asleep: RefCell<HashMap<servo::WebViewId, Option<String>>>,
    transfers: Rc<Transfers>,
    /// When the interface last asked whether to close with a download under way, and whether the
    /// whole browser was to close.
    /// Answers to `profile.*` requests, which arrive from the profile data thread.
    profile_replies: Receiver<Value>,
    profile_sender: Sender<Value>,
    proxy: EventLoopProxy<AppEvent>,
    /// What the interface has to say about files and links that no app of the system took.
    refused: Arc<Mutex<Vec<String>>>,
    /// Dialogs pages have open, oldest first, each with the number the interface answers it by.
    dialogs: RefCell<Vec<(u64, WebViewId, PageDialog)>>,
    next_dialog: Cell<u64>,
    /// How many messages the page of each tab has shown, whether the user stopped them, and its site.
    messages_shown: RefCell<HashMap<WebViewId, (usize, bool, Option<String>)>>,
    /// The answers about the local network, which hold until the page of the tab leaves: the site of
    /// the tab, the site that asked, the place and the answer.
    local_answers: RefCell<HashMap<WebViewId, Vec<(String, String, &'static str, bool)>>>,
    /// A message of each document that spoke in a tab, and when the person left the document.
    speakers: RefCell<HashMap<WebViewId, Vec<(EmbedderControlId, Option<std::time::Instant>)>>>,
    /// The newest menu of the interface's own fields that was handed to it.
    field_menu: Cell<u64>,
    /// The zoom steps that wait for the next update. No step means the actual size.
    zoom_steps: RefCell<Vec<(WebViewId, Option<f32>)>>,
    /// The site that the zoom of each tab belongs to.
    zoom_sites: RefCell<HashMap<WebViewId, Option<String>>>,
    /// The zoom of the sites in a privacy window, which is not saved.
    private_zooms: RefCell<BTreeMap<String, f32>>,
    /// The pages that must still answer, and whether a timer looks at them soon.
    silences: RefCell<HashMap<WebViewId, Silence>>,
    silence_timer: Arc<AtomicBool>,
    restarts: RefCell<Vec<std::time::Instant>>,
}

fn interface_address() -> Url {
    // Percent encode the bundled document without form encoding's special handling of spaces.
    use std::fmt::Write;
    let mut data = String::from("data:text/html;charset=utf-8,");
    for byte in INTERFACE.bytes() {
        write!(data, "%{byte:02X}").expect("writing to a String");
    }
    Url::parse(&data).expect("valid chrome data URL")
}

impl Chrome {
    pub(crate) fn new(
        state: &RunningAppState,
        window: &Rc<ServoShellWindow>,
        context: Rc<OffscreenRenderingContext>,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Self {
        let messages = Rc::new(Messages::default());
        let frame_ready = Rc::new(Cell::new(true));
        let transfers = if window.is_privacy() {
            Transfers::new(Vec::new())
        } else {
            state.browser_data.borrow().transfers.clone()
        };
        let frames = Rc::new(Cell::new(0));
        let view = WebViewBuilder::new(state.servo(), context.clone())
            .url(interface_address())
            .hidpi_scale_factor(window.platform_window().hidpi_scale_factor())
            .hidden_from_devtools(true)
            .delegate(Rc::new(ChromeDelegate {
                window: Rc::downgrade(window),
                messages: messages.clone(),
                frame_ready: frame_ready.clone(),
                frames: frames.clone(),
            }))
            .build();
        view.show();
        let (profile_sender, profile_replies) = mpsc::channel();
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        watch_portal_scheme(proxy.clone());
        Self {
            view,
            frame_ready,
            frames,
            next_surface: Cell::new(None),
            placed: Cell::new(false),
            ground: Cell::new(first_ground(state, window)),
            ground_theme: RefCell::default(),
            empty_since: Cell::new(None),
            shows: Cell::new(None),
            in_front: Cell::new(None),
            laid_out: Cell::default(),
            sized: Cell::default(),
            sized_frame: Cell::new(0),
            first_place: Cell::new(None),
            context,
            messages,
            ready: Cell::new(false),
            address_focus_pending: Cell::new(None),
            last_state: RefCell::new(Value::Null),
            unanswered: Rc::default(),
            last_browser: RefCell::new(Value::Null),
            visits: RefCell::new(HashMap::new()),
            asked_pages: RefCell::default(),
            emptied: RefCell::default(),
            left_unfinished: RefCell::default(),
            stopped: RefCell::default(),
            unsent: RefCell::default(),
            loads: RefCell::default(),
            late_steps: RefCell::default(),
            steps: RefCell::default(),
            press_used: Cell::new(None),
            skipped_addresses: RefCell::default(),
            returns: RefCell::default(),
            odd_pages: RefCell::default(),
            readable_since: RefCell::default(),
            press_opens_behind: Cell::new(false),
            recently_closed: RefCell::new(Vec::new()),
            closing_batch: Cell::new(0),
            reopened: RefCell::new(HashMap::new()),
            regrouped: RefCell::new(HashMap::new()),
            tab_history: RefCell::new(HashMap::new()),
            navigations: RefCell::new(HashMap::new()),
            failed: Rc::default(),
            unchecked: Rc::default(),
            distrusted: state.browser_data.borrow().distrusted.clone(),
            dialog_pages: RefCell::new(HashMap::new()),
            last_press: Cell::new(None),
            pressed_page: Cell::new(None),
            last_use: Cell::new(None),
            page_tabs: RefCell::default(),
            page_files: RefCell::default(),
            surface: Cell::default(),
            window_size: Cell::default(),
            lines: RefCell::new(Value::Null),
            capture: Cell::new(false),
            restarts: RefCell::default(),
            icons: RefCell::new(HashMap::new()),
            asleep: RefCell::default(),
            transfers,
            profile_replies,
            profile_sender,
            proxy,
            refused: Arc::default(),
            dialogs: RefCell::new(Vec::new()),
            next_dialog: Cell::new(1),
            messages_shown: RefCell::default(),
            local_answers: RefCell::default(),
            speakers: RefCell::default(),
            field_menu: Cell::new(0),
            zoom_steps: RefCell::default(),
            zoom_sites: RefCell::default(),
            private_zooms: RefCell::default(),
            silences: RefCell::default(),
            silence_timer: Arc::default(),
        }
    }

    /// Start the interface again after its page crashed. One that crashes at once each time is left alone.
    fn restart(&self) -> bool {
        let mut restarts = self.restarts.borrow_mut();
        restarts.retain(|at| at.elapsed() < std::time::Duration::from_secs(60));
        if restarts.len() >= 3 {
            log::error!("The interface crashed 3 times in a minute");
            return false;
        }
        restarts.push(std::time::Instant::now());
        self.ready.set(false);
        self.capture.set(false);
        self.unanswered.set(0);
        self.last_state.replace(Value::Null);
        self.last_browser.replace(Value::Null);
        self.view.load(interface_address());
        true
    }

    /// Ask before a close that would lose a download. A second try soon after closes anyway.
    pub(crate) fn hold_close(&self, quit: bool) -> bool {
        let list = self.transfers.list.borrow();
        // Another window goes on with the download: one owner is the profile, one is this window.
        let goes_on = !quit && Rc::strong_count(&self.transfers) > 2;
        let busy = !goes_on && list.iter().any(|t| t["active"] == true);
        let since = self.transfers.asked.get().map(|(at, _)| at.elapsed());
        if !busy || !self.ready.get() {
            return false;
        }
        // A double click or a held key is one try.
        if since.is_some_and(|since| since < std::time::Duration::from_millis(600)) {
            return true;
        }
        if since.is_some_and(|since| since < std::time::Duration::from_secs(10)) {
            return false;
        }
        self.transfers
            .asked
            .set(Some((std::time::Instant::now(), quit)));
        self.open_panel("closing");
        true
    }

    /// Where a tab returns to while it still shows the page for a file.
    fn returns_to(&self, view: &WebView) -> Option<Url> {
        let returns = self.returns.borrow();
        let (file, back) = returns.get(&view.id())?;
        (view.url().as_ref() == Some(file)).then(|| back.clone())
    }

    /// Whether a page is new and can still prove to be a file.
    fn may_be_file(&self, view: &WebView) -> bool {
        let id = view.id();
        self.odd_pages.borrow().contains(&id) && self.unchecked.borrow().contains(&id) ||
            self.navigations
                .borrow()
                .get(&id)
                .is_some_and(|n| n.from.is_some() && n.from != view.url())
    }

    /// Whether the last page stays in the picture, because the tab has nothing of its own yet and
    /// the interface does not cover it with a home page.
    pub(crate) fn keeps_last_page(&self, view: &WebView, only: bool, covered: bool) -> bool {
        // A page must not stand under the address of another tab, so both change together.
        let now = std::time::Instant::now();
        let since = match self.in_front.get() {
            Some((id, since)) if id == view.id() => since,
            before => {
                let since = before.map(|_| now);
                self.in_front.set(Some((view.id(), since)));
                since
            },
        };
        let told = self
            .shows
            .get()
            .is_some_and(|(id, frame)| id == view.id() && self.frames.get() > frame);
        let is_new =
            since.is_some_and(|since| since.elapsed() < std::time::Duration::from_millis(1000));
        if is_new && !covered && !told {
            return true;
        }
        let leaves = self.returns_to(view).is_some();
        let empty = view.url().is_none_or(|url| {
            url.as_str() == "about:blank" || url.as_str().starts_with("servo:newtab")
        });
        if covered || !(empty && !only || leaves || self.may_be_file(view)) {
            self.empty_since.set(None);
            return false;
        }
        let since = self.empty_since.get().filter(|(id, _)| *id == view.id());
        let (id, since) = since.unwrap_or((view.id(), now));
        self.empty_since.set(Some((id, since)));
        // The interface always covers a new tab, but its first frame can take a while.
        let home = view
            .url()
            .is_some_and(|url| url.as_str().starts_with("servo:newtab"));
        since.elapsed() < std::time::Duration::from_millis(if leaves || home { 3000 } else { 400 })
    }

    /// Whether the tab waits for its first page, which has nothing to draw until it answers.
    pub(crate) fn waits_for_first_page(&self, view: &WebView) -> bool {
        self.stopped.borrow().contains_key(&view.id()) ||
            view.load_status() != LoadStatus::Complete &&
                view.url().is_none_or(|url| url.as_str() == "about:blank")
    }

    fn stopped_tab(&self, id: WebViewId) -> Option<Rc<SavedTab>> {
        self.stopped.borrow().get(&id).cloned()
    }

    /// The interface has its new size, so its next frame can be shown.
    fn surface_resized(&self, size: (f64, f64), frame: u64) {
        let laid_out = self.laid_out.get();
        let same = |a: f64, b: f32| (a - f64::from(b)).abs() < 1.5;
        if same(size.0, laid_out.0) && same(size.1, laid_out.1) {
            self.sized.set(laid_out);
            self.sized_frame.set(frame);
        }
        if let Some((surface, u64::MAX)) = self.next_surface.get() &&
            self.sized.get() == laid_out
        {
            self.next_surface.set(Some((surface, frame)));
        }
    }

    /// The surface to lay the interface out for, which can still wait for its frame.
    pub(crate) fn surface_to_lay_out(&self) -> Surface {
        let next = self.next_surface.get();
        next.map_or_else(|| self.surface.get(), |(surface, _)| surface)
    }

    /// The next frames still show the interface at its last size.
    pub(crate) fn wait_for_size(&self, width: f32, height: f32, resized: bool) {
        self.laid_out.set((width, height));
        if let Some((surface, frame)) = self.next_surface.get() {
            let frame = match (resized, frame) {
                (true, _) => u64::MAX,
                // It has this size already, so any new frame will do.
                (false, u64::MAX) if self.sized.get() == (width, height) => self.frames.get(),
                _ => frame,
            };
            self.next_surface.set(Some((surface, frame)));
        }
    }

    /// Whether the interface of a new window has not taken its place yet.
    pub(crate) fn is_awaited(&self) -> bool {
        if self.placed.get() {
            return false;
        }
        let surface = self.surface.get();
        // Its first size can come from before the window had its own.
        let half = surface.inset.0 > 0.0 && surface.width + 1.0 < self.window_size.get().0;
        let mut awaited = surface.is_empty() || half;
        if !awaited && surface.inset.0 > 0.0 {
            // Its picture can still have the first size, but the window must not wait for ever.
            let since = self
                .first_place
                .get()
                .unwrap_or_else(std::time::Instant::now);
            self.first_place.set(Some(since));
            let drawn = self.sized.get() == self.laid_out.get() &&
                self.frames.get() > self.sized_frame.get();
            awaited = !drawn && since.elapsed() < std::time::Duration::from_millis(300);
        }
        self.placed.set(!awaited);
        awaited
    }

    /// The surface to draw now, which changes together with the frame that belongs to it.
    pub(crate) fn current_surface(&self) -> Surface {
        if let Some((surface, frame)) = self.next_surface.get() &&
            self.frames.get() > frame
        {
            self.next_surface.set(None);
            self.surface.set(surface);
        }
        self.surface.get()
    }

    /// Whether a moment ago the user pressed something that brings a new tab to the front.
    pub(crate) fn pressed_for_tab(&self) -> bool {
        !self.press_opens_behind.get() &&
            self.last_press
                .get()
                .is_some_and(|press| press.elapsed() < std::time::Duration::from_secs(5))
    }

    /// Whether the person used this page a moment ago.
    pub(crate) fn page_was_used(&self, page: WebViewId) -> bool {
        self.last_use
            .get()
            .is_some_and(|(id, at)| id == page && at.elapsed() < std::time::Duration::from_secs(5))
    }

    /// The person pressed something in this page, which can open tabs and save files again.
    pub(crate) fn note_press(&self, page: WebViewId) {
        self.last_press.set(Some(std::time::Instant::now()));
        self.pressed_page.set(Some(page));
        self.page_tabs.borrow_mut().remove(&page);
        self.page_files.borrow_mut().remove(&page);
    }

    /// Whether a page can open one more tab. A press starts the count again.
    pub(crate) fn may_open_tab(&self, page: WebViewId) -> bool {
        self.count_for_page(&self.page_tabs, page, PAGE_TABS, "tabsStopped")
    }

    /// Whether a page can do one more thing that it can do only once without a press.
    fn count_for_page(
        &self,
        counts: &RefCell<HashMap<WebViewId, (u32, bool)>>,
        page: WebViewId,
        most: u32,
        notice: &str,
    ) -> bool {
        let pressed = self.pressed_page.get() == Some(page) &&
            self.last_press
                .get()
                .is_some_and(|press| press.elapsed() < PRESS_EXPLAINS_A_MOVE);
        let limit = if pressed { most } else { 1 };
        let mut counts = counts.borrow_mut();
        let (count, told) = counts.entry(page).or_default();
        let stopped = *count >= limit;
        *count = count.saturating_add(1);
        let tell = stopped && !std::mem::replace(told, *told || stopped);
        if tell {
            self.open_panel(notice);
        }
        !stopped
    }

    pub(crate) fn show_dialog(&self, webview: WebViewId, dialog: PageDialog) {
        let dialog = match dialog {
            PageDialog::Simple(message) => {
                let mut speakers = self.speakers.borrow_mut();
                let speakers = speakers.entry(webview).or_default();
                let id = message.id();
                match speakers
                    .iter_mut()
                    .find(|(speaker, _)| speaker.pipeline_id == id.pipeline_id)
                {
                    // The script of a page that was left still runs, and it would speak for the next page.
                    Some((_, Some(left)))
                        if left.elapsed() < STEP_LIMIT || self.is_waiting(webview) =>
                    {
                        message.dismiss();
                        return;
                    },
                    Some((_, left)) => *left = None,
                    None => speakers.push((id, None)),
                }
                let mut shown = self.messages_shown.borrow_mut();
                let (count, stopped, _) = shown.entry(webview).or_default();
                *count += 1;
                if *stopped {
                    message.dismiss();
                    return;
                }
                PageDialog::Simple(message)
            },
            PageDialog::Permission(request, same) => {
                if let Some(place) = local_place(request.feature()) {
                    let answer = self
                        .local_answers
                        .borrow()
                        .get(&webview)
                        .and_then(|answers| {
                            answers
                                .iter()
                                .find(|(_, origin, known, _)| {
                                    origin == request.origin() && *known == place
                                })
                                .map(|(.., answer)| *answer)
                        });
                    match answer {
                        Some(true) => return request.allow(),
                        Some(false) => return request.deny(),
                        None => {},
                    }
                    for (_, view, dialog) in self.dialogs.borrow_mut().iter_mut() {
                        if let PageDialog::Permission(open, same) = dialog &&
                            *view == webview &&
                            local_place(open.feature()) == Some(place) &&
                            open.origin() == request.origin()
                        {
                            same.push(request);
                            return;
                        }
                    }
                }
                PageDialog::Permission(request, same)
            },
            other => other,
        };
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

    /// Close the dialogs of a page that the person leaves, and keep it silent until the next one is here.
    fn leave_page(&self, webview: WebViewId) {
        if let Some(speakers) = self.speakers.borrow_mut().get_mut(&webview) {
            for (_, left) in speakers {
                *left = Some(std::time::Instant::now());
            }
        }
        self.local_answers.borrow_mut().remove(&webview);
        self.dismiss_dialogs_for(webview);
    }

    /// The tab arrived, perhaps at a page that it left before. The engine silences a page that is gone.
    fn arrive(&self, webview: WebViewId) {
        self.speakers.borrow_mut().remove(&webview);
    }

    /// The engine moved in the history of a tab, whose page comes later when it must load again.
    pub(crate) fn history_changed(&self, view: &WebView) {
        let step = self
            .steps
            .borrow_mut()
            .get_mut(&view.id())
            .and_then(VecDeque::pop_front);
        if let Some((steps, from, Some(target))) = step &&
            from == view.url() &&
            from.as_ref() != Some(&target)
        {
            self.navigations.borrow_mut().insert(
                view.id(),
                Navigation {
                    started: std::time::Instant::now(),
                    from,
                    asked: Some(target),
                    by_page: false,
                    step: Some(steps),
                    link: None,
                    unfinished: view.load_status() != LoadStatus::Complete,
                },
            );
            return;
        }
        // A page that is still in memory comes back at once, and no load reports it.
        let mut navigations = self.navigations.borrow_mut();
        if navigations
            .get(&view.id())
            .is_some_and(|navigation| navigation.step.is_some() && navigation.asked == view.url())
        {
            navigations.remove(&view.id());
            self.asked_pages.borrow_mut().insert(view.id().to_string());
        }
        drop(navigations);
        if !self.is_waiting(view.id()) {
            self.arrive(view.id());
        }
    }

    /// Whether a message comes from the page that the user leaves, while the next one is on its way.
    pub(crate) fn leaves_source_of(&self, view: &WebView, control: EmbedderControlId) -> bool {
        self.navigations
            .borrow()
            .get(&view.id())
            .is_some_and(|navigation| {
                !navigation.by_page &&
                    navigation.from == view.url() &&
                    navigation.asked != navigation.from
            }) &&
            view.shows_source_of(control)
    }

    pub(crate) fn change_zoom(&self, view: WebViewId, step: Option<f32>) {
        self.zoom_steps.borrow_mut().push((view, step));
    }

    /// A site has one zoom, in every tab and after a restart.
    fn update_zooms(&self, window: &ServoShellWindow, state: &RunningAppState) {
        let privacy = window.is_privacy();
        let with_zooms = |work: &mut dyn FnMut(&mut BTreeMap<String, f32>)| {
            if privacy {
                work(&mut self.private_zooms.borrow_mut());
            } else {
                work(&mut state.browser_data.borrow_mut().zooms);
            }
        };
        for (id, step) in self.zoom_steps.take() {
            let Some(view) = window.webview_by_id(id) else {
                continue;
            };
            view.set_page_zoom(step.map_or(1.0, |step| view.page_zoom() + step));
            let zoom = view.page_zoom();
            window.set_needs_update();
            let Some(site) = view.url().as_ref().and_then(zoom_site) else {
                continue;
            };
            with_zooms(&mut |zooms| {
                if (zoom - 1.0).abs() < 0.01 {
                    zooms.remove(&site);
                } else {
                    zooms.insert(site.clone(), zoom);
                }
            });
            if !privacy {
                state.browser_data.borrow_mut().save(false);
            }
            for other in state.windows().iter() {
                if other.is_privacy() != privacy || privacy && other.id() != window.id() {
                    continue;
                }
                for (_, other_view) in other.webviews() {
                    if !other_view.is_dormant() &&
                        other_view.url().as_ref().and_then(zoom_site).as_ref() == Some(&site)
                    {
                        other_view.set_page_zoom(zoom);
                        other.set_needs_update();
                    }
                }
            }
        }
        let views = window.webviews();
        let mut sites = self.zoom_sites.borrow_mut();
        sites.retain(|id, _| views.iter().any(|(view, _)| view == id));
        for (id, view) in views {
            let Some(url) = view.url().filter(|_| !view.is_dormant()) else {
                continue;
            };
            let site = zoom_site(&url);
            if sites.get(&id) == Some(&site) {
                continue;
            }
            let mut zoom = 1.0;
            if let Some(site) = &site {
                with_zooms(&mut |zooms| zoom = zooms.get(site).copied().unwrap_or(1.0));
            }
            if (view.page_zoom() - zoom).abs() > 0.01 {
                view.set_page_zoom(zoom);
            }
            sites.insert(id, site);
        }
    }

    /// A page got an event, or must load again, and has to answer.
    pub(crate) fn expect_answer(&self, view: &WebView, event: Option<InputEventId>) {
        if !servo::opts::get().multiprocess || view.is_dormant() || view.id() == self.view.id() {
            return;
        }
        self.silences
            .borrow_mut()
            .entry(view.id())
            .and_modify(|silence| silence.latest = event.or(silence.latest))
            .or_insert_with(|| Silence::new(event));
        self.look_at_silences_in(ASK_AFTER);
    }

    pub(crate) fn note_answer(&self, view: WebViewId, event: InputEventId) {
        let mut silences = self.silences.borrow_mut();
        let Some(silence) = silences.get_mut(&view) else {
            return;
        };
        if silence.latest == Some(event) {
            silences.remove(&view);
        } else if silence.event == Some(event) {
            *silence = Silence::new(silence.latest);
        } else {
            return;
        }
        drop(silences);
        self.close_silence_question(view);
    }

    fn close_silence_question(&self, view: WebViewId) {
        self.dialogs
            .borrow_mut()
            .retain(|(_, id, dialog)| *id != view || !matches!(dialog, PageDialog::Silent));
    }

    fn look_at_silences_in(&self, wait: std::time::Duration) {
        if self.silence_timer.swap(true, Ordering::AcqRel) {
            return;
        }
        let (running, proxy) = (self.silence_timer.clone(), self.proxy.clone());
        let started = std::thread::Builder::new()
            .name("Armature page watch".into())
            .spawn(move || {
                std::thread::sleep(wait);
                running.store(false, Ordering::Release);
                let _ = proxy.send_event(AppEvent::Waker(None));
            });
        if started.is_err() {
            self.silence_timer.store(false, Ordering::Release);
        }
    }

    /// Ask the pages that stay silent whether they run, and tell the user about those that do not.
    fn watch_silences(&self, window: &ServoShellWindow) {
        if self.silences.borrow().is_empty() {
            return;
        }
        let now = std::time::Instant::now();
        let (mut ask, mut tell, mut fine, mut next) = (vec![], vec![], vec![], None);
        self.silences.borrow_mut().retain(|id, silence| {
            let Some(view) = window.webview_by_id(*id).filter(|view| !view.is_dormant()) else {
                return false;
            };
            if silence.answered.load(Ordering::Acquire) {
                fine.push(*id);
                return false;
            }
            // A message of the page holds it until the user answers.
            if self.dialogs.borrow().iter().any(|(_, view, dialog)| {
                view == id && dialog.is_modal() && !matches!(dialog, PageDialog::Silent)
            }) {
                silence.since = now;
            }
            let quiet = now.saturating_duration_since(silence.since);
            if !silence.asked && quiet >= ASK_AFTER {
                silence.asked = true;
                ask.push((view, silence.answered.clone()));
            } else if silence.asked && !silence.told && quiet >= SILENT_AFTER {
                silence.told = true;
                tell.push(*id);
            }
            if !silence.told {
                let limit = if silence.asked {
                    SILENT_AFTER
                } else {
                    ASK_AFTER
                };
                let wait = (silence.since + limit).saturating_duration_since(now);
                next = Some(next.map_or(wait, |next: std::time::Duration| next.min(wait)));
            }
            true
        });
        for (view, answered) in ask {
            let proxy = self.proxy.clone();
            view.ask_whether_page_runs(move || {
                answered.store(true, Ordering::Release);
                let _ = proxy.send_event(AppEvent::Waker(None));
            });
        }
        for id in fine {
            self.close_silence_question(id);
        }
        for id in tell {
            self.show_dialog(id, PageDialog::Silent);
        }
        if let Some(wait) = next {
            self.look_at_silences_in(wait.max(std::time::Duration::from_millis(100)));
        }
    }

    pub(crate) fn dismiss_dialogs_for(&self, webview: WebViewId) {
        self.silences.borrow_mut().remove(&webview);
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
            *view == webview && !matches!(dialog, PageDialog::Permission(..))
        })
    }

    /// Whether a page has a question of any kind, a permission request included.
    pub(crate) fn asks(&self, webview: WebViewId) -> bool {
        self.dialogs
            .borrow()
            .iter()
            .any(|(_, view, _)| *view == webview)
    }

    fn answer_dialog(&self, window: &ServoShellWindow, state: &RunningAppState, response: &Value) {
        let Some(id) = response["id"].as_u64() else {
            return;
        };
        let mut dialogs = self.dialogs.borrow_mut();
        if let Some(index) = dialogs.iter().position(|(number, ..)| *number == id) {
            let (number, view, dialog) = dialogs.remove(index);
            drop(dialogs);
            if response["stop"] == true {
                self.messages_shown.borrow_mut().entry(view).or_default().1 = true;
            }
            if let PageDialog::Permission(asked, _) = &dialog &&
                let Some(place) = local_place(asked.feature())
            {
                let site = window
                    .webview_by_id(view)
                    .and_then(|view| view.url())
                    .map(|url| url.origin().ascii_serialization())
                    .unwrap_or_default();
                self.local_answers
                    .borrow_mut()
                    .entry(view)
                    .or_default()
                    .push((
                        site,
                        asked.origin().to_owned(),
                        place,
                        response["accept"] == true,
                    ));
                if response["always"] == true && !window.is_privacy() && asked.origin() != "null" {
                    let mut data = state.browser_data.borrow_mut();
                    data.local_access
                        .push(json!({"origin":asked.origin(), "place":place}));
                    data.save(false);
                }
            }
            // A choice in the page's own menu can open a tab, as a press on the page can.
            if matches!(dialog, PageDialog::ContextMenu(..)) &&
                response["accept"] == true &&
                view != self.view.id()
            {
                self.note_press(view);
                self.press_opens_behind.set(true);
            }
            if matches!(dialog, PageDialog::Silent) {
                if response["accept"] == true {
                    self.silences.borrow_mut().remove(&view);
                    if let Some(view) = window.webview_by_id(view) {
                        self.stop(&view);
                        view.stop_page();
                    }
                } else if let Some(silence) = self.silences.borrow_mut().get_mut(&view) {
                    // The user waits, so the next question comes later than the first one.
                    silence.told = false;
                    silence.since = std::time::Instant::now() + SILENT_AFTER;
                    self.look_at_silences_in(SILENT_AFTER * 2);
                }
            }
            if matches!(dialog, PageDialog::Resend(_)) &&
                response["accept"] == true &&
                let Some(view) = window.webview_by_id(view)
            {
                self.note_reload(&view);
                self.expect_answer(&view, None);
            }
            if let PageDialog::App(url, _) = &dialog &&
                response["accept"] == true
            {
                self.open_outside(url.as_str().as_ref(), no_app(url));
            }
            if let Some(dialog) = dialog.respond(response) {
                self.dialogs
                    .borrow_mut()
                    .insert(index, (number, view, dialog));
            }
        }
    }

    pub(crate) fn tick(&self, window: &Rc<ServoShellWindow>, state: &Rc<RunningAppState>) {
        for request in self.messages.requests.take() {
            self.handle_request(window, state, request);
        }
        self.watch_silences(window);
        for refusal in std::mem::take(&mut *self.refused.lock().unwrap()) {
            self.open_panel(&refusal);
        }
        // The inline script can announce readiness before the constellation activates its
        // pipeline. Wait until the WebView has finished loading before evaluating a reply.
        if !self.ready.get() || self.view.load_status() != LoadStatus::Complete {
            return;
        }
        self.update_zooms(window, state);
        let active = window.active_webview().map(|view| view.id());
        let openers = state.browser_data.borrow().openers.clone();
        let beside = state.browser_data.borrow().beside.clone();
        let opening = state.browser_data.borrow().opening.clone();
        for (id, url) in &opening {
            let blank = window.webview_by_id(*id).is_some_and(|view| {
                view.load_status() != LoadStatus::Complete &&
                    view.url().is_none_or(|url| url.as_str() == "about:blank")
            });
            if blank && web_url(url.as_str()).is_some() && !self.stopped.borrow().contains_key(id) {
                self.navigations
                    .borrow_mut()
                    .entry(*id)
                    .or_insert_with(|| Navigation {
                        started: std::time::Instant::now(),
                        from: None,
                        asked: Some(url.clone()),
                        by_page: false,
                        step: None,
                        link: None,
                        unfinished: false,
                    });
            }
        }
        self.tab_history
            .replace(state.browser_data.borrow().tab_history.clone());
        let late = std::mem::take(&mut *self.late_steps.borrow_mut());
        for (id, back) in late {
            let Some(view) = window.webview_by_id(id) else {
                continue;
            };
            if view.url().is_some() && self.can_step(&view, back) {
                self.step(&view, back);
            } else if self.stopped.borrow().contains_key(&id) {
                self.late_steps.borrow_mut().insert(id, back);
            }
        }
        self.navigations.borrow_mut().retain(|id, navigation| {
            window.webview_by_id(*id).is_some() && navigation.started.elapsed() < NAVIGATION_LIMIT
        });
        self.steps
            .borrow_mut()
            .retain(|id, steps| !steps.is_empty() && window.webview_by_id(*id).is_some());
        self.local_answers.borrow_mut().retain(|id, answers| {
            let site = window
                .webview_by_id(*id)
                .and_then(|view| view.url())
                .map(|url| url.origin().ascii_serialization());
            answers.retain(|(of, ..)| Some(of) == site.as_ref());
            !answers.is_empty()
        });
        // Dropping a dialog whose tab closed gives the page its default answer. A popup closes
        // when its tab stops being the active one.
        let mut pages = self.dialog_pages.borrow_mut();
        self.dialogs.borrow_mut().retain(|(number, id, dialog)| {
            if *id == self.view.id() {
                return dialog.is_popup();
            }
            let Some(view) = window.webview_by_id(*id) else {
                return false;
            };
            // A dialog does not outlive its page, or it would speak for the next one.
            let page = view.url().map(|url| match dialog {
                PageDialog::Permission(..) => url.origin().ascii_serialization(),
                _ => url[..url::Position::AfterPath].to_owned(),
            });
            *pages.entry(*number).or_insert_with(|| page.clone()) == page &&
                (!dialog.is_popup() || Some(*id) == active)
        });
        pages.retain(|number, _| self.dialogs.borrow().iter().any(|(id, ..)| id == number));
        drop(pages);
        let open = mem::take(&mut *self.dialogs.borrow_mut());
        let open: Vec<_> = open
            .into_iter()
            .filter_map(|(number, view, dialog)| Some((number, view, dialog.poll()?)))
            .collect();
        self.dialogs.borrow_mut().splice(0..0, open);
        let theme = (
            state.browser_data.borrow().settings["theme"].clone(),
            system_theme(window),
        );
        if *self.ground_theme.borrow() != theme {
            self.ground.set(first_ground(state, window));
            self.ground_theme.replace(theme);
        }
        let dialogs = self.dialogs.borrow();
        let tabs: Vec<_> = window
            .webviews()
            .into_iter()
            .map(|(id, view)| {
                let host = view
                    .url()
                    .and_then(|url| Some(format!("{}:{:?}", url.host_str()?, url.port())));
                let mut icons = self.icons.borrow_mut();
                let mut asleep = self.asleep.borrow_mut();
                let saved = self.tab_history.borrow().get(&id).cloned().flatten();
                let waits = view.load_status() != LoadStatus::Complete && view.url().is_none() ||
                    self.stopped.borrow().contains_key(&id);
                let kept_title = if window.is_privacy() {
                    None
                } else if let Some(saved) = saved.filter(|_| view.is_dormant() || waits) {
                    let title = asleep.entry(id).or_insert_with(|| {
                        let data = state.browser_data.borrow();
                        let url = saved.url.as_str();
                        icons.insert(id, (host.clone(), data.history.icon(url)));
                        saved
                            .title
                            .clone()
                            .or_else(|| data.history.title(url))
                            .filter(|title| !title.is_empty())
                    });
                    title.clone()
                } else if view.load_status() == LoadStatus::Started {
                    asleep.get(&id).cloned().flatten()
                } else {
                    asleep.remove(&id);
                    None
                };
                drop(asleep);
                let icon = icons.entry(id).or_insert_with(|| {
                    let picture = view.favicon().and_then(|icon| icon_data_url(&icon));
                    if let Some(picture) = &picture &&
                        !window.is_privacy() &&
                        let Some(url) = view.url()
                    {
                        state.browser_data.borrow_mut().history.keep_icon(
                            url.as_str(),
                            picture,
                            now_millis(),
                        );
                    }
                    (host.clone(), picture)
                });
                // The engine keeps the last site's icon after a move to a site without one.
                if icon.0 != host {
                    *icon = (host, None);
                }
                let icon = icon.1.clone();
                drop(icons);
                let dialog =
                    dialogs
                        .iter()
                        .filter(|(_, view, _)| *view == id)
                        // A permission request can wait for long, and must not hide what comes after it.
                        .min_by_key(|(_, _, dialog)| matches!(dialog, PageDialog::Permission(..)))
                        .map(|(number, _, dialog)| {
                            let mut description = dialog.describe(false);
                            description["id"] = json!(number);
                            // A privacy window keeps nothing, and a page without an origin has no name.
                            description["always"] = json!(
                                !window.is_privacy() &&
                                    description["target"].is_string() &&
                                    description["origin"] != "null"
                            );
                            description["again"] = json!(
                                matches!(dialog, PageDialog::Simple(_)) &&
                                    self.messages_shown.borrow().get(&id).is_some_and(|shown| shown.0 > 1)
                            );
                            description
                        });
                let emptied = self.emptied.borrow().contains(&id);
                let stopped = self.stopped_tab(id);
                let back_to = self.returns_to(&view);
                json!({
                    "dialog": dialog,
                    "id": id.to_string(),
                    "active": Some(id) == active,
                    // A new tab is one from the start, not only once the engine has loaded it.
                    "url": back_to.as_ref().map(|url| shown_address(url).to_owned()).or_else(|| opening.get(&id).filter(|url| {
                        url.scheme() == "servo" &&
                            view.load_status() != LoadStatus::Complete &&
                            view.url().is_none_or(|url| url.as_str() == "about:blank")
                    }).cloned().or_else(|| stopped.as_ref().map(|tab| tab.url.clone())).or_else(|| view.url())
                        .filter(|url| !(emptied && url.as_str() == "about:blank"))
                        .map(|url| shown_address(&url).to_owned())
                        .or_else(|| emptied.then(|| "servo:newtab".to_owned()))),
                    "title": short_title(&view).or(kept_title),
                    "asleep": view.is_dormant() || stopped.is_some(),
                    "unsent": self.unsent.borrow().get(&id).filter(|_| stopped.is_none()).map(shown_address),
                    "waiting": self.is_waiting(id),
                    "pending": self.navigations.borrow().get(&id)
                        .filter(|navigation| !navigation.by_page)
                        .and_then(|navigation| navigation.asked.as_ref())
                        .or_else(|| opening.get(&id).filter(|url| {
                            url.scheme() != "servo" &&
                                !emptied &&
                                stopped.is_none() &&
                                view.load_status() != LoadStatus::Complete &&
                                view.url().is_none_or(|url| url.as_str() == "about:blank")
                        }))
                        .map(shown_address),
                    // Where a new tab that a page opened is going, which names the tab until it is there.
                    "bound": self.navigations.borrow().get(&id)
                        .filter(|navigation| navigation.by_page)
                        .and_then(|navigation| navigation.link.as_ref())
                        .map(shown_address),
                    "loading": self.navigations.borrow().contains_key(&id) ||
                        (!self.left_unfinished.borrow().contains(&id) &&
                            matches!(view.load_status(), LoadStatus::Started | LoadStatus::HeadParsed)),
                    "failed": back_to.is_none() && view.load_status() == LoadStatus::Complete &&
                        view.url().is_some_and(|url| self.failed.borrow().get(&id).is_some_and(|failed| failed.contains(&url))),
                    "checked": !self.unchecked.borrow().contains(&id),
                    "zoom": (view.page_zoom() * 100.0).round(),
                    "loads": self.loads.borrow().get(&id).copied().unwrap_or_default(),
                    "back": self.can_step(&view, true),
                    "forward": self.can_step(&view, false) && !self.file_is_next(id),
                    "opener": openers.get(&id).map(|opener| opener.to_string()),
                    "beside": beside.get(&id).map(|front| front.to_string()),
                    "was": self.reopened.borrow().get(&id),
                    "group": self.regrouped.borrow().get(&id),
                    "icon": icon,
                })
            })
            .collect();
        let field_menu = dialogs
            .iter()
            .rev()
            .find(|(number, view, _)| *view == self.view.id() && *number > self.field_menu.get())
            .map(|(number, _, dialog)| {
                self.field_menu.set(*number);
                let mut event = dialog.describe(true);
                event["id"] = json!(number);
                event
            });
        drop(dialogs);
        if let Some(event) = field_menu {
            self.deliver("chromeEvent", &event);
        }
        for (index, patch) in self.transfers.events.try_iter() {
            if let (Some(transfer), Some(patch)) = (
                self.transfers.list.borrow_mut().get_mut(index),
                patch.as_object(),
            ) {
                // A cancelled transfer can still say how far it came.
                if transfer["active"] != true && patch["active"] != false {
                    continue;
                }
                for (key, value) in patch {
                    transfer[key] = value.clone();
                }
                if !window.is_privacy() {
                    let mut data = state.browser_data.borrow_mut();
                    if transfer["active"] == false {
                        data.keep_download(transfer);
                    } else {
                        data.note_unfinished(transfer);
                    }
                }
            }
        }
        let current = json!(tabs);
        self.icons
            .borrow_mut()
            .retain(|id, _| window.webview_by_id(*id).is_some());
        self.asleep
            .borrow_mut()
            .retain(|id, _| window.webview_by_id(*id).is_some());
        self.stopped
            .borrow_mut()
            .retain(|id, _| window.webview_by_id(*id).is_some());
        self.unsent
            .borrow_mut()
            .retain(|id, _| window.webview_by_id(*id).is_some());
        self.loads
            .borrow_mut()
            .retain(|id, _| window.webview_by_id(*id).is_some());
        for counts in [&self.page_tabs, &self.page_files] {
            counts
                .borrow_mut()
                .retain(|id, _| window.webview_by_id(*id).is_some());
        }
        let free = self.unanswered.get() == 0;
        if free && *self.last_state.borrow() != current {
            self.deliver_state("updateChrome", &current);
            self.last_state.replace(current.clone());
        }
        if free && let Some(since) = self.address_focus_pending.take() {
            self.focus_address(since);
        }
        self.update_browser(window, state, &current, free);
        for reply in self.messages.replies.take() {
            self.deliver("finishChromeRequest", &reply);
        }
        for reply in self.profile_replies.try_iter() {
            self.deliver("finishChromeRequest", &reply);
        }
    }

    fn deliver_state(&self, receiver: &'static str, state: &Value) {
        let encoded = json!(state.to_string());
        let unanswered = self.unanswered.clone();
        unanswered.set(unanswered.get() + 1);
        self.view.evaluate_javascript(
            format!("window.{receiver}(JSON.parse({encoded}))"),
            move |result| {
                unanswered.set(unanswered.get().saturating_sub(1));
                if let Err(error) = result {
                    log::warn!("Could not deliver {receiver} to web chrome: {error:?}");
                }
            },
        );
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

    fn update_browser(
        &self,
        window: &ServoShellWindow,
        state: &RunningAppState,
        tabs: &Value,
        free: bool,
    ) {
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        let profile_data = super::profile::available();
        #[cfg(not(all(target_os = "linux", not(target_env = "ohos"))))]
        let profile_data = false;

        let mut data = state.browser_data.borrow_mut();
        let mut visits = self.visits.borrow_mut();
        let privacy = window.is_privacy();
        let tabs = tabs.as_array().map(Vec::as_slice).unwrap_or_default();
        visits.retain(|id, _| tabs.iter().any(|tab| tab["id"].as_str() == Some(id)));
        // A tab that came back but was not shown yet is no visit.
        for tab in tabs.iter().filter(|tab| tab["asleep"] != true) {
            let (Some(id), Some(url)) = (tab["id"].as_str(), tab["url"].as_str().and_then(web_url))
            else {
                continue;
            };
            if privacy ||
                tab["url"]
                    .as_str()
                    .is_some_and(|url| url.len() >= ADDRESS_LIMIT)
            {
                continue;
            }
            // An error page is complete at once, so a page that still loads after a second is real.
            let read = self.readable_since.borrow().iter().any(|(view, since)| {
                view.to_string() == id && since.elapsed() > std::time::Duration::from_secs(1)
            });
            let complete = tab["loading"] != true && tab["checked"] == true;
            if tab["failed"] == true || !(complete || read) {
                continue;
            }
            // The page for a file is here only until the step back.
            if self.skipped_addresses.borrow().contains(&url) {
                continue;
            }
            let url = url.to_string();
            let title = tab["title"].as_str().unwrap_or_default();
            let now = now_millis();
            if visits.get(id).is_none_or(|last| last.url != url) {
                let press = self.last_press.get().filter(|press| {
                    press.elapsed() < PRESS_EXPLAINS_A_MOVE &&
                        Some(*press) != self.press_used.get() &&
                        self.pressed_page
                            .get()
                            .is_some_and(|page| page.to_string() == *id)
                });
                let asked = self.asked_pages.borrow_mut().remove(id);
                if !asked && press.is_some() {
                    self.press_used.set(press);
                }
                let by_page = !asked && press.is_none() && visits.contains_key(id);
                let visit = Visit {
                    url: url.clone(),
                    title: title.to_owned(),
                    time: now,
                    by_page,
                };
                let before = visits.insert(id.to_owned(), visit);
                // An address that a page moved to by itself takes the place of the last such one,
                // or the page could push everything else out of the history.
                let instead = before
                    .filter(|last| by_page && last.by_page)
                    .map(|last| last.url);
                data.history.visit(&url, title, now, instead.as_deref());
            } else if !title.is_empty() &&
                let Some(visit) = visits.get_mut(id) &&
                visit.title != title &&
                visit.time + TITLE_SETTLES > now
            {
                // The title often arrives after the page. A later change is saved with the next visit.
                visit.title = title.to_owned();
                data.history.rename(&url, title);
            }
        }
        let range = super::history::range(data.settings["historyRange"].as_str());
        data.history.expire(range, now_millis());
        let unsaved = data.history.unsaved;
        let history = data.history.shown().clone();
        let own = json!(self.view.id().to_string());
        let mut downloads = self.transfers.list.borrow().clone();
        downloads.retain(|transfer| transfer["removed"] != true);
        for transfer in &mut downloads {
            transfer["here"] = json!(transfer["window"] == own);
        }
        let page = window.active_webview().and_then(|view| view.url());
        let url = page.as_ref().and_then(|url| web_url(url.as_str()));
        let bookmark = page.as_ref().and_then(|url| bookmark_url(url.as_str()));
        let current = json!({
            "version":env!("CARGO_PKG_VERSION"),
            "privacy":privacy, "history":history, "bookmarks":data.bookmarks,
            "origin":url.as_ref().map(|url|url.origin().ascii_serialization()),
            "scheme":url.as_ref().map(Url::scheme),
            "distrusted":url.as_ref().is_some_and(|url| {
                url.scheme() == "https" && url.host_str().is_some_and(|host| self.distrusted.borrow().contains(host))
            }),
            "canBookmark":bookmark.is_some() && !privacy,
            "bookmarked":bookmark.is_some_and(|url| data.bookmarks.iter().any(|item|item["url"]==url.as_str())),
            "downloads":downloads,
            "localAccess":if privacy { json!([]) } else { json!(data.local_access) },
            "profileData":profile_data,
            "profileProblem":match *data.problem.lock().unwrap() {
                _ if privacy => "",
                "" if unsaved => "unsaved",
                problem => problem,
            },
            // What closed in this run has its own command.
            "canRestore":data.previous.len() > data.closed_now,
            "unclean":data.unclean && !data.previous.is_empty(), "canReopen":!self.recently_closed.borrow().is_empty() ||
                !privacy && !data.closed_before.is_empty(),
            "reopensWindow":!window.is_privacy() && data.closed_now > 0 &&
                self.recently_closed.borrow().is_empty(),
            "canReopenWindow":!window.is_privacy() && data.closed_now > 0,
            "window":[self.window_size.get().0.round(), self.window_size.get().1.round()],
            "drawer":{"width":data.drawer_width, "pinned":data.drawer_pinned},
            "lines":*self.lines.borrow(),
            "board":data.board,
            "settings":data.settings,
            "pageProcesses":cfg!(windows).then(|| servo::opts::get().multiprocess),
            "systemTheme":system_theme(window),
            "ownTitle":window.platform_window().as_headed_window().is_some_and(|headed| headed.has_own_title_bar()),
            "closed":self.recently_closed.borrow().iter().rev().map(|closed| &closed.tab)
                .chain(data.closed_before.iter().rev().filter(|_| !privacy))
                .map(|tab| json!({"url":tab.url, "title":data.history.title(tab.url.as_str()).or_else(|| tab.title.clone())}))
                .collect::<Vec<_>>(),
            "previous":{"windows":data.previous.len(),
                "tabs":data.previous.iter().map(|window| window.tabs.len()).sum::<usize>()},
        });
        if free && *self.last_browser.borrow() != current {
            self.deliver_state("updateBrowser", &current);
            self.last_browser.replace(current);
        }
    }

    pub(crate) fn record_closed(&self, view: &WebView, at: usize, front: bool, privacy: bool) {
        if privacy {
            return;
        }
        let asked = || {
            let navigations = self.navigations.borrow();
            super::session::reopenable_url(navigations.get(&view.id())?.asked.as_ref()?.as_str())
        };
        let stopped = self.stopped_tab(view.id());
        let shown = stopped
            .as_ref()
            .map(|tab| tab.url.clone())
            .or_else(|| view.url())
            .and_then(|url| super::session::reopenable_url(url.as_str()));
        // A tab that was on its way comes back at the address that was asked for.
        if let Some(url) = asked().or_else(|| shown.clone()) {
            let mut closed = self.recently_closed.borrow_mut();
            // Tabs that close together come back together, however many they are.
            let batch = self.closing_batch.get();
            let oldest = |closed: &[ClosedTab]| closed[0].tab.closed.as_ref().map(|how| how.batch);
            if closed.len() >= MAX_CLOSED_TABS && (batch == 0 || oldest(&closed) != Some(batch)) {
                closed.remove(0);
            }
            let saved =
                stopped.or_else(|| self.tab_history.borrow().get(&view.id()).cloned().flatten());
            let past = saved.as_ref().map(|tab| tab.past.clone());
            let step = self.awaits(view.id()).is_some_and(|(_, step)| step);
            let future = saved
                .as_ref()
                .filter(|_| step)
                .map(|tab| tab.future.clone());
            let tab = saved.filter(|tab| tab.url == url).unwrap_or_else(|| {
                let mut past = past.unwrap_or_default();
                past.extend(shown.filter(|shown| !step && *shown != url));
                Rc::new(SavedTab {
                    url,
                    past,
                    future: future.unwrap_or_default(),
                    title: None,
                    closed: None,
                })
            });
            let id = view.id().to_string();
            let how = super::session::ClosedAs {
                at,
                batch,
                front,
                group: super::session::group_of(&self.lines.borrow(), &id),
            };
            closed.push(ClosedTab {
                tab: Rc::new(SavedTab {
                    closed: Some(how),
                    ..(*tab).clone()
                }),
                id,
            });
        }
    }

    pub(crate) fn reopen_tab(&self, window: &Rc<ServoShellWindow>, state: &Rc<RunningAppState>) {
        if window.is_privacy() {
            self.open_panel("privacyReopen");
            return;
        }
        let mut data = state.browser_data.borrow_mut();
        let mut recent = self.recently_closed.borrow_mut();
        let mut again: Vec<(Rc<SavedTab>, Option<String>)> = Vec::new();
        let here = !recent.is_empty();
        // A window that closed in this run is newer than the tabs of an earlier run.
        while here || data.closed_now == 0 {
            let batch = again
                .first()
                .map(|(tab, _)| tab.closed.as_ref().map_or(0, |how| how.batch));
            let belongs = |tab: &SavedTab| {
                batch.is_none_or(|batch| {
                    batch != 0 && tab.closed.as_ref().is_some_and(|how| how.batch == batch)
                })
            };
            let next = if here {
                recent
                    .pop_if(|closed| belongs(&closed.tab))
                    .map(|closed| (closed.tab, Some(closed.id)))
            } else {
                data.closed_before
                    .pop_if(|tab| belongs(tab))
                    .map(|tab| (tab, None))
            };
            let Some(next) = next else {
                break;
            };
            again.push(next);
        }
        drop(recent);
        drop(data);
        if again.is_empty() {
            window.queue_user_interface_command(UserInterfaceCommand::RestoreClosedWindow);
            return;
        }
        let many = again.len() > 1;
        let mut front = None;
        for (tab, was) in again {
            let how = tab.closed.clone();
            // Only the tab that comes to the front loads its page.
            let view = window.create_toplevel_webview(
                state.clone(),
                crate::window::TopLevelWebViewCreationRequest::Restored(Rc::new(SavedTab {
                    closed: None,
                    ..(*tab).clone()
                })),
            );
            if !many || how.as_ref().is_some_and(|how| how.front) {
                front.get_or_insert(view.id());
            }
            if let Some(was) = was {
                self.reopened.borrow_mut().insert(view.id(), was);
            }
            let Some(how) = how else {
                continue;
            };
            if let Some(group) = how.group {
                self.regrouped.borrow_mut().insert(view.id(), group);
            }
            let before = window.webview_ids().get(how.at).copied();
            window
                .webview_collection
                .borrow_mut()
                .move_before(view.id(), before);
        }
        // Tabs that closed behind another tab come back behind it.
        if let Some(front) = front {
            window.activate_webview(front);
        }
        window.set_needs_update();
    }

    /// The page stays until the user has answered.
    pub(crate) fn offer_form_resend(&self, view: &WebView, request: FormResendRequest) {
        self.navigations.borrow_mut().remove(&view.id());
        self.silences.borrow_mut().remove(&view.id());
        self.arrive(view.id());
        self.show_dialog(view.id(), PageDialog::Resend(request));
    }

    pub(crate) fn reload(&self, view: &WebView) {
        if self
            .dialogs
            .borrow()
            .iter()
            .any(|(_, id, dialog)| *id == view.id() && matches!(dialog, PageDialog::Resend(_)))
        {
            return;
        }
        if let Some(tab) = self.stopped_tab(view.id()) {
            self.navigate(view, tab.url.clone());
            return;
        }
        // A new tab whose first load was stopped still shows that address.
        let unsent = self.unsent.borrow().get(&view.id()).cloned();
        if let Some(url) = unsent {
            self.navigate(view, url);
            return;
        }
        let on_its_way = self.navigations.borrow().get(&view.id()).map(|navigation| {
            let target = navigation.asked.clone().or_else(|| navigation.link.clone());
            (navigation.by_page || navigation.step.is_some(), target)
        });
        if let Some((by_page, Some(target))) = on_its_way &&
            let Some(shown) = view.url() &&
            shown != target
        {
            // The address that the user typed is asked for again. Another page gives way to the one that is here.
            if !by_page || matches!(shown.scheme(), "about" | "servo") {
                self.navigate(view, target);
                return;
            }
            self.stop(view);
        }
        self.note_reload(view);
        view.reload();
        self.expect_answer(view, None);
    }

    fn note_reload(&self, view: &WebView) {
        self.leave_page(view.id());
        self.messages_shown.borrow_mut().remove(&view.id());
        self.navigations
            .borrow_mut()
            .entry(view.id())
            .or_insert(Navigation {
                started: std::time::Instant::now(),
                from: view.url(),
                asked: view.url(),
                by_page: false,
                step: None,
                link: None,
                unfinished: view.load_status() != LoadStatus::Complete,
            });
    }

    /// Load an address in a tab, in place of one that is still on its way.
    pub(crate) fn navigate(&self, view: &WebView, url: Url) {
        self.page_files.borrow_mut().remove(&view.id());
        self.returns.borrow_mut().remove(&view.id());
        self.unsent.borrow_mut().remove(&view.id());
        self.late_steps.borrow_mut().remove(&view.id());
        self.steps.borrow_mut().remove(&view.id());
        self.emptied.borrow_mut().remove(&view.id());
        self.messages_shown.borrow_mut().remove(&view.id());
        self.leave_page(view.id());
        self.skipped_addresses.borrow_mut().remove(&url);
        self.navigations.borrow_mut().insert(
            view.id(),
            Navigation {
                started: std::time::Instant::now(),
                from: view.url(),
                asked: Some(url.clone()),
                by_page: false,
                step: None,
                link: None,
                unfinished: view.load_status() != LoadStatus::Complete,
            },
        );
        view.load(url);
    }

    /// Messages that were stopped on one site are not stopped on the next one.
    fn messages_from(&self, view: &WebView, url: Option<&Url>) {
        let site = url.and_then(Url::host_str).map(str::to_owned);
        let mut shown = self.messages_shown.borrow_mut();
        let entry = shown.entry(view.id()).or_default();
        if entry.2.is_some() && entry.2 != site {
            *entry = Default::default();
        }
        entry.2 = site;
    }

    /// Ask whether a link the person pressed may open in another app, or say that it stays closed.
    pub(crate) fn offer_link(&self, view: &WebView, url: &Url) {
        if !self.page_was_used(view.id()) {
            return;
        }
        let asked = |(_, id, dialog): &(u64, _, _)| {
            *id == view.id() && matches!(dialog, PageDialog::App(..))
        };
        if self.dialogs.borrow().iter().any(asked) {
            return;
        }
        match crate::parser::app_for_scheme(url.scheme()) {
            Some(app) => self.show_dialog(view.id(), PageDialog::App(url.clone(), app)),
            None => self.say_no_app(url),
        }
    }

    /// Hand a file, a folder or a link to the app that the system has for it. When there is none, the
    /// interface shows `refusal`.
    fn open_outside(&self, target: &std::ffi::OsStr, refusal: String) {
        #[cfg(target_os = "windows")]
        {
            let (refused, proxy) = (self.refused.clone(), self.proxy.clone());
            shell_open(target, move |opened| {
                if !opened {
                    refused.lock().unwrap().push(refusal);
                    let _ = proxy.send_event(AppEvent::Waker(None));
                }
            });
        }
        #[cfg(not(target_os = "windows"))]
        if !open_with_desktop(std::path::Path::new(target)) {
            self.open_panel(&refusal);
        }
    }

    fn open_file(&self, path: &std::path::Path) {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let name: String = name.to_string_lossy().chars().take(LABEL_LIMIT).collect();
        self.open_outside(path.as_os_str(), format!("fileRefused:{name}"));
    }

    fn say_no_app(&self, url: &Url) {
        self.open_panel(&no_app(url));
    }

    /// A page starts a navigation of its tab. Returns whether it may go on.
    pub(crate) fn page_navigates(
        &self,
        view: &WebView,
        opener: Option<WebViewId>,
        url: &Url,
    ) -> bool {
        // The press that opened a new tab was made in the page that opened it.
        let blank = view.url().is_none_or(|url| url.as_str() == "about:blank");
        let of = self.pressed_page.get();
        let pressed = (of == Some(view.id()) || blank && of.is_some() && of == opener) &&
            self.last_press
                .get()
                .is_some_and(|press| press.elapsed() < PRESS_EXPLAINS);
        let mut navigations = self.navigations.borrow_mut();
        if !pressed {
            // A page that moves by itself must not get in the way of the address that was asked for.
            return !navigations.get(&view.id()).is_some_and(|navigation| {
                navigation.from.is_some() &&
                    navigation.asked != view.url() &&
                    navigation.asked.as_ref().is_some_and(|asked| asked != url)
            });
        }
        // The page starts the reload that the user asked for.
        if navigations
            .get(&view.id())
            .is_some_and(|navigation| navigation.asked.as_ref() == Some(url))
        {
            return true;
        }
        navigations.insert(
            view.id(),
            Navigation {
                started: std::time::Instant::now(),
                from: view.url(),
                asked: None,
                by_page: true,
                step: None,
                link: Some(url.clone()),
                unfinished: view.load_status() != LoadStatus::Complete,
            },
        );
        drop(navigations);
        self.skipped_addresses.borrow_mut().remove(url);
        self.messages_from(view, Some(url));
        true
    }

    fn file_is_next(&self, id: WebViewId) -> bool {
        let history = self.tab_history.borrow();
        let next = history.get(&id).and_then(Option::as_ref);
        next.and_then(|tab| tab.future.first())
            .is_some_and(|url| self.skipped_addresses.borrow().contains(url))
    }

    pub(crate) fn is_waiting(&self, id: WebViewId) -> bool {
        self.navigations.borrow().contains_key(&id)
    }

    /// The address the tab goes to next, as far as the user asked for it, and whether it is a step in the history.
    fn awaits(&self, id: WebViewId) -> Option<(Url, bool)> {
        let navigations = self.navigations.borrow();
        let navigation = navigations.get(&id)?;
        let url = web_url(navigation.asked.as_ref()?.as_str())?;
        Some((url, navigation.step.is_some()))
    }

    /// Keep the tab on its page although another one is on its way.
    pub(crate) fn stop(&self, view: &WebView) {
        let navigation = self.navigations.borrow_mut().remove(&view.id());
        self.steps.borrow_mut().remove(&view.id());
        self.speakers.borrow_mut().remove(&view.id());
        // What the page that opened the tab wrote there must not stand under the stopped address.
        let blank = view.url().is_some_and(|url| url.as_str() == "about:blank");
        let first = navigation.as_ref().is_some_and(|navigation| {
            navigation.from.is_none() || blank && navigation.link.is_some()
        });
        let empty = view
            .url()
            .is_none_or(|url| matches!(url.scheme(), "about" | "servo"));
        let came_back = view.url().is_none() && !view.is_dormant();
        let stopped_before = self.stopped.borrow().contains_key(&view.id());
        let saved = self.tab_history.borrow().get(&view.id()).cloned().flatten();
        // A restored tab keeps its address by itself.
        if empty &&
            !stopped_before &&
            !(came_back && saved.is_some()) &&
            let Some(url) = navigation.and_then(|tab| tab.asked.or(tab.link))
        {
            self.unsent.borrow_mut().insert(view.id(), url);
        }
        view.stop_loading();
        if stopped_before {
            self.left_unfinished.borrow_mut().insert(view.id());
        } else if came_back && let Some(tab) = saved {
            self.stopped.borrow_mut().insert(view.id(), tab);
            self.left_unfinished.borrow_mut().insert(view.id());
        } else if first {
            self.emptied.borrow_mut().insert(view.id());
            view.load(Url::parse("servo:newtab").expect("valid new tab URL"));
        } else {
            self.left_unfinished.borrow_mut().insert(view.id());
        }
    }

    /// The engine knows the history of a restored tab only after its first page answered.
    pub(crate) fn can_step(&self, view: &WebView, back: bool) -> bool {
        if view.url().is_none() &&
            let Some(Some(saved)) = self.tab_history.borrow().get(&view.id())
        {
            return !(if back { &saved.past } else { &saved.future }).is_empty();
        }
        if back {
            view.can_go_back()
        } else {
            view.can_go_forward()
        }
    }

    fn count_load(&self, id: WebViewId) {
        let mut loads = self.loads.borrow_mut();
        let count = loads.entry(id).or_default();
        *count = count.wrapping_add(1);
    }

    /// Go one step back or forward in a tab's history, which also stops a page on its way.
    pub(crate) fn step(&self, view: &WebView, back: bool) {
        if back && self.returns_to(view).is_some() {
            return;
        }
        // A key does no more than its button, which is off when there is nowhere to go.
        if !self.can_step(view, back) {
            return;
        }
        if view.url().is_none() && !view.is_dormant() {
            self.stop(view);
            self.late_steps.borrow_mut().insert(view.id(), back);
            return;
        }
        if !back && self.file_is_next(view.id()) {
            return;
        }
        let queued = self.steps.borrow().get(&view.id()).cloned();
        let queued = queued.unwrap_or_default();
        let on_its_way = self
            .navigations
            .borrow()
            .get(&view.id())
            .and_then(|n| n.step);
        let step = if back { -1 } else { 1 };
        let steps = step + on_its_way.filter(|_| queued.is_empty()).unwrap_or(0);
        // The way back from a page that has not come yet is to stay.
        if steps == 0 {
            self.stop(view);
            return;
        }
        self.leave_page(view.id());
        let saved = self.tab_history.borrow().get(&view.id()).cloned();
        // The engine takes one step after the other, so a second press goes two pages back.
        let target = saved.flatten().and_then(|tab| {
            let entry = if queued.iter().any(|(way, ..)| (*way < 0) != back) {
                None
            } else if back {
                tab.past.iter().nth_back(queued.len())
            } else {
                tab.future.get(queued.len())
            };
            entry.cloned()
        });
        // A second press before the page came skips that page.
        if self.is_waiting(view.id()) && queued.is_empty() {
            self.stop(view);
        }
        self.messages_from(view, target.as_ref());
        let from = match queued.back() {
            Some((_, _, to)) => to.clone(),
            None => view.url(),
        };
        self.steps
            .borrow_mut()
            .entry(view.id())
            .or_default()
            .push_back((steps, from, target.clone()));
        self.leave_unfinished(view);
        self.unsent.borrow_mut().remove(&view.id());
        self.count_load(view.id());
        if steps < 0 {
            view.go_back(steps.unsigned_abs());
        } else {
            view.go_forward(steps.unsigned_abs());
        }
    }

    /// A page from the history can come back without a word from the engine, which then still
    /// reports the state of the page that was left.
    fn leave_unfinished(&self, view: &WebView) {
        self.left_unfinished.borrow_mut().insert(view.id());
        self.unchecked.borrow_mut().remove(&view.id());
    }

    pub(crate) fn load_status_changed(&self, view: &WebView, status: LoadStatus) {
        let blank = view.url().is_none_or(|url| url.as_str() == "about:blank");
        let navigation = self.navigations.borrow();
        let first = navigation.get(&view.id()).is_some_and(|n| n.from.is_none());
        drop(navigation);
        // Every new tab starts with an empty page, which is not the one it waits for.
        if blank && (first || self.stopped.borrow().contains_key(&view.id())) {
            return;
        }
        self.messages_from(view, view.url().as_ref());
        if status == LoadStatus::Started {
            self.count_load(view.id());
        }
        if !blank {
            self.stopped.borrow_mut().remove(&view.id());
        }
        self.left_unfinished.borrow_mut().remove(&view.id());
        self.emptied.borrow_mut().remove(&view.id());
        // The page for a file that cannot be shown never reports that it started.
        let moved = self
            .navigations
            .borrow()
            .get(&view.id())
            .is_some_and(|navigation| {
                navigation.from != view.url() &&
                    (navigation.step.is_some() ||
                        !navigation.unfinished ||
                        navigation.asked == view.url())
            });
        // The page between two quick steps still reports its start when the second one is on its way.
        let between = !moved &&
            self.navigations
                .borrow()
                .get(&view.id())
                .is_some_and(|navigation| navigation.step.is_some());
        // The engine does not report that a reload started, so its next report ends the wait.
        let reloaded = status != LoadStatus::Started &&
            self.navigations
                .borrow()
                .get(&view.id())
                .is_some_and(|n| n.from.is_some() && n.from == n.asked);
        if moved || reloaded || (status == LoadStatus::Started && !between) {
            self.arrive(view.id());
            if self.navigations.borrow_mut().remove(&view.id()).is_some() {
                self.asked_pages.borrow_mut().insert(view.id().to_string());
            }
            self.readable_since.borrow_mut().remove(&view.id());
            if status == LoadStatus::Started {
                self.odd_pages.borrow_mut().remove(&view.id());
            } else {
                self.odd_pages.borrow_mut().insert(view.id());
            }
            self.unchecked.borrow_mut().insert(view.id());
        }
        match status {
            LoadStatus::Started => {},
            LoadStatus::HeadParsed => {
                self.readable_since
                    .borrow_mut()
                    .insert(view.id(), std::time::Instant::now());
            },
            LoadStatus::Complete => {
                self.readable_since.borrow_mut().remove(&view.id());
                let Some(url) = view
                    .url()
                    .filter(|url| matches!(url.scheme(), "http" | "https" | "file"))
                else {
                    self.unchecked.borrow_mut().remove(&view.id());
                    return;
                };
                let id = view.id();
                let failed = self.failed.clone();
                let unchecked = self.unchecked.clone();
                let distrusted = self.distrusted.clone();
                let messages = Rc::downgrade(&self.messages);
                let proxy = self.proxy.clone();
                let tab = view.id().to_string();
                view.evaluate_javascript(PAGE_KIND, move |result| {
                    let answer = match result {
                        Ok(JSValue::String(answer)) => answer,
                        _ => String::new(),
                    };
                    let (kind, address) = answer.split_once(' ').unwrap_or_default();
                    let url = Url::parse(address).unwrap_or(url);
                    if kind == "file" &&
                        let Some(messages) = messages.upgrade()
                    {
                        messages.requests.borrow_mut().push(
                            json!({ "op": "downloadInstead", "tab": tab, "url": url.as_str() }),
                        );
                    }
                    if kind == "certificate" {
                        // The engine accepts a certificate for all ports of a host.
                        distrusted
                            .borrow_mut()
                            .extend(url.host_str().map(str::to_owned));
                    }
                    // The mark is kept for each address, because Back shows a page without a load.
                    if kind.is_empty() {
                        failed
                            .borrow_mut()
                            .get_mut(&id)
                            .map(|failed| failed.remove(&url));
                    } else {
                        failed.borrow_mut().entry(id).or_default().insert(url);
                    }
                    unchecked.borrow_mut().remove(&id);
                    let _ = proxy.send_event(AppEvent::Waker(None));
                });
            },
        }
    }

    /// Download a file the engine could not show, and take the tab back to where the link was.
    fn download_instead(
        &self,
        window: &Rc<ServoShellWindow>,
        state: &Rc<RunningAppState>,
        view: &WebView,
        url: &str,
    ) {
        self.speakers.borrow_mut().remove(&view.id());
        let history = self.tab_history.borrow().get(&view.id()).cloned().flatten();
        let page = history.and_then(|tab| tab.past.last().cloned());
        let saved = self.may_save_file(view.id());
        if saved {
            self.download(window, state, page, url, None);
        }
        if let Ok(url) = Url::parse(url) {
            self.skipped_addresses.borrow_mut().insert(url);
        }
        if view.can_go_back() {
            let history = self.tab_history.borrow().get(&view.id()).cloned().flatten();
            if let (Some(file), Some(back)) =
                (view.url(), history.and_then(|tab| tab.past.last().cloned()))
            {
                self.returns.borrow_mut().insert(view.id(), (file, back));
            }
            view.go_back(1);
        } else if window.webviews().len() > 1 {
            window.close_webview(view.id());
            self.recently_closed.borrow_mut().pop();
        } else {
            view.load(Url::parse("servo:newtab").expect("valid new tab URL"));
        }
        if saved {
            self.open_panel("downloadStarted");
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

    /// Save a file that the user asked for, from the page of a tab if there is one.
    fn download(
        &self,
        window: &ServoShellWindow,
        state: &RunningAppState,
        page: Option<Url>,
        input: &str,
        again: Option<usize>,
    ) {
        if let Some(url) = web_url(input) {
            let again = again.filter(|index| self.forget_transfer(window, state, *index));
            let request = servo::DownloadRequest::new(url, page, window.is_privacy());
            self.start_download(state, request, again);
        }
    }

    /// Take a transfer that has ended off the list. Its place stays, so the others keep theirs.
    fn forget_transfer(
        &self,
        window: &ServoShellWindow,
        state: &RunningAppState,
        index: usize,
    ) -> bool {
        let mut list = self.transfers.list.borrow_mut();
        let Some(transfer) = list
            .get_mut(index)
            .filter(|transfer| transfer["active"] != true)
        else {
            return false;
        };
        *transfer = json!({"index": index, "removed": true});
        if !window.is_privacy() {
            state.browser_data.borrow_mut().forget_download(index);
        }
        window.set_needs_update();
        true
    }

    /// Save the file of a link with a `download` attribute. A page can start one by itself, and
    /// some more after each press.
    pub(crate) fn page_downloads(
        &self,
        state: &RunningAppState,
        page: WebViewId,
        request: servo::DownloadRequest,
    ) {
        if self.may_save_file(page) {
            self.start_download(state, request, None);
            self.open_panel("downloadStarted");
        }
    }

    /// Whether a page can save one more file. A notice says once that the rest were stopped.
    fn may_save_file(&self, page: WebViewId) -> bool {
        self.count_for_page(&self.page_files, page, PAGE_FILES, "filesStopped")
    }

    /// `again` is the place of a transfer that failed, which this one takes.
    fn start_download(
        &self,
        state: &RunningAppState,
        request: servo::DownloadRequest,
        again: Option<usize>,
    ) {
        let url = web_url(request.url().as_str());
        let mut file_name = match request.file_name() {
            Some(name) => crate::parser::safe_file_name(name),
            None => url
                .as_ref()
                .and_then(|url| url.path_segments())
                .and_then(|parts| parts.last())
                .map_or_else(|| "download".to_owned(), crate::parser::download_file_name),
        };
        let index = again.unwrap_or_else(|| self.transfers.add());
        // A file that the page made has no address to get it from again.
        self.transfers.list.borrow_mut()[index] = json!({
            "window": self.view.id().to_string(), "name": file_name, "status":"Starting", "active":true,
            "url": url.as_ref().map(Url::as_str), "index": index,
        });
        let Some(directory) = dirs::download_dir() else {
            let _ = self
                .transfers
                .sender
                .send((index, failed_transfer(NO_FOLDER)));
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let sender = self.transfers.sender.clone();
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
                    // A crash can leave this file behind, so its name says what it is.
                    let mut file = tempfile::Builder::new()
                        .prefix(PART_PREFIX)
                        .suffix(".part")
                        .tempfile_in(&directory)
                        .map_err(|e| e.to_string())?;
                    notify(json!({ "part": file.path() }));
                    let mut last_update = std::time::Instant::now();
                    loop {
                        if stop.load(Ordering::Relaxed) {
                            return Err(String::new());
                        }
                        let event = match rx.recv_timeout(std::time::Duration::from_millis(200)) {
                            Ok(event) => event,
                            Err(mpsc::RecvTimeoutError::Timeout) => continue,
                            Err(mpsc::RecvTimeoutError::Disconnected) => {
                                return Err("Transfer interrupted".into());
                            },
                        };
                        match event {
                            servo::DownloadEvent::Response { file_name: name } => {
                                if let Some(name) = name {
                                    file_name = crate::parser::safe_file_name(&name);
                                    notify(json!({ "name": file_name }));
                                }
                            },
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
                                if stop.load(Ordering::Relaxed) {
                                    return Err(String::new());
                                }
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
                            Ok(_) => {
                                mark_from_web(&path);
                                return Ok(path);
                            },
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
                    Err(error) if error.is_empty() => return,
                    Err(error) => failed_transfer(&format!("Failed: {error}")),
                });
            });
        if let Err(error) = worker {
            let failed = failed_transfer(&format!("Failed: {error}"));
            let _ = self.transfers.sender.send((index, failed));
            return;
        }
        let download = state
            .servo()
            .network_manager()
            .download(request, move |event| {
                let _ = tx.send(event);
            });
        self.transfers
            .stops
            .borrow_mut()
            .insert(index, (stopped, download));
    }

    fn save_page(&self, view: &WebView) {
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
        let index = self.transfers.add();
        let own = self.view.id().to_string();
        self.transfers.list.borrow_mut()[index] = json!({
            "window": own, "name": format!("{name}.html"), "status": "Saving", "active": true, "index": index,
        });
        let Some(directory) = dirs::download_dir() else {
            let _ = self
                .transfers
                .sender
                .send((index, failed_transfer(NO_FOLDER)));
            return;
        };
        let sender = self.transfers.sender.clone();
        let proxy = self.proxy.clone();
        let answered = Arc::new(AtomicBool::new(false));
        // A page that hangs or closes never answers, and its row must not wait for good.
        let (late, late_sender, late_proxy) = (answered.clone(), sender.clone(), proxy.clone());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(20));
            if !late.load(Ordering::Relaxed) {
                let _ =
                    late_sender.send((index, failed_transfer("Failed: the page did not answer")));
                let _ = late_proxy.send_event(AppEvent::Waker(None));
            }
        });
        view.evaluate_javascript(SAVED_PAGE, move |result| {
            answered.store(true, Ordering::Relaxed);
            let finish = move |patch| {
                let _ = sender.send((index, patch));
                let _ = proxy.send_event(AppEvent::Waker(None));
            };
            let Ok(JSValue::String(html)) = result else {
                finish(failed_transfer("Failed: could not read the page"));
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
                                drop(file);
                                mark_from_web(&path);
                                return Ok(path);
                            },
                            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {},
                            Err(error) => return Err(error),
                        }
                    }
                    Err(std::io::Error::other("No unused filename"))
                })();
                finish(match result {
                    Ok(path) => saved_transfer(&path, html.len()),
                    Err(error) => failed_transfer(&format!("Failed: {error}")),
                });
            });
        });
    }

    fn handle_request(
        &self,
        window: &Rc<ServoShellWindow>,
        state: &Rc<RunningAppState>,
        request: Value,
    ) {
        match request["op"].as_str() {
            Some("ready") => {
                self.ready.set(true);
                self.unanswered.set(0);
            },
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
                // The front tab can change while the request is on its way.
                if let Some(view) =
                    target_view(window, &request["tab"]).or_else(|| window.active_webview()) &&
                    let Some(url) = requested_url(&request, state)
                {
                    focus_page(window);
                    let url = url.into_url();
                    // The address of the page that is shown is not a new step in the history.
                    if view.url().as_ref() == Some(&url) {
                        let leaves = self
                            .awaits(view.id())
                            .is_some_and(|(target, _)| target != url);
                        if leaves {
                            self.stop(&view);
                        }
                        self.skipped_addresses.borrow_mut().remove(&url);
                        self.reload(&view);
                    } else {
                        self.navigate(&view, url);
                    }
                    window.set_needs_update();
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
                let mut settings = match &data.settings {
                    Value::Object(settings) => settings.clone(),
                    _ => Default::default(),
                };
                // Another window can have changed the rest a moment ago.
                if let Some(changes) = request["data"].as_object() {
                    settings.extend(changes.clone());
                }
                let settings = Value::Object(settings);
                if data.settings != settings && settings.to_string().len() <= 65536 {
                    data.settings = settings;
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
            #[cfg(target_os = "windows")]
            Some("titleBar") => {
                if let Some(headed) = window.platform_window().as_headed_window() {
                    headed.place_title_bar(&request);
                }
            },
            #[cfg(target_os = "windows")]
            Some("window") => {
                if let Some(headed) = window.platform_window().as_headed_window() {
                    headed.act_on_window(request["action"].as_str().unwrap_or_default());
                }
            },
            Some("capture") => self.capture.set(true),
            Some("release") => self.capture.set(false),
            Some("surface") => {
                let surface = Surface::from_request(&request);
                if !self.placed.get() {
                    self.placed.set(surface.is_empty());
                    window.set_needs_repaint();
                }
                let current = self.surface.get();
                let pending = self.next_surface.take();
                let waits = pending.map(|(surface, _)| surface);
                if surface == current {
                    return;
                }
                // Showing a popup's area before its first frame would flash an empty box. The
                // interface asks again when no frame comes.
                if surface.appears_after(&current) && waits != Some(surface) {
                    // A new place needs the interface at its new size, not only a new frame.
                    let frame = if pending.is_some_and(|(_, frame)| frame == u64::MAX) ||
                        !surface.same_place(&current)
                    {
                        u64::MAX
                    } else {
                        request["frame"].as_u64().unwrap_or_default()
                    };
                    self.next_surface.set(Some((surface, frame)));
                } else {
                    self.surface.set(surface);
                }
                window.set_needs_repaint();
            },
            Some("shows") => {
                let tab = request["tab"].as_str().unwrap_or_default();
                let known = self.shows.get();
                if let Some((id, _)) = window
                    .webviews()
                    .into_iter()
                    .find(|(id, _)| id.to_string() == tab)
                {
                    // The interface says it again when no frame came, because nothing changed in it.
                    let again = known.is_some_and(|(known, _)| known == id);
                    let frame = request["frame"].as_u64().unwrap_or_default();
                    self.shows.set(Some((id, if again { 0 } else { frame })));
                    window.set_needs_repaint();
                }
            },
            Some("surfaceResized") => {
                let size = |side: &str| request[side].as_f64().unwrap_or_default();
                let frame = request["frame"].as_u64().unwrap_or_default();
                self.surface_resized((size("width"), size("height")), frame);
            },
            Some("openTab") => {
                if let Some(url) = requested_url(&request, state) {
                    if request["behind"] == true {
                        let url = url.into_url();
                        let creation = crate::window::TopLevelWebViewCreationRequest::WithUrl(url);
                        let view = window.create_toplevel_webview(state.clone(), creation);
                        view.hide();
                        window.set_needs_update();
                        return;
                    }
                    Self::open_tab(window, state, url.into_url());
                    focus_page(window);
                }
            },
            Some("fullscreen") => {
                if let Some(headed) = window.platform_window().as_headed_window() {
                    headed.toggle_browser_fullscreen();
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
                    let mut data = state.browser_data.borrow_mut();
                    if let Some(index) = data
                        .bookmarks
                        .iter()
                        .position(|item| item["url"] == url.as_str())
                    {
                        data.bookmarks.remove(index);
                    } else {
                        data.bookmarks
                            .insert(0, json!({"url":url.as_str(),"title":short_title(&view)}));
                    }
                    data.save(false);
                }
            },
            Some("restoreBookmark") if !window.is_privacy() => {
                let url = request["url"].as_str().and_then(bookmark_url);
                if let Some(url) = url {
                    let mut data = state.browser_data.borrow_mut();
                    if !data
                        .bookmarks
                        .iter()
                        .any(|item| item["url"] == url.as_str())
                    {
                        let at = request["at"].as_u64().unwrap_or(0) as usize;
                        let at = at.min(data.bookmarks.len());
                        let title = request["title"].as_str();
                        data.bookmarks
                            .insert(at, json!({"url":url.as_str(),"title":title}));
                        data.save(false);
                    }
                }
            },
            Some("removeBookmark" | "renameBookmark") if !window.is_privacy() => {
                let mut data = state.browser_data.borrow_mut();
                let url = &request["url"];
                if request["op"] == "removeBookmark" {
                    data.bookmarks.retain(|item| item["url"] != *url);
                } else if let Some(title) =
                    request["title"].as_str().filter(|text| !text.is_empty()) &&
                    let Some(item) = data.bookmarks.iter_mut().find(|item| item["url"] == *url)
                {
                    item["title"] = json!(title);
                }
                data.save(false);
            },
            Some("removeHistory") if !window.is_privacy() => {
                let mut data = state.browser_data.borrow_mut();
                if let Some(url) = request["url"].as_str() {
                    if request["site"] == true {
                        data.history.remove_site(url);
                    } else {
                        data.history.remove(url);
                    }
                    window.set_needs_update();
                }
            },
            Some("removeLocalAccess") => {
                let mut data = state.browser_data.borrow_mut();
                data.local_access
                    .retain(|site| site["origin"] != request["origin"]);
                data.save(window.is_privacy());
                window.set_needs_update();
            },
            Some("findHistory") => {
                let most = request["most"].as_u64().unwrap_or_default().min(MOST_FOUND) as usize;
                let text = request["text"].as_str().unwrap_or_default();
                let mut found = state.browser_data.borrow().history.find(text, most);
                found["text"] = json!(text);
                found["most"] = json!(most);
                found["place"] = request["place"].clone();
                self.deliver("updateHistory", &found);
            },
            Some("siteIcons") if !window.is_privacy() => {
                let data = state.browser_data.borrow();
                let icons: serde_json::Map<_, _> = request["urls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(MOST_ICONS)
                    .filter_map(|url| url.as_str())
                    .map(|url| (url.to_owned(), json!(data.history.icon(url))))
                    .collect();
                drop(data);
                self.deliver("updateIcons", &Value::Object(icons));
            },
            Some("clearHistory") if !window.is_privacy() => {
                for other in state.windows().iter() {
                    if !other.is_privacy() &&
                        let Some(headed) = other.platform_window().as_headed_window() &&
                        let Some(chrome) = headed.chrome().as_ref()
                    {
                        chrome.recently_closed.borrow_mut().clear();
                        let mut transfers = chrome.transfers.list.borrow_mut();
                        // A download under way is known by its place in the list.
                        if transfers.iter().any(|transfer| transfer["active"] == true) {
                            for (index, transfer) in transfers.iter_mut().enumerate() {
                                if transfer["active"] != true {
                                    *transfer = json!({"index": index, "removed": true});
                                }
                            }
                        } else {
                            transfers.clear();
                        }
                    }
                }
                let mut data = state.browser_data.borrow_mut();
                data.history.clear();
                data.previous.clear();
                data.last_run = 0;
                data.closed_now = 0;
                data.closed_tabs.clear();
                data.closed_before.clear();
                data.downloads.clear();
                data.zooms.clear();
                data.save(false);
            },
            Some("clearSiteData") if !window.is_privacy() => {
                let id = request["id"].clone();
                let sender = self.profile_sender.clone();
                let proxy = self.proxy.clone();
                state
                    .servo()
                    .site_data_manager()
                    .clear_all_public_data(move |all_gone| {
                        let _ = sender.send(if all_gone {
                            json!({ "id": id, "result": true })
                        } else {
                            json!({ "id": id, "error": "Some files are in use. Close the open tabs and try again" })
                        });
                        let _ = proxy.send_event(AppEvent::Waker(None));
                    });
            },
            Some("moveTab") => {
                if let Some(view) = target_view(window, &request["tab"]) {
                    let before = target_view(window, &request["before"]).map(|view| view.id());
                    window
                        .webview_collection
                        .borrow_mut()
                        .move_before(view.id(), before);
                    window.set_needs_update();
                }
            },
            Some("downloadInstead") => {
                if let Some(view) = target_view(window, &request["tab"]) &&
                    let Some(url) = request["url"].as_str()
                {
                    self.download_instead(window, state, &view, url);
                }
            },
            Some("cancelDownload") => {
                if let Some(index) = request["index"].as_u64() &&
                    let Some((stop, download)) =
                        self.transfers.stops.borrow().get(&(index as usize))
                {
                    stop.store(true, Ordering::Relaxed);
                    download.cancel();
                    // The worker can need seconds to put its file away.
                    let _ = self.transfers.sender.send((
                        index as usize,
                        json!({"status": "Cancelled", "active": false}),
                    ));
                }
            },
            Some("newWindow") => {
                let url = Url::parse("servo:newtab").expect("valid new tab URL");
                window.queue_user_interface_command(UserInterfaceCommand::NewWindow(
                    crate::window::TopLevelWebViewCreationRequest::WithUrl(url),
                ));
            },
            Some("newPrivacyWindow") => {
                window.queue_user_interface_command(UserInterfaceCommand::NewPrivacyWindow)
            },
            Some("reopenTab") => self.reopen_tab(window, state),
            Some("dismissUnclean") => state.browser_data.borrow_mut().unclean = false,
            Some("restoreTabs") => {
                window.queue_user_interface_command(UserInterfaceCommand::RestoreSession)
            },
            Some("focusPage") => focus_page(window),
            Some("fieldMenu") => super::headed_window::open_page_menu(&self.view),
            Some("dialogResponse") => self.answer_dialog(window, state, &request),
            Some("focusChrome") => {
                if let Some(headed) = window.platform_window().as_headed_window() {
                    headed.focus_chrome(window, true);
                }
            },
            Some("download") => {
                if let Some(url) = request["url"].as_str() {
                    let page = window.active_webview().and_then(|view| view.url());
                    let again = request["index"].as_u64().map(|index| index as usize);
                    self.download(window, state, page, url, again);
                }
            },
            Some("removeDownload") => {
                if let Some(index) = request["index"].as_u64() {
                    self.forget_transfer(window, state, index as usize);
                }
            },
            Some("openDownload" | "showDownload") => {
                let path = request["index"].as_u64().and_then(|index| {
                    self.transfers.list.borrow().get(index as usize)?["path"]
                        .as_str()
                        .map(PathBuf::from)
                });
                if path.as_ref().is_some_and(|path| !path.exists()) &&
                    let Some(index) = request["index"].as_u64() &&
                    let Some(transfer) = self.transfers.list.borrow_mut().get_mut(index as usize)
                {
                    transfer["path"] = Value::Null;
                    transfer["status"] = json!("The file was moved or deleted");
                    window.set_needs_update();
                }
                // Only a file this window saved, and only once it is finished, is handed out.
                if let Some(path) = path.filter(|path| path.exists()) {
                    if request["op"] == "openDownload" {
                        self.open_file(&path);
                    } else if let Some(folder) = path.parent() {
                        self.open_file(folder);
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
                    let Some(text) = request["text"].as_str()
                {
                    let id = request["id"].clone();
                    let messages = Rc::downgrade(&self.messages);
                    view.evaluate_javascript(
                        format!(
                            "({FIND})({}, {}, {})",
                            json!(text),
                            request["backward"] == true,
                            request["stay"] == true
                        ),
                        move |result| {
                            if let Some(messages) = messages.upgrade() &&
                                !id.is_null()
                            {
                                let result = result.map_or(Value::Null, json_value);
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
                let page = window.active_webview().and_then(|view| view.url());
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
            Some("keepOpen") => self.transfers.asked.set(None),
            Some("closeAnyway") => match self.transfers.asked.get() {
                Some((_, true)) => state.schedule_exit(),
                _ => window.schedule_close(),
            },
            Some("newTab") => window.queue_user_interface_command(UserInterfaceCommand::NewWebView),
            Some(step @ ("back" | "forward")) => {
                window.queue_user_interface_command(if step == "back" {
                    UserInterfaceCommand::Back
                } else {
                    UserInterfaceCommand::Forward
                });
            },
            Some("stop") => {
                if let Some(view) = window.active_webview() {
                    self.stop(&view);
                    window.set_needs_update();
                }
            },
            Some("zoom") => {
                if let Some(view) = window.active_webview() {
                    let step = request["step"].as_i64().filter(|step| *step != 0);
                    self.change_zoom(view.id(), step.map(|step| 0.1 * step.signum() as f32));
                    window.set_needs_update();
                }
            },
            Some("reload") => {
                if let Some(view) =
                    target_view(window, &request["tab"]).or_else(|| window.active_webview())
                {
                    self.reload(&view);
                    window.set_needs_update();
                }
            },
            Some("selectTab" | "closeTab") => {
                if let Some(view) = target_view(window, &request["tab"]) {
                    if request["op"] == "selectTab" {
                        window.activate_webview(view.id());
                        focus_page(window);
                    } else if window.webviews().len() > 1 || !self.hold_close(false) {
                        self.closing_batch
                            .set(request["batch"].as_u64().unwrap_or(0));
                        window.close_tab(view.id());
                        self.closing_batch.set(0);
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

    /// Only what was typed `since` then belongs in the field.
    pub(super) fn focus_address(&self, since: u64) {
        self.view
            .evaluate_javascript(format!("window.focusAddress({since})"), |_| {});
    }

    /// Tell the interface that the shell saw something it draws a surface for: `summon` (the
    /// lone Alt), `corner` and `cornerLeave` (the pointer), or `dismiss` (a press on the page).
    pub(crate) fn event(&self, name: &str) {
        if self.ready.get() {
            self.deliver("chromeEvent", &json!({ "type": name }));
        }
    }

    /// Tell the interface how the window and its buttons look now.
    #[cfg(target_os = "windows")]
    pub(crate) fn window_state(&self, state: &Value) {
        if self.ready.get() {
            self.deliver("chromeEvent", state);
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

/// The address a `navigate` or `openTab` request asks for. The interface says when the text is for
/// the search engine, so that what it announced is what happens.
fn requested_url(request: &Value, state: &RunningAppState) -> Option<servo::ServoUrl> {
    let input = request["url"].as_str()?;
    let page = &state.servoshell_preferences.searchpage;
    if request["search"] == true {
        return crate::parser::try_as_search_page(input.trim(), page);
    }
    crate::parser::location_bar_input_to_url(input, page)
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

const FIND: &str = r#"function(text, backward, stay) {
    if (!text || !document.body) return [0, 0];
    // Words that cross a link or bold text are one text, and line breaks in the source are spaces.
    const INLINE = /^(a|abbr|acronym|b|bdi|bdo|big|cite|code|del|dfn|em|font|i|ins|kbd|label|mark|q|s|samp|small|span|strike|strong|sub|sup|time|tt|u|var|wbr)$/i;
    const SKIPPED = /^(script|style|noscript|template|textarea|select|title)$/i;
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, node =>
        node.nodeType === 1 && SKIPPED.test(node.localName) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT);
    const blockOf = element => { while (element !== document.body && INLINE.test(element.localName)) element = element.parentElement; return element; };
    // One letter of the page stays one letter here, also where the small form is two, as for "İ".
    const small = letter => letter.toLowerCase()[0];
    const pattern = text.split("").map(small).join("").replace(/\s+/g, " ");
    const matches = [];
    let parts = [], line = "", places = [], block = null, node;
    const search = () => {
        for (let index = line.indexOf(pattern); index >= 0 && matches.length < 1000; index = line.indexOf(pattern, index + pattern.length)) {
            const [startNode, start] = places[index], [endNode, end] = places[index + pattern.length - 1];
            if (startNode.parentElement?.getClientRects().length && endNode.parentElement?.getClientRects().length)
                matches.push([startNode, start, endNode, end + 1]);
        }
    };
    const flush = () => {
        if (parts.some(part => part.data)) {
            line = ""; places = [];
            const letters = [];
            for (const part of parts) {
                const data = part.data;
                for (let at = 0; at < data.length; at++) {
                    const space = /\s/.test(data[at]);
                    if (space && letters[letters.length - 1] === " ") continue;
                    letters.push(space ? " " : small(data[at]));
                    places.push([part, at]);
                }
            }
            line = letters.join("");
            search();
        }
        parts = [];
    };
    while (matches.length < 1000 && (node = walker.nextNode())) {
        if (node.nodeType === 1) {
            if (!INLINE.test(node.localName)) flush();
            continue;
        }
        const own = blockOf(node.parentElement);
        if (own !== block) { flush(); block = own; }
        parts.push(node);
    }
    flush();
    if (!matches.length && getSelection().type === "Range") getSelection().removeAllRanges();
    if (!matches.length) return [0, 0, Boolean(document.querySelector("iframe, frame"))];
    const selection = getSelection();
    const current = matches.findIndex(([node, index]) => selection.anchorNode === node && selection.anchorOffset === index);
    const direction = backward ? -1 : 1, count = matches.length;
    // The first search starts where the person is: at the selection or the last click, or else at the top of the view.
    const place = selection.anchorNode, holds = place?.nodeType === 1 ? place : place?.parentElement, area = holds?.getBoundingClientRect();
    const seen = area && area.bottom > 0 && area.top < innerHeight;
    const ahead = current !== -1 ? current : matches.findIndex(([node, index]) => !seen ? node.parentElement.getBoundingClientRect().bottom > 0 :
        node === place ? index >= selection.anchorOffset : place.compareDocumentPosition(node) & 4);
    const next = current === -1 && !backward ? Math.max(0, ahead) : stay && current !== -1 ? current : ((ahead === -1 ? count : ahead) + direction + count) % count;
    const [target, start, last, end] = matches[next];
    selection.setBaseAndExtent(target, start, last, end);
    const holder = target.parentElement;
    holder.scrollIntoView({block:"nearest", behavior:"instant"});
    // The engine gives a range no position, so the text before the match says how far down it is.
    const before = document.createRange();
    before.setStart(holder, 0);
    before.setEnd(target, start);
    const rows = text => /^(pre|break)/.test(getComputedStyle(holder).whiteSpace) ? text.split("\n").length - 1 : text.length;
    const box = holder.getBoundingClientRect(), size = Math.min(24, box.height);
    const top = box.top + (box.height - size) * Math.min(1, rows(before.toString()) / Math.max(1, rows(holder.textContent)));
    if (top < 60 || top + size > innerHeight - 20) scrollBy({top: top - innerHeight / 3, behavior:"instant"});
    return [next + 1, matches.length];
}"#;
