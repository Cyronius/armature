/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;
use std::ffi::{CString, c_char, c_int, c_void};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak, mpsc};
use std::{ptr, slice};

use glib::ffi::{GArray, GError, gboolean};
use glib::gobject_ffi::{self, GObject};
use glib::prelude::*;
use glib::translate::{IntoGlibPtr, from_glib_full};
use gstreamer::ffi::{GstBuffer, GstElement, GstObject};
use gstreamer::glib;
use gstreamer::prelude::ElementExtManual;
use servo_media::player::mse::{
    AppendMode, AppendResult, EndOfStreamError, MediaSource, MediaSourceError, SourceBuffer,
    SourceBufferEvent,
};

// GStreamer made the MSE library available in 1.24. Load it at runtime so that
// builds and ordinary media playback continue to work with the older baseline.
macro_rules! mse_api {
    ($($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)+) => {
        struct MseApi {
            _library: libloading::Library,
            $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)+
        }

        impl MseApi {
            fn load() -> Option<Self> {
                // SAFETY: These symbols and signatures are public GStreamer MSE APIs.
                // The shared object is retained for the lifetime of the process.
                unsafe {
                    let library = libloading::Library::new("libgstmse-1.0.so.0").ok()?;
                    $(let $name = *library.get(concat!(stringify!($name), "\0").as_bytes()).ok()?;)+
                    Some(Self { _library: library, $($name,)+ })
                }
            }
        }
    };
}

type ErrorOut = *mut *mut GError;

mse_api! {
    gst_media_source_is_type_supported: fn(*const c_char) -> gboolean;
    gst_media_source_error_quark: fn() -> glib::ffi::GQuark;
    gst_media_source_new: fn() -> *mut GstObject;
    gst_media_source_attach: fn(*mut GstObject, *mut GstElement);
    gst_media_source_detach: fn(*mut GstObject);
    gst_media_source_get_ready_state: fn(*mut GstObject) -> c_int;
    gst_media_source_get_duration: fn(*mut GstObject) -> u64;
    gst_media_source_set_duration: fn(*mut GstObject, u64, ErrorOut) -> gboolean;
    gst_media_source_add_source_buffer: fn(*mut GstObject, *const c_char, ErrorOut) -> *mut GstObject;
    gst_media_source_remove_source_buffer: fn(*mut GstObject, *mut GstObject, ErrorOut) -> gboolean;
    gst_media_source_end_of_stream: fn(*mut GstObject, c_int, ErrorOut) -> gboolean;
    gst_media_source_set_live_seekable_range: fn(*mut GstObject, u64, u64, ErrorOut) -> gboolean;
    gst_media_source_clear_live_seekable_range: fn(*mut GstObject, ErrorOut) -> gboolean;
    gst_source_buffer_get_append_mode: fn(*mut GstObject) -> c_int;
    gst_source_buffer_set_append_mode: fn(*mut GstObject, c_int, ErrorOut) -> gboolean;
    gst_source_buffer_get_buffered: fn(*mut GstObject, ErrorOut) -> *mut GArray;
    gst_source_buffer_get_timestamp_offset: fn(*mut GstObject) -> i64;
    gst_source_buffer_set_timestamp_offset: fn(*mut GstObject, i64, ErrorOut) -> gboolean;
    gst_source_buffer_get_append_window_start: fn(*mut GstObject) -> u64;
    gst_source_buffer_set_append_window_start: fn(*mut GstObject, u64, ErrorOut) -> gboolean;
    gst_source_buffer_get_append_window_end: fn(*mut GstObject) -> u64;
    gst_source_buffer_set_append_window_end: fn(*mut GstObject, u64, ErrorOut) -> gboolean;
    gst_source_buffer_append_buffer: fn(*mut GstObject, *mut GstBuffer, ErrorOut) -> gboolean;
    gst_source_buffer_abort: fn(*mut GstObject, ErrorOut) -> gboolean;
    gst_source_buffer_change_content_type: fn(*mut GstObject, *const c_char, ErrorOut) -> gboolean;
    gst_source_buffer_remove: fn(*mut GstObject, u64, u64, ErrorOut) -> gboolean;
}

