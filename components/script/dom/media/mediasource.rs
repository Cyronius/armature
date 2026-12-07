/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::ops::Range;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::codegen::GenericBindings::MediaSourceBinding::{
    EndOfStreamError, MediaSourceMethods, ReadyState,
};
use script_bindings::inheritance::Castable;
use script_bindings::interfaces::MediaSourceHelpers;
use script_bindings::reflector::reflect_dom_object_with_proto;
use servo_media::ServoMedia;
use servo_media::player::mse::{self, MediaSourceError};
use stylo_atoms::Atom;

use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::event::eventtarget::EventTarget;
use crate::dom::media::sourcebuffer::SourceBuffer;
use crate::dom::media::sourcebufferlist::SourceBufferList;
use crate::dom::timeranges::TimeRangesContainer;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct MediaSource {
    eventtarget: EventTarget,
    buffers: Dom<SourceBufferList>,
    active_buffers: Dom<SourceBufferList>,
    ready_state: Cell<ReadyState>,
    duration_set: Cell<bool>,
    #[no_trace]
    live_seekable_range: RefCell<Option<Range<f64>>>,
    #[ignore_malloc_size_of = "Native media buffers"]
    #[no_trace]
    backend: Box<dyn mse::MediaSource>,
}

impl MediaSource {
    pub(crate) fn backend(&self) -> &dyn mse::MediaSource {
        &*self.backend
    }

    pub(crate) fn is_open(&self) -> bool {
        self.ready_state.get() == ReadyState::Open
    }

    pub(crate) fn duration(&self) -> f64 {
        self.Duration()
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.ready_state.get() == ReadyState::Closed
    }

    pub(crate) fn open(&self) {
        if self.ready_state.replace(ReadyState::Open) != ReadyState::Open {
            self.queue_event(Atom::from("sourceopen"));
        }
    }

    pub(crate) fn close(&self) {
        if self.ready_state.replace(ReadyState::Closed) == ReadyState::Closed {
            return;
        }
        self.backend.detach();
        for buffer in self.buffers.buffers().iter() {
            buffer.abort_update();
        }
        self.active_buffers.clear();
        self.buffers.clear();
        self.duration_set.set(false);
        self.live_seekable_range.borrow_mut().take();
        self.queue_event(Atom::from("sourceclose"));
    }

    pub(crate) fn backend_error(&self) {
        if self.ready_state.replace(ReadyState::Ended) == ReadyState::Open {
            self.queue_event(Atom::from("sourceended"));
        }
    }

    pub(crate) fn contains(&self, buffer: &SourceBuffer) -> bool {
        self.buffers.contains(buffer)
    }

    pub(crate) fn activate(&self, buffer: &SourceBuffer) {
        if self.active_buffers.contains(buffer) {
            return;
        }
        let buffers = self.buffers.buffers();
        let Some(index) = buffers
            .iter()
            .position(|item| std::ptr::eq(&**item, buffer))
        else {
            return;
        };
        let insertion_index = buffers[..index]
            .iter()
            .filter(|item| self.active_buffers.contains(item))
            .count();
        self.active_buffers.insert(insertion_index, buffer);
    }

    pub(crate) fn buffered(&self) -> TimeRangesContainer {
        let mut buffered = TimeRangesContainer::default();
        for range in self.buffered_ranges() {
            let _ = buffered.add(range.start, range.end);
        }
        buffered
    }

    fn buffered_ranges(&self) -> Vec<Range<f64>> {
        let active = self.active_buffers.buffers();
        let mut track_ranges: Vec<_> = active
            .iter()
            .map(|buffer| buffer.buffered_ranges())
            .collect();
        let highest_end = track_ranges
            .iter()
            .filter_map(|ranges| ranges.last())
            .map(|range| range.end)
            .fold(0.0, f64::max);
        let mut intersection = vec![0.0..highest_end];
        for ranges in &mut track_ranges {
            if self.ready_state.get() == ReadyState::Ended &&
                let Some(last) = ranges.last_mut()
            {
                last.end = highest_end;
            }
            let mut next = Vec::new();
            for left in &intersection {
                for right in &*ranges {
                    let start = left.start.max(right.start);
                    let end = left.end.min(right.end);
                    if start < end {
                        next.push(start..end);
                    }
                }
            }
            intersection = next;
        }
        if active.is_empty() {
            return Vec::new();
        }
        intersection
    }

