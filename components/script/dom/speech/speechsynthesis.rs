/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::cell::DomRefCell;
use script_bindings::inheritance::Castable;
use script_bindings::reflector::reflect_dom_object;

use super::audio::{self, PlaybackControl};
use super::model::{self, Voice};
use super::speechsynthesiserrorevent::SpeechSynthesisErrorEvent;
use super::speechsynthesisevent::SpeechSynthesisEvent;
use super::speechsynthesisutterance::SpeechSynthesisUtterance;
use super::speechsynthesisvoice::SpeechSynthesisVoice;
use crate::dom::bindings::codegen::Bindings::WebSpeechBinding::{
    SpeechSynthesisErrorCode, SpeechSynthesisErrorEventInit, SpeechSynthesisErrorEventMethods,
    SpeechSynthesisEventInit, SpeechSynthesisEventMethods, SpeechSynthesisMethods,
    SpeechSynthesisUtteranceMethods,
};
use crate::dom::bindings::codegen::Bindings::WindowBinding::Window_Binding::WindowMethods;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot, MutNullableDom};
use crate::dom::event::Event;
use crate::dom::eventtarget::EventTarget;
use crate::dom::window::Window;

static VOICE: Mutex<Option<Voice>> = Mutex::new(None);

struct Playback {
    id: u64,
    control: Arc<PlaybackControl>,
    started: Option<Instant>,
}

#[dom_struct]
pub(crate) struct SpeechSynthesis {
    eventtarget: EventTarget,
    queue: DomRefCell<Vec<Dom<SpeechSynthesisUtterance>>>,
    voice: MutNullableDom<SpeechSynthesisVoice>,
    #[no_trace]
    #[ignore_malloc_size_of = "Native speech playback state"]
    active: RefCell<Option<Playback>>,
    paused: Cell<bool>,
    next_id: Cell<u64>,
}

impl SpeechSynthesis {
    pub(crate) fn new(cx: &mut JSContext, window: &Window) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                eventtarget: EventTarget::new_inherited(),
                queue: Default::default(),
                voice: Default::default(),
                active: Default::default(),
                paused: Cell::new(false),
                next_id: Cell::new(0),
            }),
            window,
        )
    }

    pub(crate) fn shutdown(&self) {
        if let Some(playback) = self.active.take() {
            playback.control.cancelled.store(true, Ordering::Relaxed);
        }
        self.queue.borrow_mut().clear();
        self.paused.set(false);
    }

    fn head(&self) -> Option<DomRoot<SpeechSynthesisUtterance>> {
        self.queue
            .borrow()
            .first()
            .map(|item| DomRoot::from_ref(&**item))
    }

    fn dispatch(
        &self,
        cx: &mut JSContext,
        utterance: &SpeechSynthesisUtterance,
        name: &'static str,
        elapsed: f32,
        error: Option<SpeechSynthesisErrorCode>,
    ) {
        let global = self.global();
        let window = global.as_window();
        let init = SpeechSynthesisEventInit {
            parent: Default::default(),
            charIndex: if name == "end" {
                utterance.Text().to_string().encode_utf16().count() as u32
            } else {
                0
            },
            charLength: 0,
            elapsedTime: Finite::wrap(elapsed),
            name: "".into(),
            utterance: DomRoot::from_ref(utterance),
        };
        if let Some(error) = error {
            let event = SpeechSynthesisErrorEvent::Constructor(
                cx,
                window,
                None,
                "error".into(),
                &SpeechSynthesisErrorEventInit {
                    parent: init,
                    error,
                },
            );
            event.upcast::<Event>().fire(cx, utterance.upcast());
        } else {
            let event = SpeechSynthesisEvent::Constructor(cx, window, None, name.into(), &init);
            event.upcast::<Event>().fire(cx, utterance.upcast());
        }
    }

    fn start_next(&self) {
        if self.paused.get() || self.active.borrow().is_some() {
            return;
        }
        let Some(utterance) = self.head() else {
            return;
        };
        let id = self.next_id.get().wrapping_add(1);
        self.next_id.set(id);
        let control = Arc::new(PlaybackControl::default());
        self.active.replace(Some(Playback {
            id,
            started: None,
            control: control.clone(),
        }));

        let text = utterance.Text().to_string();
        let lang = utterance.Lang().to_string();
        let volume = *utterance.Volume();
        let rate = *utterance.Rate();
        let window = self.global();
        let task_source = window
            .task_manager()
            .dom_manipulation_task_source()
            .to_sendable();
        let synthesis = Trusted::new(self);
        let result_source = task_source.clone();
        let result_synthesis = synthesis.clone();

        let spawned = std::thread::Builder::new()
            .name("Web Speech synthesis".into())
            .spawn(move || {
                let start = move || {
                    let synthesis = synthesis.clone();
                    task_source.queue(task!(speech_synthesis_started: move |cx| {
                        synthesis.root().started(cx, id);
                    }));
                };
                let outcome = run_synthesis(&text, &lang, rate, volume, &control, start);
                result_source.queue(task!(speech_synthesis_finished: move |cx| {
                    result_synthesis.root().finished(cx, id, outcome.err());
                }));
            });
        if spawned.is_err() {
            let task_manager = window.task_manager();
            let source = task_manager.dom_manipulation_task_source();
            let synthesis = Trusted::new(self);
            source.queue(task!(speech_synthesis_worker_failed: move |cx| {
                synthesis.root().finished(cx, id, Some(SpeechSynthesisErrorCode::Synthesis_failed));
            }));
        }
    }

    fn started(&self, cx: &mut JSContext, id: u64) {
        if let Some(playback) = self.active.borrow_mut().as_mut().filter(|p| p.id == id) {
            playback.started = Some(Instant::now());
        } else {
            return;
        }
        if let Some(utterance) = self.head() {
            self.dispatch(cx, &utterance, "start", 0.0, None);
        }
    }

    fn finished(&self, cx: &mut JSContext, id: u64, error: Option<SpeechSynthesisErrorCode>) {
        if self
            .active
            .borrow()
            .as_ref()
            .is_none_or(|playback| playback.id != id)
        {
            return;
        }
        let elapsed = self
            .active
            .take()
            .and_then(|playback| playback.started)
            .map_or(0.0, |started| started.elapsed().as_secs_f32());
        if let Some(utterance) = self.head() {
            self.queue.borrow_mut().remove(0);
            self.dispatch(cx, &utterance, "end", elapsed, error);
        }
        self.start_next();
    }

    fn set_paused(&self, cx: &mut JSContext, paused: bool) {
        if self.paused.replace(paused) == paused {
            return;
        }
        let started = self.active.borrow().as_ref().and_then(|playback| {
            playback.control.paused.store(paused, Ordering::Relaxed);
            playback.started
        });
        if let Some(started) = started
            && let Some(utterance) = self.head()
        {
            let event = if paused { "pause" } else { "resume" };
            self.dispatch(cx, &utterance, event, started.elapsed().as_secs_f32(), None);
        }
        if !paused {
            self.start_next();
        }
    }
}

