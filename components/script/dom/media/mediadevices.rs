/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::realm::CurrentRealm;
use script_bindings::reflector::reflect_dom_object;
use servo_media::ServoMedia;
use servo_media::streams::MediaStreamType;
use servo_media::streams::capture::{Constrain, ConstrainRange, MediaTrackConstraintSet};

use crate::conversions::Convert;
use crate::dom::bindings::codegen::Bindings::MediaDevicesBinding::{
    MediaDevicesMethods, MediaStreamConstraints, MediaTrackSupportedConstraints,
};
use crate::dom::bindings::codegen::UnionTypes::{
    BooleanOrMediaTrackConstraints, ClampedUnsignedLongOrConstrainULongRange as ConstrainULong,
    DoubleOrConstrainDoubleRange as ConstrainDouble,
};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::DomRoot;
use crate::dom::eventtarget::EventTarget;
use crate::dom::globalscope::GlobalScope;
use crate::dom::inputdeviceinfo::InputDeviceInfo;
use crate::dom::media::mediadeviceinfo::MediaDeviceInfo;
use crate::dom::media::mediastream::MediaStream;
use crate::dom::media::mediastreamtrack::MediaStreamTrack;
use crate::dom::promise::{Promise, RootedPromise};

/// Whether any `getUserMedia()` call has succeeded yet (device ids and
/// labels are only exposed after permission is granted, per spec).
static CAPTURE_GRANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[dom_struct]
pub(crate) struct MediaDevices {
    eventtarget: EventTarget,
}

impl MediaDevices {
    pub(crate) fn new_inherited() -> MediaDevices {
        MediaDevices {
            eventtarget: EventTarget::new_inherited(),
        }
    }

    pub(crate) fn new(cx: &mut JSContext, global: &GlobalScope) -> DomRoot<MediaDevices> {
        reflect_dom_object(cx, Box::new(MediaDevices::new_inherited()), global)
    }
}

