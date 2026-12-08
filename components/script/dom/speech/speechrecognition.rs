/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use dom_struct::dom_struct;
use embedder_traits::AllowOrDeny;
use icu_locale_core::LanguageIdentifier;
use js::context::JSContext;
use js::realm::CurrentRealm;
use js::rust::HandleObject;
use script_bindings::cell::DomRefCell;
use script_bindings::domstring::TracedDOMString;
use script_bindings::inheritance::Castable;
use script_bindings::reflector::reflect_dom_object_with_proto;
use servo_base::generic_channel::GenericCallback;
use servo_constellation_traits::PolicyFeature;

use super::audio::{self, CaptureControl};
use super::model::{self, Recognizer};
use super::speechrecognitionalternative::SpeechRecognitionAlternative;
use super::speechrecognitionerrorevent::SpeechRecognitionErrorEvent;
use super::speechrecognitionevent::SpeechRecognitionEvent;
use super::speechrecognitionresult::SpeechRecognitionResult;
use super::speechrecognitionresultlist::SpeechRecognitionResultList;
use crate::dom::bindings::codegen::Bindings::PermissionStatusBinding::{
    PermissionName, PermissionState,
};
use crate::dom::bindings::codegen::Bindings::WebSpeechBinding::{
    AvailabilityStatus, SpeechRecognitionErrorCode, SpeechRecognitionErrorEventInit,
    SpeechRecognitionErrorEventMethods, SpeechRecognitionEventInit, SpeechRecognitionEventMethods,
    SpeechRecognitionMethods, SpeechRecognitionOptions,
};
use crate::dom::bindings::codegen::Bindings::WindowBinding::Window_Binding::WindowMethods;
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::event::{Event, EventBubbles, EventCancelable};
use crate::dom::eventtarget::EventTarget;
use crate::dom::permission::permissions::{
    AsyncPermissionRequest, record_permission_request_result, request_permission_to_use_async,
};
use crate::dom::promise::{Promise, RootedPromise};
use crate::dom::window::Window;

