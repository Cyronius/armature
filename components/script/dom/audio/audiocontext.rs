/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::collections::VecDeque;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::realm::CurrentRealm;
use js::rust::HandleObject;
use script_bindings::cell::DomRefCell;
use script_bindings::codegen::GenericBindings::MediaElementAudioSourceNodeBinding::{
    MediaElementAudioSourceNodeMethods, MediaElementAudioSourceOptions,
};
use script_bindings::codegen::GenericBindings::MediaStreamAudioDestinationNodeBinding::MediaStreamAudioDestinationNodeMethods;
use script_bindings::codegen::GenericBindings::MediaStreamAudioSourceNodeBinding::{
    MediaStreamAudioSourceNodeMethods, MediaStreamAudioSourceOptions,
};
use script_bindings::codegen::GenericBindings::MediaStreamTrackAudioSourceNodeBinding::{
    MediaStreamTrackAudioSourceNodeMethods, MediaStreamTrackAudioSourceOptions,
};
use script_bindings::reflector::reflect_dom_object_with_proto;
use servo_base::id::PipelineId;
use servo_media::audio::context::{LatencyCategory, ProcessingState, RealTimeAudioContextOptions};
use servo_media::audio::sink::{AudioOutputDevice, AudioSinkError};
use stylo_atoms::Atom;

use crate::conversions::Convert;
use crate::dom::audio::audiosinkinfo::AudioSinkInfo;
use crate::dom::audio::baseaudiocontext::{BaseAudioContext, BaseAudioContextOptions};
use crate::dom::audio::mediaelementaudiosourcenode::MediaElementAudioSourceNode;
use crate::dom::audio::mediastreamaudiodestinationnode::MediaStreamAudioDestinationNode;
use crate::dom::audio::mediastreamaudiosourcenode::MediaStreamAudioSourceNode;
use crate::dom::audio::mediastreamtrackaudiosourcenode::MediaStreamTrackAudioSourceNode;
use crate::dom::bindings::codegen::Bindings::AudioContextBinding::{
    AudioContextLatencyCategory, AudioContextMethods, AudioContextOptions, AudioTimestamp,
};
use crate::dom::bindings::codegen::Bindings::AudioNodeBinding::AudioNodeOptions;
use crate::dom::bindings::codegen::Bindings::BaseAudioContextBinding::AudioContextState;
use crate::dom::bindings::codegen::Bindings::BaseAudioContextBinding::BaseAudioContext_Binding::BaseAudioContextMethods;
use crate::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
use crate::dom::bindings::codegen::UnionTypes::{
    AudioContextLatencyCategoryOrDouble, StringOrAudioSinkInfo, StringOrAudioSinkOptions,
};
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::refcounted::{Trusted, TrustedPromise};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{DomRoot, MutNullableDom};
use crate::dom::eventtarget::EventTarget;
use crate::dom::html::htmlmediaelement::HTMLMediaElement;
use crate::dom::mediastream::MediaStream;
use crate::dom::mediastreamtrack::MediaStreamTrack;
use crate::dom::performance::performance::ToDOMHighResTimeStamp;
use crate::dom::promise::{Promise, RootedPromise, TracedPromise};
use crate::dom::window::Window;

#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
#[derive(JSTraceable, MallocSizeOf)]
struct PendingStateChange {
    state: Option<AudioContextState>,
    #[no_trace]
    output: Option<AudioOutputDevice>,
    promise: Option<TracedPromise>,
}

#[dom_struct]
pub(crate) struct AudioContext {
    context: BaseAudioContext,
    pending_state_changes: DomRefCell<VecDeque<PendingStateChange>>,
    state_change_in_progress: Cell<bool>,
    #[no_trace]
    configured_output: DomRefCell<AudioOutputDevice>,
    #[no_trace]
    reported_output: DomRefCell<AudioOutputDevice>,
    silent_output_info: MutNullableDom<AudioSinkInfo>,
    latency_hint: AudioContextLatencyCategory,
    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-baselatency>
    base_latency: f64,
    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-outputlatency>
    output_latency: f64,
}