fn api() -> Option<&'static MseApi> {
    static API: OnceLock<Option<MseApi>> = OnceLock::new();
    API.get_or_init(MseApi::load).as_ref()
}

fn call<T>(operation: impl FnOnce(ErrorOut) -> T) -> Result<T, MediaSourceError> {
    let mut error = ptr::null_mut();
    let result = operation(&mut error);
    if error.is_null() {
        return Ok(result);
    }

    // SAFETY: MSE returns ownership of a GError in the supplied out parameter.
    unsafe {
        let code = (*error).code;
        let domain = (*error).domain;
        glib::ffi::g_error_free(error);
        if domain != (api().unwrap().gst_media_source_error_quark)() {
            return Err(MediaSourceError::InvalidState);
        }
        Err(match code {
            1 => MediaSourceError::Type,
            2 => MediaSourceError::NotSupported,
            3 => MediaSourceError::NotFound,
            4 => MediaSourceError::QuotaExceeded,
            _ => MediaSourceError::InvalidState,
        })
    }
}

fn seconds(time: u64) -> f64 {
    if time == u64::MAX {
        return f64::INFINITY;
    }
    time as f64 / 1_000_000_000.
}

fn clock_time(seconds: f64) -> u64 {
    if seconds.is_infinite() {
        return u64::MAX;
    }
    ((seconds * 1_000_000_000.) as u64).min(u64::MAX - 1)
}

// GStreamer 1.28's MSE objects can lose their last ordinary reference
// on their own event task. Disposing the object there makes the native
// event queue try to join itself, then free queue memory it is still using.
// Retain the toggle reference until a separate thread has joined those tasks.
struct NativeDisposal {
    object: *mut GObject,
    scheduled: *mut AtomicBool,
}

// SAFETY: GstObject subclasses support access on multiple threads. The toggle
// reference keeps both the native object and its disposal data alive in transit.
unsafe impl Send for NativeDisposal {}

impl NativeDisposal {
    fn dispose(self) {
        // SAFETY: The toggle reference holds the object alive during disposal.
        // The native dispose methods stop the MSE event and append tasks. Only
        // the worker releases the toggle reference and its associated data.
        unsafe {
            gobject_ffi::g_object_run_dispose(self.object);
            gobject_ffi::g_object_remove_toggle_ref(
                self.object,
                Some(last_native_reference),
                self.scheduled.cast(),
            );
            drop(Box::from_raw(self.scheduled));
        }
    }
}

fn native_disposal_queue() -> &'static mpsc::Sender<NativeDisposal> {
    static QUEUE: OnceLock<mpsc::Sender<NativeDisposal>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<NativeDisposal>();
        std::thread::Builder::new()
            .name("MSE object disposal".into())
            .spawn(move || {
                for object in receiver {
                    object.dispose();
                }
            })
            .expect("Could not create the MSE disposal thread");
        sender
    })
}

unsafe extern "C" fn last_native_reference(
    data: *mut c_void,
    object: *mut GObject,
    last: gboolean,
) {
    if last == 0 {
        return;
    }

    let scheduled = data.cast::<AtomicBool>();
    // SAFETY: The data was allocated when adding the toggle reference. The
    // callback holds it until the disposal worker removes that reference.
    if !unsafe { &*scheduled }.swap(true, Ordering::AcqRel) {
        let _ = native_disposal_queue().send(NativeDisposal { object, scheduled });
    }
}

fn defer_native_disposal(object: &gstreamer::Object) {
    native_disposal_queue();
    let scheduled = Box::into_raw(Box::new(AtomicBool::new(false)));
    // SAFETY: This object has an ordinary reference and a GstObject is a
    // GObject. The callback schedules release of this additional reference.
    unsafe {
        gobject_ffi::g_object_add_toggle_ref(
            object.as_ptr().cast(),
            Some(last_native_reference),
            scheduled.cast(),
        );
    }
}

#[derive(Clone)]
pub(crate) struct GstMediaSource {
    object: gstreamer::Object,
    initialization: Arc<Mutex<Initialization>>,
}

