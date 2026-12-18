/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedder_traits::ClipboardData;
use serde::Serialize;
use serde::de::DeserializeOwned;
use servo_base::generic_channel::GenericCallback;

use crate::WebView;

#[cfg(all(feature = "clipboard", target_os = "windows"))]
#[path = "clipboard_windows.rs"]
mod windows;

#[cfg(all(feature = "clipboard", target_os = "linux", not(target_env = "ohos")))]
#[path = "clipboard_wayland.rs"]
mod wayland;

pub type StringRequest = ClipboardRequest<String>;

pub struct ClipboardRequest<T: Serialize + DeserializeOwned + Send + 'static> {
    pub(crate) result_sender: GenericCallback<Result<T, String>>,
    response_sent: bool,
}

impl<T: Serialize + DeserializeOwned + Send + 'static> ClipboardRequest<T> {
    pub fn success(mut self, value: T) {
        let _ = self.result_sender.send(Ok(value));
        self.response_sent = true;
    }

    pub fn failure(mut self, message: String) {
        let _ = self.result_sender.send(Err(message));
        self.response_sent = true;
    }
}

impl<T: Serialize + DeserializeOwned + Send + 'static> From<GenericCallback<Result<T, String>>>
    for ClipboardRequest<T>
{
    fn from(result_sender: GenericCallback<Result<T, String>>) -> Self {
        Self {
            result_sender,
            response_sent: false,
        }
    }
}

impl<T: Serialize + DeserializeOwned + Send + 'static> Drop for ClipboardRequest<T> {
    fn drop(&mut self) {
        if !self.response_sent {
            let _ = self
                .result_sender
                .send(Err("No response sent to request.".into()));
        }
    }
}

/// A delegate that is responsible for accessing the system clipboard. On Mac, Windows, and
/// Linux if the `clipboard` feature is enabled, a default delegate is automatically used
/// that implements clipboard support. An embedding application can override this delegate
/// by using this trait.
pub trait ClipboardDelegate {
    /// A request to clear all contents of the system clipboard.
    fn clear(&self, _webview: WebView) {}

    /// A request to get the text contents of the system clipboard. Once the contents are
    /// retrieved the embedder should call [`StringRequest::success`] with the text or
    /// [`StringRequest::failure`] with a failure message.
    fn get_text(&self, _webview: WebView, _request: StringRequest) {}

    /// A request to set the text contents of the system clipboard to `new_contents`.
    fn set_text(&self, _webview: WebView, _new_contents: String) {}

    /// The current native clipboard sequence, if the platform provides one.
    fn change_count(&self) -> Option<u64> {
        None
    }

    /// A request to retrieve the representations of one item.
    fn get_data(&self, webview: WebView, request: ClipboardRequest<ClipboardData>) {
        let mut request = Some(request);
        let callback = GenericCallback::<Result<String, String>>::new(move |result| {
            let Some(request) = request.take() else {
                return;
            };
            match result {
                Ok(Ok(text)) => {
                    request.success(vec![("text/plain".into(), String::into_bytes(text))])
                },
                Ok(Err(message)) => request.failure(message),
                Err(error) => request.failure(error.to_string()),
            }
        })
        .expect("Could not create clipboard callback");
        self.get_text(webview, StringRequest::from(callback));
    }

    /// A request to replace the current item with the supplied representations.
    fn set_data(&self, webview: WebView, data: ClipboardData, request: ClipboardRequest<()>) {
        match data.as_slice() {
            [] => self.clear(webview),
            [(format, bytes)] if format == "text/plain" => {
                self.set_text(webview, String::from_utf8_lossy(bytes).into_owned());
            },
            _ => {
                request.failure("The clipboard delegate does not support these formats.".into());
                return;
            },
        }
        request.success(());
    }

    /// Write data provided by an input event, which may include platform-native data.
    fn set_data_from_copy(
        &self,
        webview: WebView,
        data: ClipboardData,
        request: ClipboardRequest<()>,
    ) {
        self.set_data(webview, data, request);
    }
}

