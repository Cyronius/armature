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
    DoubleOrConstrainDoubleRange as ConstrainDouble, StringOrStringSequence,
    StringOrStringSequenceOrConstrainDOMStringParameters as ConstrainDOMString,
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
        // Validate exact resizeMode values before device selection: an
        // unknown exact value is an OverconstrainedError.
        if let BooleanOrMediaTrackConstraints::MediaTrackConstraints(video) = &constraints.video &&
            let Some(Constrain::Value(mode)) =
                video.parent.resizeMode.as_ref().and_then(convert_cstring) &&
            mode != "none" &&
            mode != "crop-and-scale"
        {
            p.reject_error(
                cx,
                crate::dom::bindings::error::Error::Overconstrained {
                    message: Some(format!("resizeMode {mode} is not supported")),
                    constraint: Some("resizeMode".to_owned()),
                },
            );
            return p;
        }
        let media = ServoMedia::get();
        let stream = MediaStream::new(cx, &self.global());
        let audio_constraints = convert_constraints(&constraints.audio);
        let video_constraints = convert_constraints(&constraints.video);
        let exact_device = |c: &Option<MediaTrackConstraintSet>| matches!(c, Some(set) if matches!(set.device_id, Some(Constrain::Value(_))));
        if let Some(c) = &audio_constraints &&
            let Some(audio) = media.create_audioinput_stream(clone_constraints(c))
        {
            let track = MediaStreamTrack::new(cx, &self.global(), audio, MediaStreamType::Audio);
            stream.add_track(&track);
        }
        if let Some(c) = &video_constraints &&
            let Some(video) = media.create_videoinput_stream(clone_constraints(c))
        {
            let track = MediaStreamTrack::new(cx, &self.global(), video, MediaStreamType::Video);
            stream.add_track(&track);
        }

        if !stream.get_tracks().is_empty() {
            CAPTURE_GRANTED.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        // If a kind was requested but no matching track could be created,
        // reject: OverconstrainedError when an exact deviceId was given,
        // NotFoundError when no device of that kind exists.
        let want_audio = audio_constraints.is_some();
        let want_video = video_constraints.is_some();
        let have_audio = stream
            .get_tracks()
            .iter()
            .any(|t| t.ty() == MediaStreamType::Audio);
        let have_video = stream
            .get_tracks()
            .iter()
            .any(|t| t.ty() == MediaStreamType::Video);
        if (want_audio && !have_audio) || (want_video && !have_video) {
            let error = if (want_audio && !have_audio && exact_device(&audio_constraints)) ||
                (want_video && !have_video && exact_device(&video_constraints))
            {
                crate::dom::bindings::error::Error::Overconstrained {
                    message: Some("deviceId could not be satisfied".to_owned()),
                    constraint: Some("deviceId".to_owned()),
                }
            } else {
                crate::dom::bindings::error::Error::NotFound(Some(
                    "Requested device not found".to_owned(),
                ))
            };
            p.reject_error(cx, error);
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
                        // Before permission is granted, deviceIds,
                        // labels and groupIds must be empty strings.
                        let (id, label, group_id) = if granted {
                            (
                                device.device_id.as_str(),
                                device.label.as_str(),
                                device.group_id.as_str(),
                            )
                        } else {
                            ("", "", "")
                        };
                        match device.kind {
                            servo_media::streams::device_monitor::MediaDeviceKind::AudioOutput => {
                                MediaDeviceInfo::new(
                                    cx,
                                    &self.global(),
                                    id,
                                    device.kind.convert(),
                                    label,
                                    group_id,
                                )
                            },
                            _ => {
                                let input = InputDeviceInfo::new(
                                    cx,
                                    &self.global(),
                                    id,
                                    device.kind,
                                    label,
                                    group_id,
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

fn clone_constrain<T: Clone>(value: &Option<Constrain<T>>) -> Option<Constrain<T>> {
    value.as_ref().map(|c| match c {
        Constrain::Value(v) => Constrain::Value(v.clone()),
        Constrain::Range(r) => Constrain::Range(ConstrainRange {
            min: r.min.clone(),
            max: r.max.clone(),
            ideal: r.ideal.clone(),
        }),
    })
}

fn clone_constraints(c: &MediaTrackConstraintSet) -> MediaTrackConstraintSet {
    MediaTrackConstraintSet {
        width: clone_constrain(&c.width),
        height: clone_constrain(&c.height),
        aspect: clone_constrain(&c.aspect),
        frame_rate: clone_constrain(&c.frame_rate),
        sample_rate: clone_constrain(&c.sample_rate),
        device_id: clone_constrain(&c.device_id),
        group_id: clone_constrain(&c.group_id),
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
            device_id: c.parent.deviceId.as_ref().and_then(convert_cstring),
            group_id: c.parent.groupId.as_ref().and_then(convert_cstring),
            ..Default::default()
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

fn first_string(js: &StringOrStringSequence) -> Option<String> {
    match js {
        StringOrStringSequence::String(s) => Some(s.to_string()),
        StringOrStringSequence::StringSequence(seq) => seq.first().map(|s| s.to_string()),
    }
}

fn convert_cstring(js: &ConstrainDOMString) -> Option<Constrain<String>> {
    match js {
        ConstrainDOMString::String(s) => Some(Constrain::Value(s.to_string())),
        ConstrainDOMString::StringSequence(seq) => {
            seq.first().map(|s| Constrain::Value(s.to_string()))
        },
        ConstrainDOMString::ConstrainDOMStringParameters(params) => {
            if let Some(exact) = &params.exact {
                first_string(exact).map(Constrain::Value)
            } else if let Some(ideal) = &params.ideal {
                first_string(ideal).map(|value| {
                    Constrain::Range(ConstrainRange {
                        min: None,
                        max: None,
                        ideal: Some(value),
                    })
                })
            } else {
                None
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