impl AudioContext {
    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    /// <https://webaudio.github.io/web-audio-api/#AudioContext-constructors>
    fn new_inherited(
        options: &AudioContextOptions,
        pipeline_id: PipelineId,
    ) -> Fallible<AudioContext> {
        // Steps 1-3.
        let context = BaseAudioContext::new_inherited(
            BaseAudioContextOptions::AudioContext(options.convert()),
            pipeline_id,
        )?;

        // Step 4.1.
        let latency_hint = match options.latencyHint {
            AudioContextLatencyCategoryOrDouble::AudioContextLatencyCategory(category) => category,
            AudioContextLatencyCategoryOrDouble::Double(_) => {
                AudioContextLatencyCategory::Interactive
            }, // TODO
        };

        // Step 4.2. The sample rate is set during the creation of the BaseAudioContext.
        // servo-media takes care of setting the default sample rate of the output device
        // and of resampling the audio output if needed.

        // Steps 5 and 6 of the construction algorithm will happen in `resume`,
        // after reflecting dom object.

        Ok(AudioContext {
            context,
            pending_state_changes: Default::default(),
            state_change_in_progress: Cell::new(false),
            configured_output: DomRefCell::new(AudioOutputDevice::Default),
            reported_output: DomRefCell::new(AudioOutputDevice::Default),
            silent_output_info: Default::default(),
            latency_hint,
            base_latency: 0.,   // TODO
            output_latency: 0., // TODO
        })
    }

    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    fn new(
        cx: &mut js::context::JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        options: &AudioContextOptions,
    ) -> Fallible<DomRoot<AudioContext>> {
        let pipeline_id = window.pipeline_id();
        let context = AudioContext::new_inherited(options, pipeline_id)?;
        let context = reflect_dom_object_with_proto(cx, Box::new(context), window, proto);
        if let Some(selection) = &options.sinkId {
            let device = Self::output_device(selection);
            if context.configure_output(&device).is_err() {
                context
                    .global()
                    .task_manager()
                    .media_element_task_source()
                    .queue_simple_event(context.upcast(), atom!("error"));
                return Ok(context);
            }
            *context.reported_output.borrow_mut() = device;
        }
        context.resume();
        Ok(context)
    }

    fn resume(&self) {
        if self.context.is_allowed_to_start() {
            self.begin_state_change(AudioContextState::Running, None);
        }
    }

    fn request_state_change(
        &self,
        cx: &mut CurrentRealm,
        state: AudioContextState,
    ) -> RootedPromise {
        let promise = Promise::new_in_realm(cx);
        if !self.can_change_state() {
            promise.reject_error(
                cx,
                Error::InvalidState(Some(
                    "The audio context is closed or its document is inactive".into(),
                )),
            );
        } else if self.context.State() == state && !self.state_change_in_progress.get() {
            promise.resolve_native(cx, &());
        } else {
            self.begin_state_change(state, Some(&promise));
        }
        promise
    }

    fn begin_state_change(&self, state: AudioContextState, promise: Option<&RootedPromise>) {
        let result = {
            let backend = self.context.audio_context_impl();
            let backend = backend.lock().unwrap();
            match state {
                AudioContextState::Running => backend.resume(),
                AudioContextState::Suspended => backend.suspend(),
                AudioContextState::Closed => backend.close(),
            }
        };
        self.enqueue_notification(result.map(|()| state), None, promise);
    }

    fn enqueue_notification(
        &self,
        state: Option<AudioContextState>,
        output: Option<AudioOutputDevice>,
        promise: Option<&RootedPromise>,
    ) {
        self.pending_state_changes
            .borrow_mut()
            .push_back(PendingStateChange {
                state,
                output,
                promise: promise.map(|promise| promise.to_traced()),
            });
        if !self.state_change_in_progress.get() {
            self.schedule_state_change();
        }
    }