    pub(crate) fn seekable(&self) -> TimeRangesContainer {
        let mut seekable = TimeRangesContainer::default();
        let duration = self.Duration();
        if duration.is_nan() {
            return seekable;
        }
        if duration.is_finite() {
            let _ = seekable.add(0.0, duration);
            return seekable;
        }
        let buffered = self.buffered_ranges();
        if let Some(live) = self.live_seekable_range.borrow().as_ref() {
            let start = buffered
                .first()
                .map_or(live.start, |range| live.start.min(range.start));
            let end = buffered
                .last()
                .map_or(live.end, |range| live.end.max(range.end));
            let _ = seekable.add(start, end);
        } else if let Some(last) = buffered.last() {
            let _ = seekable.add(0.0, last.end);
        }
        seekable
    }

    fn queue_event(&self, name: Atom) {
        self.global()
            .task_manager()
            .media_element_task_source()
            .queue_simple_event(self.upcast(), name);
    }

    fn ensure_open_and_idle(&self) -> Fallible<()> {
        if self.ready_state.get() != ReadyState::Open ||
            self.buffers
                .buffers()
                .iter()
                .any(|buffer| buffer.updating())
        {
            return Err(Error::InvalidState(Some(
                "The media source must be open and idle.".into(),
            )));
        }
        Ok(())
    }
}

pub(crate) fn dom_error(error: MediaSourceError) -> Error {
    match error {
        MediaSourceError::InvalidState => Error::InvalidState(Some(
            "The media source is in an invalid state for this operation.".into(),
        )),
        MediaSourceError::Type => {
            Error::Type(c"The media source rejected the argument.".to_owned())
        },
        MediaSourceError::NotSupported => {
            Error::NotSupported(Some("This media source type is unsupported.".into()))
        },
        MediaSourceError::NotFound => Error::NotFound(Some(
            "The buffer does not belong to this media source.".into(),
        )),
        MediaSourceError::QuotaExceeded => Error::QuotaExceeded {
            quota: None,
            requested: None,
        },
    }
}

