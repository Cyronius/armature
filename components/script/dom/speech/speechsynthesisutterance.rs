/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::cell::DomRefCell;
use script_bindings::domstring::TracedDOMString;
use script_bindings::reflector::reflect_dom_object_with_proto;

use super::speechsynthesisvoice::SpeechSynthesisVoice;
use crate::dom::bindings::codegen::Bindings::WebSpeechBinding::SpeechSynthesisUtteranceMethods;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::root::{DomRoot, MutNullableDom};
use crate::dom::bindings::str::DOMString;
use crate::dom::eventtarget::EventTarget;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct SpeechSynthesisUtterance {
    eventtarget: EventTarget,
    text: DomRefCell<TracedDOMString>,
    lang: DomRefCell<TracedDOMString>,
    voice: MutNullableDom<SpeechSynthesisVoice>,
    volume: Cell<f32>,
    rate: Cell<f32>,
    pitch: Cell<f32>,
}

impl SpeechSynthesisUtteranceMethods<crate::DomTypeHolder> for SpeechSynthesisUtterance {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        text: DOMString,
    ) -> DomRoot<Self> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                eventtarget: EventTarget::new_inherited(),
                text: DomRefCell::new(text.traced()),
                lang: DomRefCell::new(DOMString::new().traced()),
                voice: Default::default(),
                volume: Cell::new(1.0),
                rate: Cell::new(1.0),
                pitch: Cell::new(1.0),
            }),
            window,
            proto,
        )
    }

    fn Text(&self) -> DOMString {
        self.text.borrow().clone().root()
    }

    fn SetText(&self, text: DOMString) {
        *self.text.borrow_mut() = text.traced();
    }

    fn Lang(&self) -> DOMString {
        self.lang.borrow().clone().root()
    }

    fn SetLang(&self, lang: DOMString) {
        *self.lang.borrow_mut() = lang.traced();
    }

    fn GetVoice(&self) -> Option<DomRoot<SpeechSynthesisVoice>> {
        self.voice.get()
    }

    fn SetVoice(&self, voice: Option<&SpeechSynthesisVoice>) {
        self.voice.set(voice);
    }

    fn Volume(&self) -> Finite<f32> {
        Finite::wrap(self.volume.get())
    }

    fn SetVolume(&self, volume: Finite<f32>) {
        self.volume.set((*volume).clamp(0.0, 1.0));
    }

    fn Rate(&self) -> Finite<f32> {
        Finite::wrap(self.rate.get())
    }

    fn SetRate(&self, rate: Finite<f32>) {
        self.rate.set((*rate).clamp(0.1, 10.0));
    }

    fn Pitch(&self) -> Finite<f32> {
        Finite::wrap(self.pitch.get())
    }

    fn SetPitch(&self, pitch: Finite<f32>) {
        self.pitch.set((*pitch).clamp(0.0, 2.0));
    }

    event_handler!(start, GetOnstart, SetOnstart);
    event_handler!(end, GetOnend, SetOnend);
    event_handler!(error, GetOnerror, SetOnerror);
    event_handler!(pause, GetOnpause, SetOnpause);
    event_handler!(resume, GetOnresume, SetOnresume);
    event_handler!(mark, GetOnmark, SetOnmark);
    event_handler!(boundary, GetOnboundary, SetOnboundary);
}
