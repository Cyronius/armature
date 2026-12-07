/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::codegen::GenericBindings::SourceBufferBinding::{
    AppendMode, SourceBufferMethods,
};
use script_bindings::inheritance::Castable;
use script_bindings::reflector::reflect_dom_object;
use servo_media::player::mse::{self, AppendResult, MediaSourceError, SourceBufferEvent};
use stylo_atoms::Atom;

use crate::dom::bindings::buffer_source::get_buffer_source_copy;
use crate::dom::bindings::codegen::UnionTypes::ArrayBufferViewOrArrayBuffer;
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::event::eventtarget::EventTarget;
use crate::dom::media::mediasource::{MediaSource, dom_error};
use crate::dom::timeranges::{TimeRanges, TimeRangesContainer};

struct PendingAppend {
    buffer: Trusted<SourceBuffer>,
    generation: u64,
    result: SourceBufferEvent,
    started: bool,
}

#[dom_struct]
pub(crate) struct SourceBuffer {
    eventtarget: EventTarget,
    source: Dom<MediaSource>,
    updating: Cell<bool>,
    generation: Cell<u64>,
    #[ignore_malloc_size_of = "Native media buffers"]
    #[no_trace]
    backend: Box<dyn mse::SourceBuffer>,
    #[ignore_malloc_size_of = "Bookkeeping for the native callback"]
    #[no_trace]
    pending_append: Arc<Mutex<Option<PendingAppend>>>,
}

impl SourceBuffer {
    pub(crate) fn new(
        cx: &mut JSContext,
        source: &MediaSource,
        backend: Box<dyn mse::SourceBuffer>,
    ) -> DomRoot<Self> {
        let global = source.global();
        let task_source = Mutex::new(
            global
                .task_manager()
                .media_element_task_source()
                .to_sendable(),
        );
        let pending_append = Arc::new(Mutex::new(None::<PendingAppend>));
        let weak_pending = Arc::downgrade(&pending_append);
        backend.set_event_handler(Box::new(move |event| {
            let Some(pending) = weak_pending.upgrade() else {
                return;
            };
            let mut pending = pending.lock().unwrap();
            let Some(append) = pending.as_mut() else {
                return;
            };
            if matches!(event, SourceBufferEvent::UpdateStart) {
                append.started = true;
                return;
            }
            if !append.started {
                return;
            }
            if !matches!(event, SourceBufferEvent::UpdateEnd) {
                append.result = event;
                return;
            }
            if let Some(append) = pending.take() {
                task_source
                    .lock()
                    .unwrap()
                    .queue(task!(complete_source_buffer_append: move |cx| {
                        let buffer = append.buffer.root();
                        if matches!(append.result, SourceBufferEvent::Update) &&
                            buffer.generation.get() == append.generation
                        {
                            buffer.source.activate(&buffer);
                        }
                        buffer.finish_update(cx, append.generation, append.result);
                    }));
            }
        }));

        reflect_dom_object(
            cx,
            Box::new(Self {
                eventtarget: EventTarget::new_inherited(),
                source: Dom::from_ref(source),
                updating: Cell::new(false),
                generation: Cell::new(0),
                backend,
                pending_append,
            }),
            &*global,
        )
    }

    pub(crate) fn updating(&self) -> bool {
        self.updating.get()
    }

    pub(crate) fn backend(&self) -> &dyn mse::SourceBuffer {
        &*self.backend
    }

    pub(crate) fn buffered_ranges(&self) -> Vec<Range<f64>> {
        self.backend.buffered().unwrap_or_default()
    }

    pub(crate) fn abort_update(&self) {
        self.pending_append.lock().unwrap().take();
        self.generation.set(self.generation.get().wrapping_add(1));
        if self.updating.replace(false) {
            let global = self.global();
            let task_manager = global.task_manager();
            let tasks = task_manager.media_element_task_source();
            tasks.queue_simple_event(self.upcast(), atom!("abort"));
            tasks.queue_simple_event(self.upcast(), Atom::from("updateend"));
        }
    }

    fn start_update(&self) -> u64 {
        self.updating.set(true);
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        self.global()
            .task_manager()
            .media_element_task_source()
            .queue_simple_event(self.upcast(), Atom::from("updatestart"));
        generation
    }

    fn finish_update(&self, cx: &mut JSContext, generation: u64, event: SourceBufferEvent) {
        if self.generation.get() != generation || !self.updating.replace(false) {
            return;
        }
        let name = match event {
            SourceBufferEvent::Error => {
                self.source.backend_error();
                atom!("error")
            },
            SourceBufferEvent::Abort => atom!("abort"),
            _ => Atom::from("update"),
        };
        let target = self.upcast::<EventTarget>();
        target.fire_event(cx, name);
        target.fire_event(cx, Atom::from("updateend"));
    }

    fn queue_update_completion(&self, generation: u64) {
        let buffer = Trusted::new(self);
        self.global()
            .task_manager()
            .media_element_task_source()
            .queue(task!(
                remove_source_buffer_range: move |cx| {
                    buffer.root().finish_update(cx, generation, SourceBufferEvent::Update);
                }
            ));
    }

    fn ensure_attached(&self) -> Fallible<()> {
        if !self.source.contains(self) {
            return Err(Error::InvalidState(Some(
                "This source buffer was removed.".into(),
            )));
        }
        Ok(())
    }