#[derive(Default)]
struct Initialization {
    generation: u64,
    initialized: bool,
    first: Option<Weak<DeferredBuffer>>,
    waiting: VecDeque<Weak<DeferredBuffer>>,
}

impl GstMediaSource {
    pub(crate) fn available() -> bool {
        gstreamer::ElementFactory::find("msesrc").is_some() && api().is_some()
    }

    pub(crate) fn is_type_supported(mime: &str) -> bool {
        let Ok(mime) = CString::new(mime) else {
            return false;
        };
        // SAFETY: CString is valid for the duration of the call.
        Self::available() &&
            unsafe { (api().unwrap().gst_media_source_is_type_supported)(mime.as_ptr()) != 0 }
    }

    pub(crate) fn new() -> Option<Self> {
        if !Self::available() {
            return None;
        }
        // SAFETY: The constructor transfers a full reference to a GstObject subclass.
        let object = unsafe { from_glib_full((api()?.gst_media_source_new)()) };
        defer_native_disposal(&object);
        Some(Self {
            object,
            initialization: Default::default(),
        })
    }

    pub(crate) fn attach(&self, element: &gstreamer::Element) -> bool {
        if element.type_().name() != "GstMseSrc" {
            return false;
        }
        let initialization = Arc::downgrade(&self.initialization);
        let generation = self.initialization.lock().unwrap().generation;
        element.connect_notify(Some("ready-state"), move |element, _| {
            let ready_state = element.property_value("ready-state");
            if glib::EnumValue::from_value(&ready_state).is_none_or(|(_, state)| state.value() == 0)
            {
                return;
            }
            let Some(initialization) = initialization.upgrade() else {
                return;
            };
            let waiting = {
                let mut state = initialization.lock().unwrap();
                if state.generation != generation || state.initialized {
                    return;
                }
                state.initialized = true;
                state.first = None;
                std::mem::take(&mut state.waiting)
            };
            element.call_async(move |_| {
                if initialization.lock().unwrap().generation != generation {
                    return;
                }
                for buffer in waiting.into_iter().filter_map(|buffer| buffer.upgrade()) {
                    buffer.append_waiting();
                }
            });
        });

        // SAFETY: The source and the checked element have the types required by the API.
        unsafe {
            let api = api().unwrap();
            (api.gst_media_source_attach)(self.object.as_ptr(), element.as_ptr());
            (api.gst_media_source_get_ready_state)(self.object.as_ptr()) == 1
        }
    }
}

impl MediaSource for GstMediaSource {
    fn add_source_buffer(&self, mime: &str) -> Result<Box<dyn SourceBuffer>, MediaSourceError> {
        if !Self::is_type_supported(mime) {
            return Err(MediaSourceError::NotSupported);
        }
        Ok(Box::new(GstSourceBuffer {
            source: self.clone(),
            buffer: Arc::new(DeferredBuffer {
                source: self.object.clone(),
                state: Mutex::new(BufferState {
                    native: None,
                    mime: mime.into(),
                    mode: AppendMode::Segments,
                    timestamp_offset: 0.0,
                    append_window_start: 0.0,
                    append_window_end: f64::INFINITY,
                    handler: None,
                    waiting_append: None,
                    initialization_segment: Vec::new(),
                    removed: false,
                }),
            }),
        }))
    }

    fn remove_source_buffer(&self, buffer: &dyn SourceBuffer) -> Result<(), MediaSourceError> {
        let buffer = buffer
            .as_any()
            .downcast_ref::<GstSourceBuffer>()
            .ok_or(MediaSourceError::NotFound)?;
        buffer.buffer.remove_from_source()?;

        let next = {
            let mut state = self.initialization.lock().unwrap();
            if state
                .first
                .as_ref()
                .is_some_and(|first| first.ptr_eq(&Arc::downgrade(&buffer.buffer)))
            {
                let next = std::iter::from_fn(|| state.waiting.pop_front()).find_map(|candidate| {
                    candidate
                        .upgrade()
                        .filter(|candidate| candidate.has_waiting_append())
                });
                state.first = next.as_ref().map(Arc::downgrade);
                next
            } else {
                None
            }
        };
        if let Some(next) = next {
            next.append_waiting();
        }
        Ok(())
    }