    fn schedule_state_change(&self) {
        let has_state_change = !self.pending_state_changes.borrow().is_empty();
        self.state_change_in_progress.set(has_state_change);
        if !has_state_change {
            return;
        }
        let context = Trusted::new(self);
        self.global()
            .task_manager()
            .media_element_task_source()
            .queue(task!(audio_context_state_change: move |cx| {
                context.root().complete_state_change(cx);
            }));
    }

    fn complete_state_change(&self, cx: &mut JSContext) {
        let (state, output, promise) = {
            let pending = self.pending_state_changes.borrow();
            let change = pending
                .front()
                .expect("There must be a queued audio state change");
            (
                change.state,
                change.output.clone(),
                change.promise.as_ref().map(|promise| promise.root(cx)),
            )
        };
        self.pending_state_changes.borrow_mut().pop_front();

        let state_changed = state.is_some_and(|state| {
            if state == self.context.State() {
                return false;
            }
            self.context.set_state_attribute(state);
            true
        });
        let succeeded = state.is_some() || output.is_some();
        let output_changed = output.is_some_and(|device| {
            if *self.reported_output.borrow() == device {
                return false;
            }
            *self.reported_output.borrow_mut() = device;
            self.silent_output_info.set(None);
            true
        });
        if let Some(promise) = promise {
            if succeeded {
                promise.resolve_native(cx, &());
            } else {
                promise.reject_error(cx, Error::Type(c"The audio state change failed".to_owned()));
            }
        }

        let event = if state_changed {
            Some(atom!("statechange"))
        } else if output_changed {
            Some(Atom::from("sinkchange"))
        } else {
            None
        };
        if let Some(event) = event {
            // Keep the next state change behind this event. The promise reactions
            // and listeners for this change must see the same state.
            let context = Trusted::new(self);
            self.global()
                .task_manager()
                .media_element_task_source()
                .queue(task!(audio_context_state_event: move |cx| {
                    let context = context.root();
                    context.upcast::<EventTarget>().fire_event(cx, event);
                    context.schedule_state_change();
                }));
        } else {
            self.schedule_state_change();
        }
    }

    fn can_change_state(&self) -> bool {
        self.context.control_thread_state() != ProcessingState::Closed &&
            self.global().as_window().Document().is_fully_active()
    }

    fn output_device(selection: &StringOrAudioSinkOptions) -> AudioOutputDevice {
        match selection {
            StringOrAudioSinkOptions::String(id) if id.is_empty() => AudioOutputDevice::Default,
            StringOrAudioSinkOptions::String(id) => AudioOutputDevice::Named(id.to_string()),
            StringOrAudioSinkOptions::AudioSinkOptions(_) => AudioOutputDevice::Silent,
        }
    }

    fn configure_output(&self, device: &AudioOutputDevice) -> Fallible<bool> {
        if *self.configured_output.borrow() == *device {
            return Ok(false);
        }

        if matches!(device, AudioOutputDevice::Named(_)) {
            let global = self.global();
            if !global.is_secure_context() || global.as_window().is_cross_origin_with_top_level() {
                return Err(Error::NotAllowed(Some(
                    "Audio output selection is unavailable in this frame".into(),
                )));
            }
            if !servo_config::pref!(dom_webrtc_enabled) {
                return Err(Error::NotFound(Some(
                    "No named audio output devices are exposed".into(),
                )));
            }
        }

        self.context
            .audio_context_impl()
            .lock()
            .unwrap()
            .select_output(device.clone())
            .map_err(|error| match error {
                AudioSinkError::DeviceNotFound => {
                    Error::NotFound(Some("The audio output device is unavailable".into()))
                },
                _ => Error::Abort(Some("Could not open the audio output device".into())),
            })?;
        *self.configured_output.borrow_mut() = device.clone();
        Ok(true)
    }