fn run_synthesis(
    text: &str,
    lang: &str,
    rate: f32,
    volume: f32,
    control: &PlaybackControl,
    on_start: impl FnOnce(),
) -> Result<(), SpeechSynthesisErrorCode> {
    use SpeechSynthesisErrorCode::*;

    if !model::supports_language(lang) {
        return Err(Language_unavailable);
    }
    if text.len() > 4096 {
        return Err(Text_too_long);
    }
    let dir = model::model_dir()
        .filter(|_| model::voice_installed())
        .ok_or(Synthesis_unavailable)?;
    let (samples, sample_rate) = {
        let mut cached_voice = VOICE.lock().map_err(|_| Synthesis_failed)?;
        if control.cancelled.load(Ordering::Relaxed) {
            return Ok(());
        }
        if cached_voice.is_none() {
            *cached_voice = Some(Voice::load(&dir).map_err(|error| {
                warn!("Could not load the speech voice: {error}");
                Synthesis_unavailable
            })?);
        }
        let voice = cached_voice.as_mut().unwrap();
        let samples = voice.synthesize(text, rate).map_err(|error| {
            warn!("Speech synthesis failed: {error}");
            Synthesis_failed
        })?;
        (samples, voice.sample_rate())
    };
    audio::play(&samples, sample_rate, volume, control, on_start).map_err(|error| {
        warn!("Speech playback failed: {error}");
        Audio_hardware
    })
}

impl SpeechSynthesisMethods<crate::DomTypeHolder> for SpeechSynthesis {
    fn Pending(&self) -> bool {
        let speaking = usize::from(self.Speaking());
        self.queue.borrow().len() > speaking
    }

    fn Speaking(&self) -> bool {
        self.active
            .borrow()
            .as_ref()
            .is_some_and(|playback| playback.started.is_some())
    }

    fn Paused(&self) -> bool {
        self.paused.get()
    }

    fn Speak(&self, cx: &mut JSContext, utterance: &SpeechSynthesisUtterance) {
        let global = self.global();
        let window = global.as_window();
        if !window.Document().is_fully_active() || !window.has_sticky_activation() {
            self.dispatch(
                cx,
                utterance,
                "error",
                0.0,
                Some(SpeechSynthesisErrorCode::Not_allowed),
            );
            return;
        }
        self.queue.borrow_mut().push(Dom::from_ref(utterance));
        self.start_next();
    }

    fn Cancel(&self, cx: &mut JSContext) {
        let active_started = self.active.take().and_then(|playback| {
            playback.control.cancelled.store(true, Ordering::Relaxed);
            playback.started
        });
        let utterances: Vec<_> = self
            .queue
            .borrow()
            .iter()
            .map(|item| DomRoot::from_ref(&**item))
            .collect();
        self.queue.borrow_mut().clear();
        for (index, utterance) in utterances.iter().enumerate() {
            let (error, elapsed) = match (index, active_started) {
                (0, Some(started)) => (
                    SpeechSynthesisErrorCode::Interrupted,
                    started.elapsed().as_secs_f32(),
                ),
                _ => (SpeechSynthesisErrorCode::Canceled, 0.0),
            };
            self.dispatch(cx, utterance, "error", elapsed, Some(error));
        }
    }

    fn Pause(&self, cx: &mut JSContext) {
        self.set_paused(cx, true);
    }

    fn Resume(&self, cx: &mut JSContext) {
        self.set_paused(cx, false);
    }

    fn GetVoices(&self, cx: &mut JSContext) -> Vec<DomRoot<SpeechSynthesisVoice>> {
        if !model::voice_installed() {
            return Vec::new();
        }
        vec![
            self.voice
                .or_init(|| SpeechSynthesisVoice::new(cx, self.global().as_window())),
        ]
    }

    event_handler!(voiceschanged, GetOnvoiceschanged, SetOnvoiceschanged);
}
