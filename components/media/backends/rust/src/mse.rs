/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Minimal MediaSource Extensions support for the streaming player:
//! source buffers accumulate appended bytes in an `AppendingBuffer`, and
//! the player's decode thread incrementally decodes them as appends
//! arrive. There is no segment-level timestamp mapping beyond
//! `timestampOffset` applied at chunk level, no removal of subranges
//! (only whole-buffer clear), and `buffered()` is reported from the
//! last decoded duration per buffer.

use std::any::Any;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use servo_media_player::mse::{
    AppendMode, AppendResult, EndOfStreamError, MediaSource, MediaSourceError, SourceBuffer,
    SourceBufferEvent,
};

pub(crate) struct SourceBufferState {
    pub buffer: Arc<crate::decode::AppendingBuffer>,
    pub mime: String,
    pub duration: f64,
    pub mode: AppendMode,
    pub timestamp_offset: f64,
    pub append_window_start: f64,
    pub append_window_end: f64,
    pub handler: Option<Box<dyn Fn(SourceBufferEvent) + Send + Sync>>,
}

struct SourceInner {
    buffers: Mutex<Vec<Arc<Mutex<SourceBufferState>>>>,
    duration: Mutex<f64>,
    detached: AtomicBool,
    ended: Mutex<Option<EndOfStreamError>>,
    on_append: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

#[derive(Clone)]
pub struct RustMediaSource {
    inner: Arc<SourceInner>,
}

pub struct RustSourceBuffer {
    state: Arc<Mutex<SourceBufferState>>,
    source: Arc<SourceInner>,
}

impl RustSourceBuffer {
    fn fire_async(&self, events: Vec<SourceBufferEvent>) {
        // Handlers queue script tasks, so firing from a fresh thread
        // mirrors the GStreamer backend's bus-driven events and avoids
        // re-entering script code from inside append().
        let state = self.state.clone();
        thread::spawn(move || {
            for event in events {
                let st = state.lock().unwrap();
                if let Some(h) = &st.handler {
                    h(event);
                }
            }
        });
    }
}

impl SourceBuffer for RustSourceBuffer {
    fn set_event_handler(&self, handler: Box<dyn Fn(SourceBufferEvent) + Send + Sync>) {
        self.state.lock().unwrap().handler = Some(handler);
    }

    fn buffered(&self) -> Result<Vec<Range<f64>>, MediaSourceError> {
        if self.source.detached.load(Ordering::SeqCst) {
            return Err(MediaSourceError::InvalidState);
        }
        let st = self.state.lock().unwrap();
        Ok(if st.duration > 0.0 {
            vec![0.0..st.duration]
        } else {
            Vec::new()
        })
    }

    fn append(&self, data: Vec<u8>) -> Result<AppendResult, MediaSourceError> {
        if self.source.detached.load(Ordering::SeqCst) {
            return Err(MediaSourceError::InvalidState);
        }
        self.state.lock().unwrap().buffer.push(&data);
        self.fire_async(vec![
            SourceBufferEvent::UpdateStart,
            SourceBufferEvent::Update,
            SourceBufferEvent::UpdateEnd,
        ]);
        if let Some(hook) = self.source.on_append.lock().unwrap().as_ref() {
            hook();
        }
        Ok(AppendResult::Pending)
    }

    fn remove(&self, range: Range<f64>) -> Result<(), MediaSourceError> {
        // Whole-buffer removal only in this first cut: a removal covering
        // the full buffered range clears the accumulated data.
        let mut st = self.state.lock().unwrap();
        if range.start <= 0.0 && range.end >= st.duration {
            st.buffer.clear();
            st.duration = 0.0;
        }
        Ok(())
    }

    fn abort(&self) -> Result<(), MediaSourceError> {
        self.state.lock().unwrap().buffer.clear();
        Ok(())
    }

    fn change_type(&self, mime: &str) -> Result<(), MediaSourceError> {
        self.state.lock().unwrap().mime = mime.to_string();
        Ok(())
    }

    fn mode(&self) -> AppendMode {
        self.state.lock().unwrap().mode
    }

    fn set_mode(&self, mode: AppendMode) -> Result<(), MediaSourceError> {
        self.state.lock().unwrap().mode = mode;
        Ok(())
    }

    fn timestamp_offset(&self) -> f64 {
        self.state.lock().unwrap().timestamp_offset
    }

    fn set_timestamp_offset(&self, offset: f64) -> Result<(), MediaSourceError> {
        self.state.lock().unwrap().timestamp_offset = offset;
        Ok(())
    }

