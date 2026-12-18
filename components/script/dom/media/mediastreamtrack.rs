/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::sync::Arc;

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::inheritance::Castable;
use script_bindings::reflector::reflect_dom_object;
use servo_media::streams::MediaStreamType;
use servo_media::streams::registry::{MediaStreamId, RegisteredStream};

use crate::dom::bindings::codegen::Bindings::MediaStreamTrackBinding::{
    MediaStreamTrackMethods, MediaStreamTrackState, MediaTrackSettings,
};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::eventtarget::EventTarget;
use crate::dom::globalscope::GlobalScope;
use crate::dom::media::canvascapturemediastreamtrack::CanvasCaptureMediaStreamTrack;

#[dom_struct]
pub(crate) struct MediaStreamTrack {
    eventtarget: EventTarget,
    #[no_trace]
    id: MediaStreamId,
    track_id: DOMString,
    #[no_trace]
    #[ignore_malloc_size_of = "Shared registration owned by the media and DOM tracks"]
    registered_stream: Option<Arc<RegisteredStream>>,
    #[no_trace]
    ty: MediaStreamType,
    label: DOMString,
    muted: Cell<bool>,
    ended: Cell<bool>,
}

impl MediaStreamTrack {
    pub(crate) fn new_inherited(id: MediaStreamId, ty: MediaStreamType) -> MediaStreamTrack {
        MediaStreamTrack {
            eventtarget: EventTarget::new_inherited(),
            id,
            track_id: id.id().to_string().into(),
            registered_stream: None,
            ty,
            label: DOMString::new(),
            muted: Cell::new(false),
            ended: Cell::new(false),
        }
    }

    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    pub(crate) fn new_registered(stream: Arc<RegisteredStream>, ty: MediaStreamType) -> Self {
        let mut track = Self::new_inherited(stream.id(), ty);
        track.registered_stream = Some(stream);
        track
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        global: &GlobalScope,
        id: MediaStreamId,
        ty: MediaStreamType,
    ) -> DomRoot<MediaStreamTrack> {
        reflect_dom_object(
            cx,
            Box::new(MediaStreamTrack::new_inherited(id, ty)),
            global,
        )
    }

    pub(crate) fn id(&self) -> MediaStreamId {
        self.id
    }

    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    pub(crate) fn new_remote(
        cx: &mut JSContext,
        global: &GlobalScope,
        receiver_track: Arc<RegisteredStream>,
        ty: MediaStreamType,
    ) -> DomRoot<Self> {
        let mut track = Self::new_registered(receiver_track, ty);
        track.label = DOMString::from_static(match ty {
            MediaStreamType::Audio => "remote audio",
            MediaStreamType::Video => "remote video",
        });
        track.muted.set(true);
        reflect_dom_object(cx, Box::new(track), global)
    }

    pub(crate) fn set_muted(&self, cx: &mut JSContext, muted: bool) {
        if !self.ended.get() && self.muted.replace(muted) != muted {
            self.upcast::<EventTarget>().fire_event(
                cx,
                if muted {
                    stylo_atoms::Atom::from("mute")
                } else {
                    stylo_atoms::Atom::from("unmute")
                },
            );
        }
    }

    pub(crate) fn end(&self) {
        self.ended.set(true);
    }

    pub(crate) fn is_ended(&self) -> bool {
        self.ended.get()
    }

    pub(crate) fn ty(&self) -> MediaStreamType {
        self.ty
    }
}

impl MediaStreamTrackMethods<crate::DomTypeHolder> for MediaStreamTrack {
    event_handler!(mute, GetOnmute, SetOnmute);
    event_handler!(unmute, GetOnunmute, SetOnunmute);

    fn Label(&self) -> DOMString {
        self.label.clone()
    }

    fn Muted(&self) -> bool {
        self.muted.get()
    }

    fn ReadyState(&self) -> MediaStreamTrackState {
        if self.ended.get() {
            MediaStreamTrackState::Ended
        } else {
            MediaStreamTrackState::Live
        }
    }
    /// <https://w3c.github.io/mediacapture-main/#dom-mediastreamtrack-kind>
    fn Kind(&self) -> DOMString {
        match self.ty {
            MediaStreamType::Video => DOMString::from_static("video"),
            MediaStreamType::Audio => DOMString::from_static("audio"),
        }
    }

    /// <https://w3c.github.io/mediacapture-main/#dom-mediastreamtrack-id>
    fn Id(&self) -> DOMString {
        self.track_id.clone()
    }

    /// <https://w3c.github.io/mediacapture-main/#dom-mediastreamtrack-clone>
    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    fn Clone(&self, cx: &mut js::context::JSContext) -> DomRoot<MediaStreamTrack> {
        if let Some(canvas_track) = self.downcast::<CanvasCaptureMediaStreamTrack>() &&
            let Some(track) = canvas_track.clone_track(cx)
        {
            return DomRoot::from_ref(track.upcast::<Self>());
        }
        let mut track = Self::new_inherited(self.id, self.ty);
        track.track_id = uuid::Uuid::new_v4().to_string().into();
        track.registered_stream = self.registered_stream.clone();
        track.label = self.label.clone();
        track.muted.set(self.muted.get());
        track.ended.set(self.ended.get());
        reflect_dom_object(cx, Box::new(track), &*self.global())
    }

    fn Stop(&self) {
        self.end();
    }

    fn GetSettings(&self) -> MediaTrackSettings {
        if let Some(canvas) = self.downcast::<CanvasCaptureMediaStreamTrack>() {
            return CanvasCaptureMediaStreamTrack::settings(canvas);
        }
        // Capture and remote-receive tracks report their backend stream's
        // settings (device, dimensions, audio format).
        if let Some(stream) = servo_media::streams::registry::get_stream(&self.id) {
            let s = stream.lock().unwrap().capture_settings();
            let mut settings = MediaTrackSettings {
                width: (s.width > 0).then_some(s.width as i32),
                height: (s.height > 0).then_some(s.height as i32),
                aspectRatio: (s.width > 0 && s.height > 0)
                    .then(|| script_bindings::num::Finite::wrap(s.width as f64 / s.height as f64)),
                frameRate: (s.frame_rate > 0.0)
                    .then(|| script_bindings::num::Finite::wrap(s.frame_rate)),
                sampleRate: (s.sample_rate > 0).then_some(s.sample_rate as i32),
                channelCount: (s.channel_count > 0).then_some(s.channel_count as i32),
                deviceId: (!s.device_id.is_empty()).then(|| DOMString::from(s.device_id.as_str())),
                groupId: (!s.group_id.is_empty()).then(|| DOMString::from(s.group_id.as_str())),
                ..Default::default()
            };
            match self.ty {
                MediaStreamType::Audio => {
                    // No echo cancellation / AGC / noise suppression is
                    // applied by the capture backends; report the
                    // fixed processing state honestly.
                    settings.sampleSize = Some(16);
                    settings.echoCancellation = Some(false);
                    settings.autoGainControl = Some(false);
                    settings.noiseSuppression = Some(false);
                    settings.voiceIsolation = Some(false);
                    settings.latency = Some(script_bindings::num::Finite::wrap(0.0));
                },
                MediaStreamType::Video => {
                    settings.facingMode = Some(DOMString::from(""));
                    settings.resizeMode = Some(DOMString::from("none"));
                },
            }
            return settings;
        }
        MediaTrackSettings::default()
    }
}
