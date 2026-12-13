/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::inheritance::Castable;
use script_bindings::reflector::reflect_weak_referenceable_dom_object_with_proto;
use servo_media::ServoMedia;
use servo_media::streams::registry::RegisteredStream;
use servo_media::streams::{MediaStreamType, VideoFrameSource};

use crate::dom::bindings::codegen::Bindings::CanvasCaptureMediaStreamTrackBinding::CanvasCaptureMediaStreamTrackMethods;
use crate::dom::bindings::codegen::Bindings::MediaStreamTrackBinding::MediaTrackSettings;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::htmlcanvaselement::HTMLCanvasElement;
use crate::dom::mediastreamtrack::MediaStreamTrack;
use crate::dom::node::NodeTraits;

#[dom_struct]
pub(crate) struct CanvasCaptureMediaStreamTrack {
    track: MediaStreamTrack,
    canvas: Dom<HTMLCanvasElement>,
    #[no_trace]
    #[ignore_malloc_size_of = "Owned by the media backend"]
    source: Box<dyn VideoFrameSource>,
    interval: Option<Duration>,
    last_capture: Cell<Option<Instant>>,
    last_generation: Cell<Option<u64>>,
    requested: Cell<bool>,
}

impl CanvasCaptureMediaStreamTrack {
    pub(crate) fn new(
        cx: &mut JSContext,
        canvas: &HTMLCanvasElement,
        interval: Option<Duration>,
    ) -> Option<DomRoot<Self>> {
        let (media, source) = ServoMedia::get().create_video_frame_source()?;
        let track = reflect_weak_referenceable_dom_object_with_proto(
            cx,
            Rc::new(Self {
                track: MediaStreamTrack::new_registered(
                    Arc::new(RegisteredStream::new(media)),
                    MediaStreamType::Video,
                ),
                canvas: Dom::from_ref(canvas),
                source,
                interval,
                last_capture: Cell::new(None),
                last_generation: Cell::new(None),
                requested: Cell::new(true),
            }),
            &*canvas.global(),
            None,
        );
        canvas.add_capture_track(&track);
        Some(track)
    }

    pub(crate) fn clone_track(&self, cx: &mut JSContext) -> Option<DomRoot<Self>> {
        let track = Self::new(cx, &self.canvas, self.interval)?;
        if self.track.is_ended() {
            track.upcast::<MediaStreamTrack>().end();
        }
        Some(track)
    }

    pub(crate) fn settings(&self) -> MediaTrackSettings {
        let size = self.canvas.get_size();
        MediaTrackSettings {
            width: i32::try_from(size.width).ok(),
            height: i32::try_from(size.height).ok(),
            aspectRatio: (size.height != 0)
                .then(|| Finite::wrap(size.width as f64 / size.height as f64)),
            frameRate: self
                .interval
                .filter(|interval| !interval.is_zero())
                .and_then(|interval| Finite::new(1.0 / interval.as_secs_f64())),
            ..Default::default()
        }
    }

    pub(crate) fn capture_due(&self, now: Instant, generation: u64) -> bool {
        if self.track.is_ended() ||
            generation == 0 ||
            self.last_generation.get() == Some(generation)
        {
            return false;
        }
        self.requested.get() ||
            match self.interval {
                None => true,
                Some(Duration::ZERO) => false,
                Some(interval) => self
                    .last_capture
                    .get()
                    .is_none_or(|last| now.duration_since(last) >= interval),
            }
    }

    pub(crate) fn capture(
        &self,
        now: Instant,
        generation: u64,
        width: u32,
        height: u32,
        rgba: Arc<[u8]>,
    ) {
        if self.source.push_frame(width, height, rgba) {
            self.last_capture.set(Some(now));
            self.last_generation.set(Some(generation));
            self.requested.set(false);
        }
    }
}

impl CanvasCaptureMediaStreamTrackMethods<crate::DomTypeHolder> for CanvasCaptureMediaStreamTrack {
    fn Canvas(&self) -> DomRoot<HTMLCanvasElement> {
        DomRoot::from_ref(&*self.canvas)
    }

    fn RequestFrame(&self) {
        if !self.track.is_ended() {
            self.requested.set(true);
            self.canvas
                .owner_document()
                .queue_canvas_update(&self.canvas);
        }
    }
}