    fn detach(&self) {
        let waiting = {
            let mut state = self.initialization.lock().unwrap();
            let waiting = std::mem::take(&mut state.waiting);
            *state = Initialization {
                generation: state.generation.wrapping_add(1),
                ..Default::default()
            };
            waiting
        };
        for buffer in waiting.into_iter().filter_map(|buffer| buffer.upgrade()) {
            buffer.state.lock().unwrap().waiting_append.take();
        }

        // SAFETY: The source is a GstMediaSource.
        unsafe { (api().unwrap().gst_media_source_detach)(self.object.as_ptr()) }
    }

    fn duration(&self) -> f64 {
        // SAFETY: The source is a GstMediaSource.
        seconds(unsafe { (api().unwrap().gst_media_source_get_duration)(self.object.as_ptr()) })
    }

    fn set_duration(&self, duration: f64) -> Result<(), MediaSourceError> {
        // SAFETY: The source is a GstMediaSource.
        call(|error| unsafe {
            (api().unwrap().gst_media_source_set_duration)(
                self.object.as_ptr(),
                clock_time(duration),
                error,
            )
        })
        .map(|_| ())
    }

    fn end_of_stream(&self, error: EndOfStreamError) -> Result<(), MediaSourceError> {
        let reason = match error {
            EndOfStreamError::None => 0,
            EndOfStreamError::Network => 1,
            EndOfStreamError::Decode => 2,
        };
        // SAFETY: The source is a GstMediaSource and reason is a valid enum value.
        call(|error| unsafe {
            (api().unwrap().gst_media_source_end_of_stream)(self.object.as_ptr(), reason, error)
        })
        .map(|_| ())
    }