impl MediaDevicesMethods<crate::DomTypeHolder> for MediaDevices {
    /// <https://w3c.github.io/mediacapture-main/#dom-mediadevices-getusermedia>
    fn GetUserMedia(
        &self,
        cx: &mut CurrentRealm,
        constraints: &MediaStreamConstraints,
    ) -> RootedPromise {
        let p = Promise::new_in_realm(cx);
        let media = ServoMedia::get();
        let stream = MediaStream::new(cx, &self.global());
        if let Some(constraints) = convert_constraints(&constraints.audio) &&
            let Some(audio) = media.create_audioinput_stream(constraints)
        {
            let track = MediaStreamTrack::new(cx, &self.global(), audio, MediaStreamType::Audio);
            stream.add_track(&track);
        }
        if let Some(constraints) = convert_constraints(&constraints.video) &&
            let Some(video) = media.create_videoinput_stream(constraints)
        {
            let track = MediaStreamTrack::new(cx, &self.global(), video, MediaStreamType::Video);
            stream.add_track(&track);
        }

        if !stream.get_tracks().is_empty() {
            CAPTURE_GRANTED.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        // If a kind was requested but no matching track could be created
        // (no device), reject with NotFoundError per spec.
        let want_audio = convert_constraints(&constraints.audio).is_some();
        let want_video = convert_constraints(&constraints.video).is_some();
        let have_audio = stream
            .get_tracks()
            .iter()
            .any(|t| t.ty() == MediaStreamType::Audio);
        let have_video = stream
            .get_tracks()
            .iter()
            .any(|t| t.ty() == MediaStreamType::Video);
        if (want_audio && !have_audio) || (want_video && !have_video) {
            p.reject_error(
                cx,
                crate::dom::bindings::error::Error::NotFound(Some(
                    "Requested device not found".to_owned(),
                )),
            );
            return p;
        }
        p.resolve_native(cx, &stream);
        p
    }

    /// <https://w3c.github.io/mediacapture-main/#dom-mediadevices-getsupportedconstraints>
    fn GetSupportedConstraints(&self) -> MediaTrackSupportedConstraints {
        // Report support for the full constraint surface, matching
        // shipping browsers; constraints we do not actively honor are
        // accepted and ignored.
        MediaTrackSupportedConstraints {
            width: true,
            height: true,
            aspectRatio: true,
            frameRate: true,
            facingMode: true,
            resizeMode: true,
            volume: true,
            sampleRate: true,
            sampleSize: true,
            echoCancellation: true,
            autoGainControl: true,
            noiseSuppression: true,
            latency: true,
            channelCount: true,
            deviceId: true,
            groupId: true,
            voiceIsolation: true,
        }
    }

    /// <https://w3c.github.io/mediacapture-main/#dom-mediadevices-enumeratedevices>
    fn EnumerateDevices(&self, cx: &mut JSContext) -> RootedPromise {
        // Step 1.
        let mut realm = CurrentRealm::assert(cx);
        let p = Promise::new_in_realm(&mut realm);

        // Step 2.
        // XXX These steps should be run in parallel.
        // XXX Steps 2.1 - 2.4

        // Step 2.5
        let media = ServoMedia::get();
        let device_monitor = media.get_device_monitor();
        let granted = CAPTURE_GRANTED.load(std::sync::atomic::Ordering::SeqCst);
        let result_list = device_monitor
            .enumerate_devices()
            .map(|devices| {
                devices
                    .iter()
                    .map(|device| {
                        // Before permission is granted, deviceIds and
                        // labels must be empty strings.
                        let (id, label) = if granted {
                            (device.device_id.as_str(), device.label.as_str())
                        } else {
                            ("", "")
                        };
                        // XXX The media backend has no way to group devices yet.
                        match device.kind {
                            servo_media::streams::device_monitor::MediaDeviceKind::AudioOutput => {
                                MediaDeviceInfo::new(
                                    cx,
                                    &self.global(),
                                    id,
                                    device.kind.convert(),
                                    label,
                                    "",
                                )
                            },
                            _ => {
                                let input = InputDeviceInfo::new(
                                    cx,
                                    &self.global(),
                                    id,
                                    device.kind,
                                    label,
                                    "",
                                );
                                DomRoot::from_ref(input.upcast::<MediaDeviceInfo>())
                            },
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        p.resolve_native(cx, &result_list);

        // Step 3.
        p
    }
}

fn convert_constraints(js: &BooleanOrMediaTrackConstraints) -> Option<MediaTrackConstraintSet> {
    match js {
        BooleanOrMediaTrackConstraints::Boolean(false) => None,
        BooleanOrMediaTrackConstraints::Boolean(true) => Some(Default::default()),
        BooleanOrMediaTrackConstraints::MediaTrackConstraints(c) => Some(MediaTrackConstraintSet {
            height: c.parent.height.as_ref().and_then(convert_culong),
            width: c.parent.width.as_ref().and_then(convert_culong),
            aspect: c.parent.aspectRatio.as_ref().and_then(convert_cdouble),
            frame_rate: c.parent.frameRate.as_ref().and_then(convert_cdouble),
            sample_rate: c.parent.sampleRate.as_ref().and_then(convert_culong),
        }),
    }
}

fn convert_culong(js: &ConstrainULong) -> Option<Constrain<u32>> {
    match js {
        ConstrainULong::ClampedUnsignedLong(val) => Some(Constrain::Value(*val)),
        ConstrainULong::ConstrainULongRange(range) => {
            if range.parent.min.is_some() || range.parent.max.is_some() {
                Some(Constrain::Range(ConstrainRange {
                    min: range.parent.min,
                    max: range.parent.max,
                    ideal: range.ideal,
                }))
            } else {
                range.exact.map(Constrain::Value)
            }
        },
    }
}

fn convert_cdouble(js: &ConstrainDouble) -> Option<Constrain<f64>> {
    match js {
        ConstrainDouble::Double(val) => Some(Constrain::Value(**val)),
        ConstrainDouble::ConstrainDoubleRange(range) => {
            if range.parent.min.is_some() || range.parent.max.is_some() {
                Some(Constrain::Range(ConstrainRange {
                    min: range.parent.min.map(|x| *x),
                    max: range.parent.max.map(|x| *x),
                    ideal: range.ideal.map(|x| *x),
                }))
            } else {
                range.exact.map(|exact| Constrain::Value(*exact))
            }
        },
    }
}
