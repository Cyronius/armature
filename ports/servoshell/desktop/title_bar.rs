/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Lets the interface draw the title bar on Windows, while Windows still moves and snaps the window.

use std::cell::Cell;
use std::rc::Rc;

use serde_json::{Value, json};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ScreenToClient,
};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent, VK_LBUTTON,
};
use windows_sys::Win32::UI::Shell::{
    ABM_GETAUTOHIDEBAREX, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA, DefSubclassProc,
    RemoveWindowSubclass, SHAppBarMessage, SetWindowSubclass,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use winit::event_loop::EventLoopProxy;

use super::event_loop::AppEvent;
use crate::window::ServoShellWindowId;

/// How long the interface has to say where its buttons are before the normal title bar returns.
const PATIENCE_MS: u32 = 5000;
const TIMER: usize = 0xA27;
/// The part of the top edge that resizes the window, in CSS pixels.
const EDGE: f32 = 4.0;
const MAX_COVERS: usize = 8;

#[derive(Clone, Copy, Debug)]
pub enum TitleBarEvent {
    /// The window or one of its buttons looks different now.
    Changed,
    Press,
    MiddleClick,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

impl Button {
    fn from_hit(hit: u32) -> Option<Self> {
        match hit {
            HTMINBUTTON => Some(Self::Minimize),
            HTMAXBUTTON => Some(Self::Maximize),
            HTCLOSE => Some(Self::Close),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Minimize => "minimize",
            Self::Maximize => "maximize",
            Self::Close => "close",
        }
    }
}

/// Where the title bar is, in CSS pixels. Everything is measured from the right edge where it
/// can be, so that it stays right while the window changes its size.
#[derive(Clone, Copy, Default)]
struct Area {
    left: f32,
    right: f32,
    height: f32,
    button: f32,
    covers: [Option<(f32, f32, f32, f32)>; MAX_COVERS],
}

impl Area {
    fn from_request(request: &Value) -> Self {
        let length = |value: &Value| value.as_f64().unwrap_or_default().clamp(0.0, 8192.0) as f32;
        let mut covers = [None; MAX_COVERS];
        if let Some(list) = request["covers"].as_array() {
            for (slot, cover) in covers.iter_mut().zip(list) {
                *slot = Some((
                    length(&cover["x"]),
                    length(&cover["y"]),
                    length(&cover["width"]),
                    length(&cover["height"]),
                ));
            }
        }
        Self {
            left: length(&request["left"]),
            right: length(&request["right"]),
            height: length(&request["height"]),
            button: length(&request["button"]),
            covers,
        }
    }

    fn hit(&self, x: f32, y: f32, width: f32, resizable: bool) -> u32 {
        if resizable && y < EDGE {
            return HTTOP;
        }
        let covered = self
            .covers
            .iter()
            .flatten()
            .any(|&(left, top, w, h)| x >= left && x < left + w && y >= top && y < top + h);
        if y >= self.height || covered {
            return HTCLIENT;
        }
        let from_right = width - x;
        if self.button > 0.0 && from_right <= 3.0 * self.button {
            return match (from_right / self.button).ceil() as u32 {
                0 | 1 => HTCLOSE,
                2 => HTMAXBUTTON,
                _ => HTMINBUTTON,
            };
        }
        if x >= self.left && from_right > self.right {
            HTCAPTION
        } else {
            HTCLIENT
        }
    }
}

pub(crate) struct TitleBar {
    hwnd: HWND,
    id: ServoShellWindowId,
    proxy: EventLoopProxy<AppEvent>,
    scale_override: Option<f32>,
    /// Off while Windows draws the title bar.
    own: Cell<bool>,
    area: Cell<Area>,
    active: Cell<bool>,
    hot: Cell<Option<Button>>,
    pressed: Cell<Option<Button>>,
    told: Cell<(bool, bool, Option<Button>, Option<Button>)>,
}

impl TitleBar {
    pub(crate) fn new(
        hwnd: isize,
        id: ServoShellWindowId,
        proxy: EventLoopProxy<AppEvent>,
        scale_override: Option<f32>,
    ) -> Option<Rc<Self>> {
        let hwnd = hwnd as HWND;
        let bar = Rc::new(Self {
            hwnd,
            id,
            proxy,
            scale_override,
            own: Cell::new(true),
            area: Cell::default(),
            active: Cell::new(true),
            hot: Cell::new(None),
            pressed: Cell::new(None),
            told: Cell::new((false, true, None, None)),
        });
        let data = Rc::into_raw(bar.clone());
        // SAFETY: the window belongs to this thread, and `WM_NCDESTROY` gives the reference back.
        unsafe {
            if SetWindowSubclass(hwnd, Some(procedure), TIMER, data as usize) == 0 {
                drop(Rc::from_raw(data));
                return None;
            }
            SetTimer(hwnd, TIMER, PATIENCE_MS, None);
            let mut rect = RECT::default();
            GetWindowRect(hwnd, &mut rect);
            bar.refresh_frame(Some((
                rect.right - rect.left,
                rect.bottom - rect.top - bar.saved_height(),
            )));
        }
        Some(bar)
    }

    fn refresh_frame(&self, size: Option<(i32, i32)>) {
        let (width, height) = size.unwrap_or_default();
        let keep = if size.is_none() { SWP_NOSIZE } else { 0 };
        let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | keep;
        // SAFETY: this only changes the size and the frame of our own window.
        unsafe { SetWindowPos(self.hwnd, std::ptr::null_mut(), 0, 0, width, height, flags) };
    }

    fn dpi(&self) -> u32 {
        // SAFETY: a plain query about our own window.
        unsafe { GetDpiForWindow(self.hwnd) }.max(96)
    }

    /// How much less height, in device pixels, the window needs than winit expects.
    pub(crate) fn saved_height(&self) -> i32 {
        if !self.has_frame() || !self.own.get() {
            return 0;
        }
        let mut rect = RECT::default();
        // SAFETY: plain queries about our own window.
        unsafe {
            let style = GetWindowLongW(self.hwnd, GWL_STYLE) as u32;
            let extended = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            AdjustWindowRectExForDpi(&mut rect, style, 0, extended, self.dpi());
        }
        -rect.top
    }

    /// A window that fills the screen has no frame.
    fn has_frame(&self) -> bool {
        // SAFETY: a plain query about our own window.
        unsafe { GetWindowLongW(self.hwnd, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION }
    }

    fn maximized(&self) -> bool {
        // SAFETY: a plain query about our own window.
        unsafe { IsZoomed(self.hwnd) != 0 }
    }

    /// The interface says where its title bar is.
    pub(crate) fn place(&self, request: &Value) {
        self.area.set(Area::from_request(request));
        // SAFETY: the timer belongs to our own window.
        unsafe { KillTimer(self.hwnd, TIMER) };
        self.set_own(true);
    }

    /// Without an interface nothing draws the buttons, so Windows draws its title bar again.
    pub(crate) fn give_back(&self) {
        self.set_own(false);
    }

    fn set_own(&self, own: bool) {
        if self.own.replace(own) != own {
            self.refresh_frame(None);
        }
    }

    pub(crate) fn act(&self, action: &str) {
        let command = match action {
            "minimize" => SC_MINIMIZE,
            "maximize" if self.maximized() => SC_RESTORE,
            "maximize" => SC_MAXIMIZE,
            "close" => SC_CLOSE,
            _ => return,
        };
        // SAFETY: the message goes to our own window.
        unsafe { PostMessageW(self.hwnd, WM_SYSCOMMAND, command as WPARAM, 0) };
    }

    pub(crate) fn describe(&self) -> Value {
        json!({
            "type": "window",
            "maximized": self.maximized(),
            "active": self.active.get(),
            "hot": self.hot.get().map(Button::name),
            "pressed": self.pressed.get().map(Button::name),
        })
    }

    fn tell(&self, event: TitleBarEvent) {
        let _ = self.proxy.send_event(AppEvent::TitleBar(self.id, event));
    }

    fn tell_changes(&self) {
        let now = (
            self.maximized(),
            self.active.get(),
            self.hot.get(),
            self.pressed.get(),
        );
        if self.told.replace(now) != now {
            self.tell(TitleBarEvent::Changed);
        }
    }

    fn hit_test(&self, position: LPARAM) -> u32 {
        // Displays to the left of or above the main one have negative positions.
        let mut point = POINT {
            x: i32::from(position as u16 as i16),
            y: i32::from((position >> 16) as u16 as i16),
        };
        let mut client = RECT::default();
        // SAFETY: plain queries about our own window.
        unsafe {
            ScreenToClient(self.hwnd, &mut point);
            GetClientRect(self.hwnd, &mut client);
        }
        let scale = self
            .scale_override
            .unwrap_or_else(|| self.dpi() as f32 / 96.0);
        self.area.get().hit(
            point.x as f32 / scale,
            point.y as f32 / scale,
            client.right as f32 / scale,
            !self.maximized(),
        )
    }

    /// Windows places a maximized window with its frame outside the screen.
    fn trim_maximized(&self, rect: &mut RECT) {
        let dpi = self.dpi();
        // SAFETY: plain queries, with structures of the right size.
        unsafe {
            rect.top += GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) +
                GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
            let mut data = APPBARDATA {
                cbSize: size_of::<APPBARDATA>() as u32,
                ..Default::default()
            };
            if SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 & ABS_AUTOHIDE == 0 {
                return;
            }
            let mut monitor = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(
                MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            );
            data.rc = monitor.rcMonitor;
            // A hidden taskbar only comes back when a line of the screen stays free for it.
            for edge in 0..4 {
                data.uEdge = edge;
                if SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut data) == 0 {
                    continue;
                }
                match edge {
                    0 => rect.left += 2,
                    1 => rect.top += 2,
                    2 => rect.right -= 2,
                    _ => rect.bottom -= 2,
                }
            }
        }
    }

    /// Returns the answer to a message that is dealt with here.
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        // SAFETY: passes the message of our own window on, as Windows gave it.
        let pass = || unsafe { DefSubclassProc(self.hwnd, message, wparam, lparam) };
        match message {
            WM_TIMER if wparam == TIMER => {
                // SAFETY: the timer belongs to our own window.
                unsafe { KillTimer(self.hwnd, TIMER) };
                log::warn!("The interface did not draw its window buttons in time");
                self.give_back();
                return Some(0);
            },
            WM_NCACTIVATE => {
                self.active.set(wparam != 0);
                self.tell_changes();
                return None;
            },
            WM_SIZE => {
                let result = pass();
                self.tell_changes();
                return Some(result);
            },
            _ if !self.own.get() || !self.has_frame() => return None,
            _ => {},
        }
        match message {
            WM_NCCALCSIZE if wparam != 0 => {
                // SAFETY: Windows passes this structure when `wparam` is not zero.
                let rect = unsafe { &mut (*(lparam as *mut NCCALCSIZE_PARAMS)).rgrc[0] };
                let top = rect.top;
                let result = pass();
                rect.top = top;
                if self.maximized() {
                    self.trim_maximized(rect);
                }
                Some(result)
            },
            WM_GETMINMAXINFO => {
                let result = pass();
                // SAFETY: Windows passes this structure with the message.
                let info = unsafe { &mut *(lparam as *mut MINMAXINFO) };
                info.ptMinTrackSize.y -= self.saved_height();
                Some(result)
            },
            WM_DPICHANGED => {
                let result = pass();
                if !self.maximized() {
                    let mut rect = RECT::default();
                    // SAFETY: a plain query about our own window.
                    unsafe { GetWindowRect(self.hwnd, &mut rect) };
                    // winit adds the height of a title bar to the size that it keeps.
                    self.refresh_frame(Some((
                        rect.right - rect.left,
                        rect.bottom - rect.top - self.saved_height(),
                    )));
                }
                Some(result)
            },
            WM_NCHITTEST => {
                let hit = pass();
                Some(if hit == HTCLIENT as LRESULT {
                    self.hit_test(lparam) as LRESULT
                } else {
                    hit
                })
            },
            WM_NCMOUSEMOVE => {
                self.hot.set(Button::from_hit(wparam as u32));
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: self.hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: plain calls about our own window.
                unsafe {
                    TrackMouseEvent(&mut track);
                    if GetKeyState(i32::from(VK_LBUTTON)) >= 0 {
                        self.pressed.set(None);
                    }
                }
                self.tell_changes();
                None
            },
            WM_NCMOUSELEAVE | WM_MOUSEMOVE | WM_MOUSELEAVE => {
                self.hot.set(None);
                self.pressed.set(None);
                self.tell_changes();
                None
            },
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                self.tell(TitleBarEvent::Press);
                // Windows would draw its own old buttons here.
                let button = Button::from_hit(wparam as u32)?;
                self.hot.set(Some(button));
                self.pressed.set(Some(button));
                self.tell_changes();
                Some(0)
            },
            WM_NCLBUTTONUP => {
                let pressed = self.pressed.take();
                // The window can go away under the pointer, and then no message says that it left.
                self.hot.set(None);
                self.tell_changes();
                let button = Button::from_hit(wparam as u32)?;
                if pressed == Some(button) {
                    self.act(button.name());
                }
                Some(0)
            },
            WM_NCRBUTTONDOWN => {
                self.tell(TitleBarEvent::Press);
                None
            },
            WM_NCMBUTTONUP if wparam as u32 == HTCAPTION => {
                self.tell(TitleBarEvent::MiddleClick);
                None
            },
            _ => None,
        }
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let bar = data as *const TitleBar;
    // SAFETY: `data` holds a reference of its own until `WM_NCDESTROY`, the last message.
    unsafe {
        if message == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(procedure), id);
            drop(Rc::from_raw(bar));
        } else if let Some(result) = (*bar).handle(message, wparam, lparam) {
            return result;
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Area {
        Area::from_request(&json!({
            "left": 300, "right": 138, "height": 40, "button": 46,
            "covers": [{"x": 500, "y": 30, "width": 100, "height": 200}],
        }))
    }

    #[test]
    fn a_window_keeps_its_edge_its_title_and_its_buttons() {
        let hit = |x, y| area().hit(x, y, 1000.0, true);
        assert_eq!(hit(400.0, 2.0), HTTOP);
        assert_eq!(hit(100.0, 20.0), HTCLIENT);
        assert_eq!(hit(400.0, 20.0), HTCAPTION);
        assert_eq!(hit(861.0, 20.0), HTCAPTION);
        assert_eq!(hit(870.0, 20.0), HTMINBUTTON);
        assert_eq!(hit(930.0, 20.0), HTMAXBUTTON);
        assert_eq!(hit(999.0, 20.0), HTCLOSE);
        assert_eq!(hit(400.0, 41.0), HTCLIENT);
    }

    #[test]
    fn a_popup_over_the_title_takes_the_pointer() {
        assert_eq!(area().hit(550.0, 35.0, 1000.0, true), HTCLIENT);
        assert_eq!(area().hit(550.0, 25.0, 1000.0, true), HTCAPTION);
    }

    #[test]
    fn a_maximized_window_has_its_buttons_at_the_top_edge() {
        assert_eq!(area().hit(999.0, 0.0, 1000.0, false), HTCLOSE);
        assert_eq!(area().hit(400.0, 0.0, 1000.0, false), HTCAPTION);
    }

    #[test]
    fn nothing_is_a_title_before_the_interface_says_so() {
        assert_eq!(Area::default().hit(400.0, 20.0, 1000.0, true), HTCLIENT);
    }
}