impl MediaSourceMethods<crate::DomTypeHolder> for MediaSource {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
    ) -> Fallible<DomRoot<Self>> {
        let backend = ServoMedia::get().create_media_source().ok_or_else(|| {
            Error::NotSupported(Some(
                "The media backend does not provide Media Source Extensions.".into(),
            ))
        })?;
        let buffers = SourceBufferList::new(cx, window);
        let active_buffers = SourceBufferList::new(cx, window);
        Ok(reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                eventtarget: EventTarget::new_inherited(),
                buffers: Dom::from_ref(&buffers),
                active_buffers: Dom::from_ref(&active_buffers),
                ready_state: Cell::new(ReadyState::Closed),
                duration_set: Cell::new(false),
                live_seekable_range: Default::default(),
                backend,
            }),
            window,
            proto,
        ))
    }

    fn SourceBuffers(&self) -> DomRoot<SourceBufferList> {
        DomRoot::from_ref(&self.buffers)
    }

    fn ActiveSourceBuffers(&self) -> DomRoot<SourceBufferList> {
        DomRoot::from_ref(&self.active_buffers)
    }

    fn ReadyState(&self) -> ReadyState {
        self.ready_state.get()
    }

    fn Duration(&self) -> f64 {
        if self.is_closed() {
            return f64::NAN;
        }
        let duration = self.backend.duration();
        if duration.is_infinite() && !self.duration_set.get() {
            return f64::NAN;
        }
        duration
    }

    fn SetDuration(&self, duration: f64) -> Fallible<()> {
        if duration.is_nan() || duration < 0.0 {
            return Err(Error::Type(
                c"Media duration must be non-negative.".to_owned(),
            ));
        }
        self.ensure_open_and_idle()?;
        self.backend.set_duration(duration).map_err(dom_error)?;
        self.duration_set.set(true);
        Ok(())
    }

    fn AddSourceBuffer(
        &self,
        cx: &mut JSContext,
        type_: DOMString,
    ) -> Fallible<DomRoot<SourceBuffer>> {
        let mime = type_.str();
        if mime.is_empty() {
            return Err(Error::Type(c"The media type is empty.".to_owned()));
        }
        if !ServoMedia::get().supports_media_source_type(&mime) {
            return Err(Error::NotSupported(Some(
                "This media source type is unsupported.".into(),
            )));
        }
        if self.ready_state.get() != ReadyState::Open {
            return Err(Error::InvalidState(Some(
                "The media source is not open.".into(),
            )));
        }
        let backend = self.backend.add_source_buffer(&mime).map_err(dom_error)?;
        let buffer = SourceBuffer::new(cx, self, backend);
        let index = self.buffers.buffers().len();
        self.buffers.insert(index, &buffer);
        Ok(buffer)
    }

    fn RemoveSourceBuffer(&self, buffer: &SourceBuffer) -> Fallible<()> {
        if !self.contains(buffer) {
            return Err(Error::NotFound(Some(
                "The buffer does not belong to this media source.".into(),
            )));
        }
        self.backend
            .remove_source_buffer(buffer.backend())
            .map_err(dom_error)?;
        buffer.abort_update();
        self.active_buffers.remove(buffer);
        self.buffers.remove(buffer);
        Ok(())
    }

    fn EndOfStream(&self, error: Option<EndOfStreamError>) -> Fallible<()> {
        self.ensure_open_and_idle()?;
        let error = match error {
            Some(EndOfStreamError::Network) => mse::EndOfStreamError::Network,
            Some(EndOfStreamError::Decode) => mse::EndOfStreamError::Decode,
            None => mse::EndOfStreamError::None,
        };
        self.backend.end_of_stream(error).map_err(dom_error)?;
        self.ready_state.set(ReadyState::Ended);
        self.queue_event(Atom::from("sourceended"));
        Ok(())
    }

    fn SetLiveSeekableRange(&self, start: Finite<f64>, end: Finite<f64>) -> Fallible<()> {
        if self.ready_state.get() != ReadyState::Open {
            return Err(Error::InvalidState(Some(
                "The media source is not open.".into(),
            )));
        }
        if *start < 0.0 || *end < *start {
            return Err(Error::Type(c"Invalid live seekable range.".to_owned()));
        }
        let range = *start..*end;
        self.backend
            .set_live_seekable_range(Some(range.clone()))
            .map_err(dom_error)?;
        *self.live_seekable_range.borrow_mut() = Some(range);
        Ok(())
    }

    fn ClearLiveSeekableRange(&self) -> Fallible<()> {
        if self.ready_state.get() != ReadyState::Open {
            return Err(Error::InvalidState(Some(
                "The media source is not open.".into(),
            )));
        }
        self.backend
            .set_live_seekable_range(None)
            .map_err(dom_error)?;
        self.live_seekable_range.borrow_mut().take();
        Ok(())
    }

    fn IsTypeSupported(_window: &Window, type_: DOMString) -> bool {
        ServoMedia::get().supports_media_source_type(&type_.str())
    }

    event_handler!(sourceopen, GetOnsourceopen, SetOnsourceopen);
    event_handler!(sourceended, GetOnsourceended, SetOnsourceended);
    event_handler!(sourceclose, GetOnsourceclose, SetOnsourceclose);
}

impl MediaSourceHelpers for MediaSource {
    fn is_available(_cx: &mut JSContext, _global: HandleObject) -> bool {
        ServoMedia::get().supports_media_source()
    }
}