pub(crate) struct DefaultClipboardDelegate;

impl ClipboardDelegate for DefaultClipboardDelegate {
    #[cfg(all(feature = "clipboard", target_os = "windows"))]
    fn change_count(&self) -> Option<u64> {
        clipboard_win::raw::seq_num().map(|sequence| u64::from(sequence.get()))
    }

    #[cfg(all(feature = "clipboard", target_os = "windows"))]
    fn get_data(&self, _webview: WebView, request: ClipboardRequest<ClipboardData>) {
        match windows::get_data() {
            Ok(data) => request.success(data),
            Err(message) => request.failure(message),
        }
    }

    #[cfg(all(feature = "clipboard", target_os = "windows"))]
    fn set_data(&self, _webview: WebView, data: ClipboardData, request: ClipboardRequest<()>) {
        match windows::set_data(data, true) {
            Ok(()) => request.success(()),
            Err(message) => request.failure(message),
        }
    }

    #[cfg(all(feature = "clipboard", target_os = "windows"))]
    fn set_data_from_copy(
        &self,
        _webview: WebView,
        data: ClipboardData,
        request: ClipboardRequest<()>,
    ) {
        match windows::set_data(data, false) {
            Ok(()) => request.success(()),
            Err(message) => request.failure(message),
        }
    }

    #[cfg(all(
        feature = "clipboard",
        not(any(target_os = "windows", target_os = "android", target_env = "ohos"))
    ))]
    fn get_data(&self, _webview: WebView, request: ClipboardRequest<ClipboardData>) {
        #[cfg(target_os = "linux")]
        if wayland::available() {
            return match wayland::get_data() {
                Ok(data) => request.success(data),
                Err(message) => request.failure(message),
            };
        }
        match clipboard::get_data() {
            Ok(data) => request.success(data),
            Err(message) => request.failure(message),
        }
    }

    #[cfg(all(
        feature = "clipboard",
        not(any(target_os = "windows", target_os = "android", target_env = "ohos"))
    ))]
    fn set_data(&self, _webview: WebView, data: ClipboardData, request: ClipboardRequest<()>) {
        #[cfg(target_os = "linux")]
        if wayland::available() {
            return match wayland::set_data(data, true) {
                Ok(()) => request.success(()),
                Err(message) => request.failure(message),
            };
        }
        match clipboard::set_data(data) {
            Ok(()) => request.success(()),
            Err(message) => request.failure(message),
        }
    }

    #[cfg(all(feature = "clipboard", target_os = "linux", not(target_env = "ohos")))]
    fn set_data_from_copy(
        &self,
        webview: WebView,
        data: ClipboardData,
        request: ClipboardRequest<()>,
    ) {
        if wayland::available() {
            match wayland::set_data(data, false) {
                Ok(()) => request.success(()),
                Err(message) => request.failure(message),
            }
        } else {
            self.set_data(webview, data, request);
        }
    }

    fn clear(&self, _webview: WebView) {
        clipboard::clear();
    }

    fn get_text(&self, _webview: WebView, request: StringRequest) {
        #[cfg(all(feature = "clipboard", target_os = "linux", not(target_env = "ohos")))]
        if wayland::available() {
            return match wayland::get_text() {
                Ok(text) => request.success(text),
                Err(message) => request.failure(message),
            };
        }
        clipboard::get_text(request);
    }

    fn set_text(&self, _webview: WebView, new_contents: String) {
        #[cfg(all(feature = "clipboard", target_os = "windows"))]
        let new_contents = windows::native_text(new_contents.as_bytes());
        clipboard::set_text(new_contents);
    }
}

mod fallback_clipboard {
    use parking_lot::Mutex;

    use super::{ClipboardData, StringRequest};

    // Keep a clipboard item in process when an embedder has no native clipboard.
    static SHARED_FALLBACK_CLIPBOARD: Mutex<ClipboardData> = Mutex::new(Vec::new());