    fn change_output(
        &self,
        cx: &mut JSContext,
        device: AudioOutputDevice,
        promise: &RootedPromise,
    ) {
        if !self.can_change_state() {
            promise.reject_error(
                cx,
                Error::InvalidState(Some(
                    "The audio context is closed or its document is inactive".into(),
                )),
            );
            return;
        }
        let result = self.configure_output(&device);
        let changed = match result {
            Ok(changed) => changed,
            Err(error) => {
                promise.reject_error(cx, error);
                return;
            },
        };
        let running = changed && self.context.control_thread_state() == ProcessingState::Running;
        if running {
            self.enqueue_notification(Some(AudioContextState::Suspended), None, None);
        }
        self.enqueue_notification(None, Some(device), Some(promise));
        if running {
            self.enqueue_notification(Some(AudioContextState::Running), None, None);
        }
    }

    pub(crate) fn base(&self) -> DomRoot<BaseAudioContext> {
        DomRoot::from_ref(&self.context)
    }
}

impl AudioContextMethods<crate::DomTypeHolder> for AudioContext {
    event_handler!(sinkchange, GetOnsinkchange, SetOnsinkchange);
    event_handler!(error, GetOnerror, SetOnerror);

    /// <https://webaudio.github.io/web-audio-api/#AudioContext-constructors>
    fn Constructor(
        cx: &mut js::context::JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        options: &AudioContextOptions,
    ) -> Fallible<DomRoot<AudioContext>> {
        if !window.Document().is_fully_active() {
            return Err(Error::InvalidState(Some(
                "The audio context's document is inactive".into(),
            )));
        }
        if options
            .sampleRate
            .is_some_and(|rate| !(3_000.0..=768_000.0).contains(&*rate))
        {
            return Err(Error::NotSupported(Some(
                "Unsupported audio context sample rate".into(),
            )));
        }
        AudioContext::new(cx, window, proto, options)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-baselatency>
    fn BaseLatency(&self) -> Finite<f64> {
        Finite::wrap(self.base_latency)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-outputlatency>
    fn OutputLatency(&self) -> Finite<f64> {
        Finite::wrap(self.output_latency)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-getoutputtimestamp>
    fn GetOutputTimestamp(&self) -> AudioTimestamp {
        let timestamp = self
            .context
            .audio_context_impl()
            .lock()
            .unwrap()
            .output_timestamp();
        let (context_time, performance_time) =
            timestamp.map_or((0., Finite::wrap(0.)), |timestamp| {
                let origin = self.global().as_window().navigation_start();
                (
                    timestamp.context_time,
                    (timestamp.sampled_at - origin).to_dom_high_res_time_stamp(),
                )
            });

        AudioTimestamp {
            contextTime: Some(Finite::wrap(context_time)),
            performanceTime: Some(performance_time),
        }
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-resume>
    fn Resume(&self, cx: &mut CurrentRealm) -> RootedPromise {
        self.request_state_change(cx, AudioContextState::Running)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-suspend>
    fn Suspend(&self, cx: &mut CurrentRealm) -> RootedPromise {
        self.request_state_change(cx, AudioContextState::Suspended)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-close>
    fn Close(&self, cx: &mut CurrentRealm) -> RootedPromise {
        self.request_state_change(cx, AudioContextState::Closed)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-sinkid>
    fn SinkId(&self, cx: &mut JSContext) -> StringOrAudioSinkInfo {
        match &*self.reported_output.borrow() {
            AudioOutputDevice::Default => StringOrAudioSinkInfo::String("".into()),
            AudioOutputDevice::Named(id) => StringOrAudioSinkInfo::String(id.clone().into()),
            AudioOutputDevice::Silent => StringOrAudioSinkInfo::AudioSinkInfo(
                self.silent_output_info
                    .or_init(|| AudioSinkInfo::new(cx, self.global().as_window())),
            ),
        }
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-setsinkid>
    fn SetSinkId(
        &self,
        cx: &mut CurrentRealm,
        selection: StringOrAudioSinkOptions,
    ) -> RootedPromise {
        let promise = Promise::new_in_realm(cx);
        let device = Self::output_device(&selection);
        if !self.can_change_state() {
            promise.reject_error(
                cx,
                Error::InvalidState(Some(
                    "The audio context is closed or its document is inactive".into(),
                )),
            );
        } else if *self.configured_output.borrow() == device &&
            *self.reported_output.borrow() == device
        {
            promise.resolve_native(cx, &());
        } else {
            let this = Trusted::new(self);
            let resolving = TrustedPromise::from(&promise);
            self.global()
                .task_manager()
                .media_element_task_source()
                .queue(task!(select_audio_output_device: move |cx| {
                    let this = this.root();
                    let promise = resolving.root(cx);
                    this.change_output(cx, device, &promise);
                }));
        }
        promise
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-createmediaelementsource>
    fn CreateMediaElementSource(
        &self,
        cx: &mut JSContext,
        media_element: &HTMLMediaElement,
    ) -> Fallible<DomRoot<MediaElementAudioSourceNode>> {
        let global = self.global();
        let window = global.as_window();
        let options = MediaElementAudioSourceOptions {
            mediaElement: DomRoot::from_ref(media_element),
        };
        MediaElementAudioSourceNode::Constructor(cx, window, None, self, &options)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-createmediastreamsource>
    fn CreateMediaStreamSource(
        &self,
        cx: &mut JSContext,
        stream: &MediaStream,
    ) -> Fallible<DomRoot<MediaStreamAudioSourceNode>> {
        let global = self.global();
        let window = global.as_window();
        let options = MediaStreamAudioSourceOptions {
            mediaStream: DomRoot::from_ref(stream),
        };
        MediaStreamAudioSourceNode::Constructor(cx, window, None, self, &options)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-createmediastreamtracksource>
    fn CreateMediaStreamTrackSource(
        &self,
        cx: &mut JSContext,
        track: &MediaStreamTrack,
    ) -> Fallible<DomRoot<MediaStreamTrackAudioSourceNode>> {
        let global = self.global();
        let window = global.as_window();
        let options = MediaStreamTrackAudioSourceOptions {
            mediaStreamTrack: DomRoot::from_ref(track),
        };
        MediaStreamTrackAudioSourceNode::Constructor(cx, window, None, self, &options)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-audiocontext-createmediastreamdestination>
    fn CreateMediaStreamDestination(
        &self,
        cx: &mut JSContext,
    ) -> Fallible<DomRoot<MediaStreamAudioDestinationNode>> {
        let global = self.global();
        let window = global.as_window();
        MediaStreamAudioDestinationNode::Constructor(
            cx,
            window,
            None,
            self,
            &AudioNodeOptions::empty(),
        )
    }
}

impl Convert<LatencyCategory> for AudioContextLatencyCategory {
    fn convert(self) -> LatencyCategory {
        match self {
            AudioContextLatencyCategory::Balanced => LatencyCategory::Balanced,
            AudioContextLatencyCategory::Interactive => LatencyCategory::Interactive,
            AudioContextLatencyCategory::Playback => LatencyCategory::Playback,
        }
    }
}

impl Convert<RealTimeAudioContextOptions> for &AudioContextOptions {
    fn convert(self) -> RealTimeAudioContextOptions {
        RealTimeAudioContextOptions {
            sample_rate: *self.sampleRate.unwrap_or(Finite::wrap(44100.)),
            latency_hint: match self.latencyHint {
                AudioContextLatencyCategoryOrDouble::AudioContextLatencyCategory(category) => {
                    category.convert()
                },
                AudioContextLatencyCategoryOrDouble::Double(_) => LatencyCategory::Interactive, // TODO
            },
        }
    }
}