static RECOGNIZER: Mutex<Option<Recognizer>> = Mutex::new(None);
type RecognitionError = (SpeechRecognitionErrorCode, &'static str);

struct Session {
    id: u64,
    control: Arc<CaptureControl>,
    capturing: bool,
    audio_started: bool,
}

#[dom_struct]
pub(crate) struct SpeechRecognition {
    eventtarget: EventTarget,
    lang: DomRefCell<TracedDOMString>,
    continuous: Cell<bool>,
    interim_results: Cell<bool>,
    unspoken_punctuation: Cell<bool>,
    max_alternatives: Cell<u32>,
    process_locally: Cell<bool>,
    #[no_trace]
    #[ignore_malloc_size_of = "Native speech capture state"]
    session: RefCell<Option<Session>>,
    next_id: Cell<u64>,
}

impl SpeechRecognition {
    fn fire(&self, cx: &mut JSContext, name: &'static str) {
        Event::new(
            cx,
            &self.global(),
            name.into(),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        )
        .fire(cx, self.upcast());
    }

    fn permission_decided(&self, cx: &mut JSContext, id: u64, state: PermissionState) {
        let global = self.global();
        let window = global.as_window();
        let Some(control) = self
            .session
            .borrow()
            .as_ref()
            .filter(|session| session.id == id)
            .map(|session| session.control.clone())
        else {
            return;
        };
        if control.abort.load(Ordering::Relaxed) {
            self.finish(
                cx,
                id,
                Err((
                    SpeechRecognitionErrorCode::Aborted,
                    "Recognition was aborted.",
                )),
            );
            return;
        }
        if control.stop.load(Ordering::Relaxed) {
            self.finish(
                cx,
                id,
                Err((
                    SpeechRecognitionErrorCode::No_speech,
                    "No speech was captured.",
                )),
            );
            return;
        }
        if state != PermissionState::Granted || !window.Document().is_fully_active() {
            self.finish(
                cx,
                id,
                Err((
                    SpeechRecognitionErrorCode::Not_allowed,
                    "Microphone access was denied.",
                )),
            );
            return;
        }

        self.session.borrow_mut().as_mut().unwrap().capturing = true;
        let tasks = global
            .task_manager()
            .dom_manipulation_task_source()
            .to_sendable();
        let recognition = Trusted::new(self);
        let source = tasks.clone();
        let receiver = recognition.clone();
        let started = move || {
            let recognition = recognition.clone();
            tasks.queue(task!(speech_audio_start: move |cx| {
                let recognition = recognition.root();
                if let Some(session) = recognition.session.borrow_mut().as_mut()
                    .filter(|session| session.id == id) {
                    session.audio_started = true;
                } else {
                    return;
                }
                recognition.fire(cx, "start");
                recognition.fire(cx, "audiostart");
            }));
        };

        let audio_end_source = source.clone();
        let audio_end_receiver = receiver.clone();
        let spawned = std::thread::Builder::new()
            .name("Web Speech recognition".into())
            .spawn(move || {
                let audio = audio::capture(&control, started);
                audio_end_source.queue(task!(speech_audio_end: move |cx| {
                    audio_end_receiver.root().audio_ended(cx, id);
                }));
                let result = match audio {
                    Ok(samples) => transcribe(samples, &control),
                    Err(error) => {
                        warn!("Speech microphone capture failed: {error}");
                        Err((
                            SpeechRecognitionErrorCode::Audio_capture,
                            "Could not capture microphone audio.",
                        ))
                    },
                };
                source.queue(task!(speech_recognition_result: move |cx| {
                    receiver.root().finish(cx, id, result);
                }));
            });
        if spawned.is_err() {
            self.finish(
                cx,
                id,
                Err((
                    SpeechRecognitionErrorCode::Audio_capture,
                    "Could not start microphone capture.",
                )),
            );
        }
    }

    fn audio_ended(&self, cx: &mut JSContext, id: u64) {
        if let Some(session) = self
            .session
            .borrow_mut()
            .as_mut()
            .filter(|session| session.id == id && session.audio_started)
        {
            session.audio_started = false;
        } else {
            return;
        }
        self.fire(cx, "audioend");
    }

    fn finish(&self, cx: &mut JSContext, id: u64, result: Result<String, RecognitionError>) {
        if self
            .session
            .borrow()
            .as_ref()
            .is_none_or(|session| session.id != id)
        {
            return;
        }
        let session = self.session.take().unwrap();
        let global = self.global();
        let window = global.as_window();
        if !window.Document().is_fully_active() {
            return;
        }
        if session.audio_started {
            self.fire(cx, "audioend");
        }
        let result = if session.control.abort.load(Ordering::Relaxed) {
            Err((
                SpeechRecognitionErrorCode::Aborted,
                "Recognition was aborted.",
            ))
        } else {
            result
        };
        match result {
            Ok(transcript) => {
                let alternative = SpeechRecognitionAlternative::new(cx, window, transcript.into());
                let result = SpeechRecognitionResult::new(cx, window, &alternative);
                let list = SpeechRecognitionResultList::new(cx, window, &result);
                let event = SpeechRecognitionEvent::Constructor(
                    cx,
                    window,
                    None,
                    "result".into(),
                    &SpeechRecognitionEventInit {
                        parent: Default::default(),
                        resultIndex: 0,
                        results: list,
                    },
                );
                event.upcast::<Event>().fire(cx, self.upcast());
            },
            Err((error, message)) => {
                let event = SpeechRecognitionErrorEvent::Constructor(
                    cx,
                    window,
                    None,
                    "error".into(),
                    &SpeechRecognitionErrorEventInit {
                        parent: Default::default(),
                        error,
                        message: message.into(),
                    },
                );
                event.upcast::<Event>().fire(cx, self.upcast());
            },
        }
        self.fire(cx, "end");
    }

    fn queue_finish(&self, id: u64, error: RecognitionError) {
        let recognition = Trusted::new(self);
        self.global()
            .task_manager()
            .dom_manipulation_task_source()
            .queue(task!(speech_recognition_ended: move |cx| {
                recognition.root().finish(cx, id, Err(error));
            }));
    }
}

fn transcribe(samples: Vec<f32>, control: &CaptureControl) -> Result<String, RecognitionError> {
    use SpeechRecognitionErrorCode::*;

    let unavailable = (
        Language_not_supported,
        "The local recognition model could not be loaded.",
    );
    let dir = model::model_dir().ok_or(unavailable)?;
    if samples.is_empty() {
        return Err((No_speech, "No speech was captured."));
    }
    let mut cached = RECOGNIZER.lock().map_err(|_| unavailable)?;
    if control.abort.load(Ordering::Relaxed) {
        return Err((Aborted, "Recognition was aborted."));
    }
    if cached.is_none() {
        *cached = Some(Recognizer::load(&dir).map_err(|error| {
            warn!("Could not load the speech recognizer: {error}");
            unavailable
        })?);
    }
    let transcript = cached
        .as_mut()
        .unwrap()
        .transcribe(samples)
        .map_err(|error| {
            warn!("Speech recognition failed: {error}");
            (Service_not_allowed, "Local recognition failed.")
        })?;
    if transcript.is_empty() {
        return Err((No_speech, "No speech was recognized."));
    }
    Ok(transcript)
}

fn language_pack_present(window: &Window, options: &SpeechRecognitionOptions) -> Fallible<bool> {
    let document = window.Document();
    if !document.is_fully_active() {
        return Err(Error::InvalidState(Some(
            "Speech recognition needs an active document.".into(),
        )));
    }
    let mut supported = !options.langs.is_empty();
    for lang in &options.langs {
        let lang = lang.to_string();
        if lang.parse::<LanguageIdentifier>().is_err() {
            return Err(Error::Syntax(Some(
                "Invalid speech recognition language tag.".into(),
            )));
        }
        supported &= model::supports_language(&lang);
    }
    Ok(supported
        && document.allows_permissions_policy_feature(PolicyFeature::OnDeviceSpeechRecognition)
        && model::recognizer_installed())
}

impl SpeechRecognitionMethods<crate::DomTypeHolder> for SpeechRecognition {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
    ) -> DomRoot<Self> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                eventtarget: EventTarget::new_inherited(),
                lang: DomRefCell::new(DOMString::new().traced()),
                continuous: Cell::new(false),
                interim_results: Cell::new(false),
                unspoken_punctuation: Cell::new(false),
                max_alternatives: Cell::new(1),
                process_locally: Cell::new(false),
                session: Default::default(),
                next_id: Cell::new(0),
            }),
            window,
            proto,
        )
    }

    fn Start(&self, _: &mut JSContext) -> Fallible<()> {
        use SpeechRecognitionErrorCode::*;
        if self.session.borrow().is_some() {
            return Err(Error::InvalidState(Some(
                "Speech recognition is already active.".into(),
            )));
        }

        let global = self.global();
        let window = global.as_window();
        let document = window.Document();
        if !document.is_fully_active() {
            return Err(Error::InvalidState(Some(
                "Speech recognition needs an active document.".into(),
            )));
        }
        let id = self.next_id.get().wrapping_add(1);
        self.next_id.set(id);
        let control = Arc::new(CaptureControl::default());
        self.session.replace(Some(Session {
            id,
            control: control.clone(),
            capturing: false,
            audio_started: false,
        }));
        if !window.has_transient_activation() {
            self.queue_finish(
                id,
                (
                    Not_allowed,
                    "Start recognition from a user gesture on an active page.",
                ),
            );
            return Ok(());
        }
        if !document.allows_permissions_policy_feature(PolicyFeature::OnDeviceSpeechRecognition)
            || !document.allowed_to_use_feature(PermissionName::Microphone)
        {
            self.queue_finish(id, (Not_allowed, "The document's Permissions Policy blocks local recognition or microphone access."));
            return Ok(());
        }
        if !model::supports_language(&self.Lang().to_string()) || !model::recognizer_installed() {
            self.queue_finish(
                id,
                (
                    Language_not_supported,
                    "The requested local recognition model is unavailable.",
                ),
            );
            return Ok(());
        }
        window.track_speech_capture(&control);
        let recognition = Trusted::new(self);
        let tasks = global
            .task_manager()
            .dom_manipulation_task_source()
            .to_sendable();
        let callback = GenericCallback::new(move |response| {
            let recognition = recognition.clone();
            tasks.queue(task!(speech_microphone_permission: move |cx| {
                let recognition = recognition.root();
                let state = record_permission_request_result(
                    PermissionName::Microphone,
                    &recognition.global(),
                    response.unwrap_or(AllowOrDeny::Deny),
                );
                recognition.permission_decided(cx, id, state);
            }));
        });
        let Ok(callback) = callback else {
            self.queue_finish(
                id,
                (Not_allowed, "Could not request microphone permission."),
            );
            return Ok(());
        };
        if let AsyncPermissionRequest::Settled(state) =
            request_permission_to_use_async(PermissionName::Microphone, &global, callback)
        {
            let receiver = Trusted::new(self);
            global.task_manager().dom_manipulation_task_source().queue(
                task!(speech_microphone_permission_settled: move |cx| {
                    receiver.root().permission_decided(cx, id, state);
                }),
            );
        }
        Ok(())
    }

    fn Stop(&self, _: &mut JSContext) {
        if let Some(session) = self.session.borrow().as_ref() {
            session.control.stop.store(true, Ordering::Relaxed);
            if !session.capturing {
                self.queue_finish(
                    session.id,
                    (
                        SpeechRecognitionErrorCode::No_speech,
                        "No speech was captured.",
                    ),
                );
            }
        }
    }

    fn Abort(&self, _: &mut JSContext) {
        if let Some(session) = self.session.borrow().as_ref() {
            session.control.abort.store(true, Ordering::Relaxed);
            self.queue_finish(
                session.id,
                (
                    SpeechRecognitionErrorCode::Aborted,
                    "Recognition was aborted.",
                ),
            );
        }
    }

    fn Available(
        realm: &mut CurrentRealm,
        window: &Window,
        options: &SpeechRecognitionOptions,
    ) -> RootedPromise {
        let promise = Promise::new_in_realm(realm);
        match language_pack_present(window, options) {
            Ok(true) => promise.resolve_native(realm, &AvailabilityStatus::Available),
            Ok(false) => promise.resolve_native(realm, &AvailabilityStatus::Unavailable),
            Err(error) => promise.reject_error(realm, error),
        }
        promise
    }

    fn Install(
        realm: &mut CurrentRealm,
        window: &Window,
        options: &SpeechRecognitionOptions,
    ) -> RootedPromise {
        let promise = Promise::new_in_realm(realm);
        match language_pack_present(window, options) {
            Ok(installed) => promise.resolve_native(realm, &installed),
            Err(error) => promise.reject_error(realm, error),
        }
        promise
    }

    fn Lang(&self) -> DOMString {
        self.lang.borrow().clone().root()
    }
    fn SetLang(&self, lang: DOMString) {
        *self.lang.borrow_mut() = lang.traced();
    }
    fn Continuous(&self) -> bool {
        self.continuous.get()
    }
    fn SetContinuous(&self, value: bool) {
        self.continuous.set(value);
    }
    fn InterimResults(&self) -> bool {
        self.interim_results.get()
    }
    fn SetInterimResults(&self, value: bool) {
        self.interim_results.set(value);
    }
    fn UnspokenPunctuation(&self) -> bool {
        self.unspoken_punctuation.get()
    }
    fn SetUnspokenPunctuation(&self, value: bool) {
        self.unspoken_punctuation.set(value);
    }
    fn MaxAlternatives(&self) -> u32 {
        self.max_alternatives.get()
    }
    fn SetMaxAlternatives(&self, value: u32) {
        self.max_alternatives.set(value);
    }
    fn ProcessLocally(&self) -> bool {
        self.process_locally.get()
    }
    fn SetProcessLocally(&self, value: bool) {
        self.process_locally.set(value);
    }

    event_handler!(audiostart, GetOnaudiostart, SetOnaudiostart);
    event_handler!(soundstart, GetOnsoundstart, SetOnsoundstart);
    event_handler!(speechstart, GetOnspeechstart, SetOnspeechstart);
    event_handler!(speechend, GetOnspeechend, SetOnspeechend);
    event_handler!(soundend, GetOnsoundend, SetOnsoundend);
    event_handler!(audioend, GetOnaudioend, SetOnaudioend);
    event_handler!(result, GetOnresult, SetOnresult);
    event_handler!(nomatch, GetOnnomatch, SetOnnomatch);
    event_handler!(error, GetOnerror, SetOnerror);
    event_handler!(start, GetOnstart, SetOnstart);
    event_handler!(end, GetOnend, SetOnend);
}