    pub(super) fn clear() {
        SHARED_FALLBACK_CLIPBOARD.lock().clear();
    }

    pub(super) fn get_text(request: StringRequest) {
        let text = SHARED_FALLBACK_CLIPBOARD
            .lock()
            .iter()
            .find(|(format, _)| format == "text/plain")
            .map(|(_, value)| String::from_utf8_lossy(value).into_owned())
            .unwrap_or_default();
        request.success(text);
    }

    pub(super) fn set_text(new_contents: String) {
        *SHARED_FALLBACK_CLIPBOARD.lock() =
            vec![("text/plain".to_owned(), new_contents.into_bytes())];
    }

    #[cfg(all(
        feature = "clipboard",
        not(any(target_os = "windows", target_os = "android", target_env = "ohos"))
    ))]
    pub(super) fn get_data() -> ClipboardData {
        SHARED_FALLBACK_CLIPBOARD.lock().clone()
    }

    #[cfg(all(
        feature = "clipboard",
        not(any(target_os = "windows", target_os = "android", target_env = "ohos"))
    ))]
    pub(super) fn set_data(data: ClipboardData) {
        *SHARED_FALLBACK_CLIPBOARD.lock() = data;
    }
}

#[cfg(all(
    feature = "clipboard",
    not(any(target_os = "android", target_env = "ohos"))
))]
mod clipboard {
    use std::sync::OnceLock;

    use arboard::Clipboard;
    use parking_lot::Mutex;

    use super::StringRequest;
    use crate::clipboard_delegate::fallback_clipboard;

    /// A shared clipboard for use by the [`DefaultClipboardDelegate`](super::DefaultClipboardDelegate).
    /// This is protected by a mutex so that it can only be used by one thread at a time.
    /// The `arboard` documentation suggests that more than one thread shouldn't try to access
    /// the Windows clipboard at a time. See <https://docs.rs/arboard/latest/arboard/struct.Clipboard.html>.
    static SHARED_CLIPBOARD: OnceLock<Option<Mutex<Clipboard>>> = OnceLock::new();