    fn set_live_seekable_range(&self, range: Option<Range<f64>>) -> Result<(), MediaSourceError> {
        // SAFETY: The source is a GstMediaSource.
        call(|error| unsafe {
            let api = api().unwrap();
            match range {
                Some(ref range) => (api.gst_media_source_set_live_seekable_range)(
                    self.object.as_ptr(),
                    clock_time(range.start),
                    clock_time(range.end),
                    error,
                ),
                None => {
                    (api.gst_media_source_clear_live_seekable_range)(self.object.as_ptr(), error)
                },
            }
        })
        .map(|_| ())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn is_initialization_segment(data: &[u8]) -> bool {
    if data.is_empty() {
        return true;
    }
    if data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        return is_webm_initialization(data).unwrap_or(false);
    }
    let mut boxes = data;
    let mut contains_initialization = false;
    while let Some(header) = boxes.get(..8) {
        let size = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        match &header[4..8] {
            b"ftyp" | b"moov" => contains_initialization = true,
            b"free" | b"skip" | b"sidx" => {},
            _ => return false,
        }
        if size < 8 || size > boxes.len() {
            return false;
        }
        boxes = &boxes[size..];
    }
    contains_initialization && boxes.is_empty()
}

// Read an EBML variable-width integer. Element IDs retain the width marker,
// while sizes clear it and allow an all-ones value for an unknown size.
fn ebml_integer(data: &[u8], id: bool) -> Option<(u64, usize)> {
    let first = *data.first()?;
    let width = first.leading_zeros() as usize + 1;
    if width > if id { 4 } else { 8 } {
        return None;
    }
    let bytes = data.get(..width)?;
    let marker = 0x80 >> (width - 1);
    let first = if id { first } else { first & !marker };
    let value = bytes[1..].iter().fold(u64::from(first), |value, byte| {
        (value << 8) | u64::from(*byte)
    });
    Some((value, width))
}

fn ebml_element(data: &[u8]) -> Option<(u64, usize, usize)> {
    let (id, id_width) = ebml_integer(data, true)?;
    let (size, size_width) = ebml_integer(data.get(id_width..)?, false)?;
    Some((id, id_width + size_width, usize::try_from(size).ok()?))
}

fn is_webm_initialization(data: &[u8]) -> Option<bool> {
    let (_, header, size) = ebml_element(data)?;
    let data = data.get(header.checked_add(size)?..)?;
    let (id, header, _) = ebml_element(data)?;
    if id != 0x1853_8067 {
        return Some(false);
    }
    let mut elements = data.get(header..)?;
    let mut has_tracks = false;
    while !elements.is_empty() {
        let (id, header, size) = ebml_element(elements)?;
        if id == 0x1f43_b675 {
            return Some(false);
        }
        has_tracks |= id == 0x1654_ae6b;
        elements = elements.get(header.checked_add(size)?..)?;
    }
    Some(has_tracks)
}

struct GstSourceBuffer {
    source: GstMediaSource,
    buffer: Arc<DeferredBuffer>,
}

type BufferEventHandler = Arc<dyn Fn(SourceBufferEvent) + Send + Sync>;

struct DeferredBuffer {
    source: gstreamer::Object,
    state: Mutex<BufferState>,
}

struct BufferState {
    native: Option<NativeSourceBuffer>,
    mime: String,
    mode: AppendMode,
    timestamp_offset: f64,
    append_window_start: f64,
    append_window_end: f64,
    handler: Option<BufferEventHandler>,
    waiting_append: Option<Vec<u8>>,
    initialization_segment: Vec<u8>,
    removed: bool,
}

impl DeferredBuffer {
    fn append(
        state: &mut BufferState,
        source: &gstreamer::Object,
        data: Vec<u8>,
    ) -> Result<(), MediaSourceError> {
        if state.removed {
            return Err(MediaSourceError::InvalidState);
        }

        if state.native.is_none() {
            let mime =
                CString::new(state.mime.as_str()).map_err(|_| MediaSourceError::NotSupported)?;
            // SAFETY: The source is a GstMediaSource. The call returns an owned reference.
            let buffer = call(|error| unsafe {
                (api().unwrap().gst_media_source_add_source_buffer)(
                    source.as_ptr(),
                    mime.as_ptr(),
                    error,
                )
            })?;
            if buffer.is_null() {
                return Err(MediaSourceError::InvalidState);
            }
            // SAFETY: The non-null pointer owns a full GstSourceBuffer reference.
            let buffer = NativeSourceBuffer(unsafe { from_glib_full(buffer) });
            defer_native_disposal(&buffer.0);
            let configure = || {
                if state.mode != buffer.mode() {
                    buffer.set_mode(state.mode)?;
                }
                if state.timestamp_offset != 0.0 {
                    buffer.set_timestamp_offset(state.timestamp_offset)?;
                }
                if state.append_window_end.is_finite() {
                    buffer.set_append_window_end(state.append_window_end)?;
                }
                if state.append_window_start != 0.0 {
                    buffer.set_append_window_start(state.append_window_start)?;
                }
                Ok(())
            };
            if let Err(error) = configure() {
                let _ = Self::remove_native(source, &buffer);
                return Err(error);
            }
            if let Some(handler) = state.handler.clone() {
                buffer.set_event_handler(Box::new(move |event| handler(event)));
            }
            state.native = Some(buffer);
        }
        let data = if state.initialization_segment.is_empty() {
            data
        } else {
            let mut prefixed_data =
                Vec::with_capacity(state.initialization_segment.len() + data.len());
            prefixed_data.extend_from_slice(&state.initialization_segment);
            prefixed_data.extend(data);
            prefixed_data
        };
        state.native.as_ref().unwrap().append(data)?;
        state.initialization_segment.clear();
        Ok(())
    }

    fn append_waiting(&self) {
        let mut state = self.state.lock().unwrap();
        if let Some(data) = state.waiting_append.take() &&
            Self::append(&mut state, &self.source, data).is_err()
        {
            let handler = state.handler.clone();
            drop(state);
            if let Some(handler) = handler {
                handler(SourceBufferEvent::UpdateStart);
                handler(SourceBufferEvent::Error);
                handler(SourceBufferEvent::UpdateEnd);
            }
        }
    }