    fn append_window_start(&self) -> f64 {
        self.state.lock().unwrap().append_window_start
    }

    fn set_append_window_start(&self, start: f64) -> Result<(), MediaSourceError> {
        self.state.lock().unwrap().append_window_start = start;
        Ok(())
    }

    fn append_window_end(&self) -> f64 {
        self.state.lock().unwrap().append_window_end
    }

    fn set_append_window_end(&self, end: f64) -> Result<(), MediaSourceError> {
        self.state.lock().unwrap().append_window_end = end;
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl RustMediaSource {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(SourceInner {
                buffers: Mutex::new(Vec::new()),
                duration: Mutex::new(f64::NAN),
                detached: AtomicBool::new(false),
                ended: Mutex::new(None),
                on_append: Mutex::new(None),
            }),
        }
    }

    pub fn set_on_append(&self, hook: Box<dyn Fn() + Send + Sync>) {
        *self.inner.on_append.lock().unwrap() = Some(hook);
    }

    /// Snapshot of (mime, bytes) for every buffer with data.
    pub fn buffer_data(&self) -> Vec<(String, Vec<u8>)> {
        self.inner
            .buffers
            .lock()
            .unwrap()
            .iter()
            .map(|b| {
                let st = b.lock().unwrap();
                (st.mime.clone(), st.buffer.snapshot().0)
            })
            .filter(|(_, data)| !data.is_empty())
            .collect()
    }

    /// The state of the source buffer at `index`, if any.
    pub fn buffer_state(&self, index: usize) -> Option<Arc<Mutex<SourceBufferState>>> {
        self.inner.buffers.lock().unwrap().get(index).cloned()
    }

    pub fn buffer_count(&self) -> usize {
        self.inner.buffers.lock().unwrap().len()
    }

    pub fn is_ended(&self) -> bool {
        self.inner.ended.lock().unwrap().is_some()
    }

    pub fn buffer_states(&self) -> Vec<Arc<Mutex<SourceBufferState>>> {
        self.inner.buffers.lock().unwrap().clone()
    }
}

impl MediaSource for RustMediaSource {
    fn add_source_buffer(&self, mime: &str) -> Result<Box<dyn SourceBuffer>, MediaSourceError> {
        if self.inner.detached.load(Ordering::SeqCst) {
            return Err(MediaSourceError::InvalidState);
        }
        if !(mime.contains("mp4") || mime.contains("webm")) {
            return Err(MediaSourceError::Type);
        }
        let state = Arc::new(Mutex::new(SourceBufferState {
            buffer: Arc::new(crate::decode::AppendingBuffer::new()),
            mime: mime.to_string(),
            duration: 0.0,
            mode: AppendMode::Segments,
            timestamp_offset: 0.0,
            append_window_start: 0.0,
            append_window_end: f64::INFINITY,
            handler: None,
        }));
        self.inner.buffers.lock().unwrap().push(state.clone());
        Ok(Box::new(RustSourceBuffer {
            state,
            source: self.inner.clone(),
        }))
    }

    fn remove_source_buffer(&self, buffer: &dyn SourceBuffer) -> Result<(), MediaSourceError> {
        let Some(target) = buffer.as_any().downcast_ref::<RustSourceBuffer>() else {
            return Err(MediaSourceError::NotFound);
        };
        let target_state = target.state.clone();
        self.inner
            .buffers
            .lock()
            .unwrap()
            .retain(|b| !Arc::ptr_eq(b, &target_state));
        Ok(())
    }

    fn detach(&self) {
        self.inner.detached.store(true, Ordering::SeqCst);
    }

    fn duration(&self) -> f64 {
        *self.inner.duration.lock().unwrap()
    }

    fn set_duration(&self, duration: f64) -> Result<(), MediaSourceError> {
        *self.inner.duration.lock().unwrap() = duration;
        Ok(())
    }

    fn end_of_stream(&self, error: EndOfStreamError) -> Result<(), MediaSourceError> {
        *self.inner.ended.lock().unwrap() = Some(error);
        for b in self.inner.buffers.lock().unwrap().iter() {
            b.lock().unwrap().buffer.set_eos();
        }
        if let Some(hook) = self.inner.on_append.lock().unwrap().as_ref() {
            hook();
        }
        Ok(())
    }

    fn set_live_seekable_range(&self, _range: Option<Range<f64>>) -> Result<(), MediaSourceError> {
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