    fn native_clipboard() -> Option<&'static Mutex<Clipboard>> {
        SHARED_CLIPBOARD
            .get_or_init(|| Clipboard::new().ok().map(Mutex::new))
            .as_ref()
    }

    fn with_shared_clipboard<ResultType>(
        callback: impl FnOnce(&mut Clipboard) -> Result<ResultType, arboard::Error>,
    ) -> Result<ResultType, arboard::Error> {
        match native_clipboard() {
            Some(clipboard_mutex) => callback(&mut clipboard_mutex.lock()),
            None => Err(arboard::Error::ClipboardNotSupported),
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub(super) fn get_data() -> Result<super::ClipboardData, String> {
        use image::ImageEncoder;

        let Some(clipboard) = native_clipboard() else {
            return Ok(fallback_clipboard::get_data());
        };
        let mut clipboard = clipboard.lock();
        let mut data = Vec::new();
        if let Ok(text) = clipboard.get_text() {
            data.push(("text/plain".to_owned(), text.into_bytes()));
        }
        if let Ok(html) = clipboard.get().html() {
            data.push(("text/html".to_owned(), html.into_bytes()));
        }
        if let Ok(image) = clipboard.get_image() {
            let width = u32::try_from(image.width).map_err(|error| error.to_string())?;
            let height = u32::try_from(image.height).map_err(|error| error.to_string())?;
            let mut bytes = Vec::new();
            image::codecs::png::PngEncoder::new(&mut bytes)
                .write_image(&image.bytes, width, height, image::ExtendedColorType::Rgba8)
                .map_err(|error| error.to_string())?;
            data.push(("image/png".to_owned(), bytes));
        }
        Ok(data)
    }

    #[cfg(not(target_os = "windows"))]
    pub(super) fn set_data(data: super::ClipboardData) -> Result<(), String> {
        let Some(clipboard) = native_clipboard() else {
            fallback_clipboard::set_data(data);
            return Ok(());
        };

        let mut text = None;
        let mut html = None;
        let mut png = None;
        for (format, bytes) in data {
            match format.as_str() {
                "text/plain" if text.is_none() => {
                    text = Some(String::from_utf8_lossy(&bytes).into_owned())
                },
                "text/html" if html.is_none() => {
                    html = Some(String::from_utf8_lossy(&bytes).into_owned())
                },
                "image/png" if png.is_none() => png = Some(bytes),
                _ => return Err("The native clipboard does not support this format.".to_owned()),
            }
        }

        let mut clipboard = clipboard.lock();
        match (text, html, png) {
            (text, Some(html), None) => clipboard.set_html(html, text),
            (Some(text), None, None) => clipboard.set_text(text),
            (None, None, Some(png)) => {
                let rgba = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
                    .map_err(|error| error.to_string())?
                    .into_rgba8();
                clipboard.set_image(arboard::ImageData {
                    width: rgba.width() as usize,
                    height: rgba.height() as usize,
                    bytes: rgba.into_raw().into(),
                })
            },
            (None, None, None) => clipboard.clear(),
            _ => {
                return Err(
                    "The native clipboard cannot write image and text data together.".to_owned(),
                );
            },
        }
        .map_err(|error| error.to_string())?;
        fallback_clipboard::clear();
        Ok(())
    }

    pub(super) fn clear() {
        let _ = with_shared_clipboard(|clipboard| clipboard.clear());
        fallback_clipboard::clear();
    }

    pub(super) fn get_text(request: StringRequest) {
        match with_shared_clipboard(|clipboard| clipboard.get_text()) {
            Ok(text) => request.success(text),
            Err(arboard::Error::ContentNotAvailable) => request.success(String::new()),
            Err(_) => fallback_clipboard::get_text(request),
        }
    }

    pub(super) fn set_text(new_contents: String) {
        match with_shared_clipboard(|clipboard| clipboard.set_text(&new_contents)) {
            Ok(()) => fallback_clipboard::clear(),
            Err(_) => fallback_clipboard::set_text(new_contents),
        }
    }
}

#[cfg(all(feature = "clipboard", target_env = "ohos"))]
mod clipboard {
    use super::StringRequest;
    use crate::clipboard_delegate::fallback_clipboard;

    pub(super) fn clear() {
        if let Err(error) = ohos_pasteboard::clear() {
            log::warn!(
                "OHOS pasteboard clear failed ({error}); using in-memory fallback_clipboard"
            );
            fallback_clipboard::clear();
        }
    }

    pub(super) fn get_text(request: StringRequest) {
        match ohos_pasteboard::get_text() {
            Ok(text) => request.success(text),
            Err(ohos_pasteboard::Error::NoText) => request.success(String::new()),
            Err(error) => {
                log::warn!(
                    "OHOS pasteboard get_text failed ({error}); using in-memory fallback_clipboard"
                );
                fallback_clipboard::get_text(request);
            },
        }
    }

    pub(super) fn set_text(new_contents: String) {
        if let Err(error) = ohos_pasteboard::set_text(&new_contents) {
            log::warn!(
                "OHOS pasteboard set_text failed ({error}); using in-memory fallback_clipboard"
            );
            fallback_clipboard::set_text(new_contents);
        }
    }
}

#[cfg(any(
    not(feature = "clipboard"),
    all(feature = "clipboard", target_os = "android")
))]
mod clipboard {
    use super::StringRequest;
    use crate::clipboard_delegate::fallback_clipboard;

    pub(super) fn clear() {
        fallback_clipboard::clear();
    }

    pub(super) fn get_text(request: StringRequest) {
        fallback_clipboard::get_text(request);
    }

    pub(super) fn set_text(new_contents: String) {
        fallback_clipboard::set_text(new_contents);
    }
}