    fn has_waiting_append(&self) -> bool {
        self.state.lock().unwrap().waiting_append.is_some()
    }

    fn remove_from_source(&self) -> Result<(), MediaSourceError> {
        let mut state = self.state.lock().unwrap();
        if let Some(buffer) = &state.native {
            Self::remove_native(&self.source, buffer)?;
        }
        state.native = None;
        state.waiting_append = None;
        state.initialization_segment.clear();
        state.removed = true;
        Ok(())
    }

    fn remove_native(
        source: &gstreamer::Object,
        buffer: &NativeSourceBuffer,
    ) -> Result<(), MediaSourceError> {
        // SAFETY: Both objects have the types required by the MSE API.
        call(|error| unsafe {
            (api().unwrap().gst_media_source_remove_source_buffer)(
                source.as_ptr(),
                buffer.0.as_ptr(),
                error,
            )
        })
        .map(|_| ())
    }
}

impl SourceBuffer for GstSourceBuffer {
    fn set_event_handler(&self, handler: Box<dyn Fn(SourceBufferEvent) + Send + Sync>) {
        self.buffer.state.lock().unwrap().handler = Some(handler.into());
    }

    fn buffered(&self) -> Result<Vec<Range<f64>>, MediaSourceError> {
        let state = self.buffer.state.lock().unwrap();
        state
            .native
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), SourceBuffer::buffered)
    }

    fn append(&self, data: Vec<u8>) -> Result<AppendResult, MediaSourceError> {
        let mut initialization = self.source.initialization.lock().unwrap();
        let mut buffer_state = self.buffer.state.lock().unwrap();
        if buffer_state.removed || buffer_state.waiting_append.is_some() {
            return Err(MediaSourceError::InvalidState);
        }

        if buffer_state
            .initialization_segment
            .len()
            .saturating_add(data.len()) >
            16 * 1024 * 1024
        {
            return Err(MediaSourceError::QuotaExceeded);
        }
        if buffer_state.native.is_none() && is_initialization_segment(&data) {
            // The demuxer only exposes MP4/WebM tracks when a media fragment
            // arrives. Accept a standalone initialization segment without
            // blocking the site's subsequent append on that notification.
            buffer_state.initialization_segment.extend(data);
            return Ok(AppendResult::StagedInitialization);
        }

        // GstMseSrc checks every native buffer when the first initialization
        // segment arrives. GStreamer 1.28 can retain its source lock if any
        // other buffer is still uninitialized. Defer creating the other
        // native buffers until the source has metadata.
        let this = Arc::downgrade(&self.buffer);
        if !initialization.initialized &&
            let Some(first) = &initialization.first &&
            !first.ptr_eq(&this)
        {
            buffer_state.waiting_append = Some(data);
            initialization.waiting.push_back(this);
            return Ok(AppendResult::Pending);
        }
        if !initialization.initialized {
            initialization.first = Some(this);
        }
        drop(initialization);
        DeferredBuffer::append(&mut buffer_state, &self.buffer.source, data)?;
        Ok(AppendResult::Pending)
    }

    fn remove(&self, range: Range<f64>) -> Result<(), MediaSourceError> {
        let state = self.buffer.state.lock().unwrap();
        if let Some(buffer) = &state.native {
            buffer.remove(range)?;
        }
        Ok(())
    }

    fn abort(&self) -> Result<(), MediaSourceError> {
        let mut state = self.buffer.state.lock().unwrap();
        state.waiting_append = None;
        if let Some(buffer) = &state.native {
            buffer.abort()?;
        }
        Ok(())
    }

    fn change_type(&self, mime: &str) -> Result<(), MediaSourceError> {
        if !GstMediaSource::is_type_supported(mime) {
            return Err(MediaSourceError::NotSupported);
        }
        let mut state = self.buffer.state.lock().unwrap();
        if let Some(buffer) = &state.native {
            buffer.change_type(mime)?;
        }
        state.mime = mime.into();
        Ok(())
    }

    fn mode(&self) -> AppendMode {
        let state = self.buffer.state.lock().unwrap();
        state.native.as_ref().map_or(state.mode, SourceBuffer::mode)
    }

    fn set_mode(&self, mode: AppendMode) -> Result<(), MediaSourceError> {
        let mut state = self.buffer.state.lock().unwrap();
        if let Some(buffer) = &state.native {
            buffer.set_mode(mode)?;
        }
        state.mode = mode;
        Ok(())
    }

    fn timestamp_offset(&self) -> f64 {
        let state = self.buffer.state.lock().unwrap();
        state
            .native
            .as_ref()
            .map_or(state.timestamp_offset, SourceBuffer::timestamp_offset)
    }

    fn set_timestamp_offset(&self, seconds: f64) -> Result<(), MediaSourceError> {
        let mut state = self.buffer.state.lock().unwrap();
        if let Some(buffer) = &state.native {
            buffer.set_timestamp_offset(seconds)?;
        }
        state.timestamp_offset = seconds;
        Ok(())
    }

    fn append_window_start(&self) -> f64 {
        let state = self.buffer.state.lock().unwrap();
        state
            .native
            .as_ref()
            .map_or(state.append_window_start, SourceBuffer::append_window_start)
    }

    fn set_append_window_start(&self, seconds: f64) -> Result<(), MediaSourceError> {
        let mut state = self.buffer.state.lock().unwrap();
        if let Some(buffer) = &state.native &&
            buffer.append_window_start() != seconds
        {
            buffer.set_append_window_start(seconds)?;
        }
        state.append_window_start = seconds;
        Ok(())
    }

    fn append_window_end(&self) -> f64 {
        let state = self.buffer.state.lock().unwrap();
        state
            .native
            .as_ref()
            .map_or(state.append_window_end, SourceBuffer::append_window_end)
    }

    fn set_append_window_end(&self, seconds: f64) -> Result<(), MediaSourceError> {
        let mut state = self.buffer.state.lock().unwrap();
        if let Some(buffer) = &state.native &&
            buffer.append_window_end() != seconds
        {
            buffer.set_append_window_end(seconds)?;
        }
        state.append_window_end = seconds;
        Ok(())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

struct NativeSourceBuffer(gstreamer::Object);

#[repr(C)]
struct BufferedRange {
    start: u64,
    end: u64,
}

impl SourceBuffer for NativeSourceBuffer {
    fn set_event_handler(&self, handler: Box<dyn Fn(SourceBufferEvent) + Send + Sync>) {
        let handler = Arc::new(handler);
        for (signal, event) in [
            ("on-update-start", SourceBufferEvent::UpdateStart),
            ("on-update", SourceBufferEvent::Update),
            ("on-error", SourceBufferEvent::Error),
            ("on-abort", SourceBufferEvent::Abort),
            ("on-update-end", SourceBufferEvent::UpdateEnd),
        ] {
            let handler = handler.clone();
            self.0.connect(signal, false, move |_| {
                handler(event);
                None
            });
        }
    }

    fn buffered(&self) -> Result<Vec<Range<f64>>, MediaSourceError> {
        // SAFETY: The MSE API returns an owned GArray of GstMediaSourceRange values.
        unsafe {
            let array = call(|error| {
                (api().unwrap().gst_source_buffer_get_buffered)(self.0.as_ptr(), error)
            })?;
            if array.is_null() {
                return Ok(Vec::new());
            }
            let len = (*array).len as usize;
            let ranges = if len == 0 {
                Vec::new()
            } else {
                slice::from_raw_parts((*array).data.cast::<BufferedRange>(), len)
                    .iter()
                    .map(|range| seconds(range.start)..seconds(range.end))
                    .collect()
            };
            glib::ffi::g_array_unref(array);
            Ok(ranges)
        }
    }

    fn append(&self, data: Vec<u8>) -> Result<AppendResult, MediaSourceError> {
        // SAFETY: The function consumes a full reference to the input GstBuffer.
        call(|error| unsafe {
            (api().unwrap().gst_source_buffer_append_buffer)(
                self.0.as_ptr(),
                gstreamer::Buffer::from_mut_slice(data).into_glib_ptr(),
                error,
            )
        })
        .map(|_| AppendResult::Pending)
    }

    fn remove(&self, range: Range<f64>) -> Result<(), MediaSourceError> {
        // SAFETY: The buffer is a NativeSourceBuffer.
        call(|error| unsafe {
            (api().unwrap().gst_source_buffer_remove)(
                self.0.as_ptr(),
                clock_time(range.start),
                clock_time(range.end),
                error,
            )
        })
        .map(|_| ())
    }

    fn abort(&self) -> Result<(), MediaSourceError> {
        // SAFETY: The buffer is a NativeSourceBuffer.
        call(|error| unsafe { (api().unwrap().gst_source_buffer_abort)(self.0.as_ptr(), error) })
            .map(|_| ())
    }

    fn change_type(&self, mime: &str) -> Result<(), MediaSourceError> {
        let mime = CString::new(mime).map_err(|_| MediaSourceError::NotSupported)?;
        // SAFETY: The buffer and MIME string are valid for the duration of the call.
        call(|error| unsafe {
            (api().unwrap().gst_source_buffer_change_content_type)(
                self.0.as_ptr(),
                mime.as_ptr(),
                error,
            )
        })
        .map(|_| ())
    }

    fn mode(&self) -> AppendMode {
        // SAFETY: The buffer is a NativeSourceBuffer.
        match unsafe { (api().unwrap().gst_source_buffer_get_append_mode)(self.0.as_ptr()) } {
            1 => AppendMode::Sequence,
            _ => AppendMode::Segments,
        }
    }

    fn set_mode(&self, mode: AppendMode) -> Result<(), MediaSourceError> {
        let mode = match mode {
            AppendMode::Segments => 0,
            AppendMode::Sequence => 1,
        };
        // SAFETY: The buffer is a NativeSourceBuffer and mode is a valid enum value.
        call(|error| unsafe {
            (api().unwrap().gst_source_buffer_set_append_mode)(self.0.as_ptr(), mode, error)
        })
        .map(|_| ())
    }

    fn timestamp_offset(&self) -> f64 {
        // SAFETY: The buffer is a NativeSourceBuffer.
        let nanoseconds =
            unsafe { (api().unwrap().gst_source_buffer_get_timestamp_offset)(self.0.as_ptr()) };
        nanoseconds as f64 / 1_000_000_000.
    }

    fn set_timestamp_offset(&self, seconds: f64) -> Result<(), MediaSourceError> {
        // SAFETY: The buffer is a NativeSourceBuffer; the ABI represents negative offsets as signed nanoseconds.
        call(|error| unsafe {
            let offset = (seconds * 1_000_000_000.) as i64;
            (api().unwrap().gst_source_buffer_set_timestamp_offset)(self.0.as_ptr(), offset, error)
        })
        .map(|_| ())
    }

    fn append_window_start(&self) -> f64 {
        // SAFETY: The buffer is a NativeSourceBuffer.
        seconds(unsafe {
            (api().unwrap().gst_source_buffer_get_append_window_start)(self.0.as_ptr())
        })
    }

    fn set_append_window_start(&self, seconds: f64) -> Result<(), MediaSourceError> {
        // SAFETY: The buffer is a NativeSourceBuffer.
        call(|error| unsafe {
            (api().unwrap().gst_source_buffer_set_append_window_start)(
                self.0.as_ptr(),
                clock_time(seconds),
                error,
            )
        })
        .map(|_| ())
    }

    fn append_window_end(&self) -> f64 {
        // SAFETY: The buffer is a NativeSourceBuffer.
        seconds(unsafe {
            (api().unwrap().gst_source_buffer_get_append_window_end)(self.0.as_ptr())
        })
    }

    fn set_append_window_end(&self, seconds: f64) -> Result<(), MediaSourceError> {
        // SAFETY: The buffer is a NativeSourceBuffer.
        call(|error| unsafe {
            (api().unwrap().gst_source_buffer_set_append_window_end)(
                self.0.as_ptr(),
                clock_time(seconds),
                error,
            )
        })
        .map(|_| ())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