    fn ensure_idle(&self) -> Fallible<()> {
        self.ensure_attached()?;
        if self.updating() {
            return Err(Error::InvalidState(Some(
                "This source buffer is updating.".into(),
            )));
        }
        Ok(())
    }
}

impl SourceBufferMethods<crate::DomTypeHolder> for SourceBuffer {
    fn Mode(&self) -> AppendMode {
        match self.backend.mode() {
            mse::AppendMode::Segments => AppendMode::Segments,
            mse::AppendMode::Sequence => AppendMode::Sequence,
        }
    }

    fn SetMode(&self, mode: AppendMode) -> Fallible<()> {
        self.ensure_idle()?;
        let mode = match mode {
            AppendMode::Segments => mse::AppendMode::Segments,
            AppendMode::Sequence => mse::AppendMode::Sequence,
        };
        self.backend.set_mode(mode).map_err(dom_error)?;
        self.source.open();
        Ok(())
    }

    fn Updating(&self) -> bool {
        self.updating()
    }

    fn GetBuffered(&self, cx: &mut JSContext) -> Fallible<DomRoot<TimeRanges>> {
        self.ensure_attached()?;
        let mut ranges = TimeRangesContainer::default();
        for range in self.backend.buffered().map_err(dom_error)? {
            let _ = ranges.add(range.start, range.end);
        }
        Ok(TimeRanges::new(cx, self.global().as_window(), ranges))
    }

    fn TimestampOffset(&self) -> Finite<f64> {
        Finite::new(self.backend.timestamp_offset()).unwrap()
    }

    fn SetTimestampOffset(&self, offset: Finite<f64>) -> Fallible<()> {
        self.ensure_idle()?;
        self.backend
            .set_timestamp_offset(*offset)
            .map_err(dom_error)?;
        self.source.open();
        Ok(())
    }

    fn AppendWindowStart(&self) -> Finite<f64> {
        Finite::new(self.backend.append_window_start()).unwrap()
    }

    fn SetAppendWindowStart(&self, start: Finite<f64>) -> Fallible<()> {
        self.ensure_idle()?;
        if *start < 0.0 || *start >= self.AppendWindowEnd() {
            return Err(Error::Type(c"Invalid append window start.".to_owned()));
        }
        self.backend
            .set_append_window_start(*start)
            .map_err(dom_error)
    }

    fn AppendWindowEnd(&self) -> f64 {
        self.backend.append_window_end()
    }

    fn SetAppendWindowEnd(&self, end: f64) -> Fallible<()> {
        self.ensure_idle()?;
        if end.is_nan() || end <= *self.AppendWindowStart() {
            return Err(Error::Type(c"Invalid append window end.".to_owned()));
        }
        self.backend.set_append_window_end(end).map_err(dom_error)
    }

    fn AppendBuffer(&self, data: ArrayBufferViewOrArrayBuffer) -> Fallible<()> {
        self.ensure_idle()?;
        let mut pending = self.pending_append.lock().unwrap();
        let generation = self.generation.get().wrapping_add(1);
        *pending = Some(PendingAppend {
            buffer: Trusted::new(self),
            generation,
            result: SourceBufferEvent::Update,
            started: false,
        });
        let result = match self.backend.append(get_buffer_source_copy((&data).into())) {
            Ok(result) => result,
            Err(error) => {
                pending.take();
                return Err(dom_error(error));
            },
        };
        self.source.open();
        let generation = self.start_update();
        if result == AppendResult::StagedInitialization {
            pending.take();
            self.queue_update_completion(generation);
        }
        Ok(())
    }

    fn Abort(&self) -> Fallible<()> {
        self.ensure_attached()?;
        if !self.source.is_open() {
            return Err(dom_error(MediaSourceError::InvalidState));
        }
        self.backend.abort().map_err(dom_error)?;
        self.abort_update();
        self.backend
            .set_append_window_start(0.0)
            .map_err(dom_error)?;
        self.backend
            .set_append_window_end(f64::INFINITY)
            .map_err(dom_error)
    }

    fn ChangeType(&self, type_: DOMString) -> Fallible<()> {
        let mime = type_.str();
        if mime.is_empty() {
            return Err(Error::Type(c"The media type is empty.".to_owned()));
        }
        self.ensure_idle()?;
        self.backend.change_type(&mime).map_err(dom_error)?;
        self.source.open();
        Ok(())
    }

    fn Remove(&self, start: Finite<f64>, end: f64) -> Fallible<()> {
        self.ensure_idle()?;
        let duration = self.source.duration();
        if duration.is_nan() || *start < 0.0 || *start > duration || end.is_nan() || end <= *start {
            return Err(Error::Type(c"Invalid media removal range.".to_owned()));
        }
        self.backend.remove(*start..end).map_err(dom_error)?;
        self.source.open();
        let generation = self.start_update();
        self.queue_update_completion(generation);
        Ok(())
    }

    event_handler!(updatestart, GetOnupdatestart, SetOnupdatestart);
    event_handler!(update, GetOnupdate, SetOnupdate);
    event_handler!(updateend, GetOnupdateend, SetOnupdateend);
    event_handler!(error, GetOnerror, SetOnerror);
    event_handler!(abort, GetOnabort, SetOnabort);
}
