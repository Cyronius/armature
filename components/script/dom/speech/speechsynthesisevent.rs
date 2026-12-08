/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::domstring::TracedDOMString;
use script_bindings::reflector::reflect_dom_object_with_proto;

use super::speechsynthesisutterance::SpeechSynthesisUtterance;
use crate::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::dom::bindings::codegen::Bindings::WebSpeechBinding::{
    SpeechSynthesisEventInit, SpeechSynthesisEventMethods,
};
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct SpeechSynthesisEvent {
    event: Event,
    utterance: Dom<SpeechSynthesisUtterance>,
    char_index: u32,
    char_length: u32,
    elapsed_time: f32,
    name: TracedDOMString,
}

impl SpeechSynthesisEvent {
    pub(super) fn new_inherited(type_: DOMString, init: &SpeechSynthesisEventInit) -> Self {
        let event = Event::new_inherited();
        event.init_event(type_.into(), init.parent.bubbles, init.parent.cancelable);
        event.set_composed(init.parent.composed);
        Self {
            event,
            utterance: Dom::from_ref(&init.utterance),
            char_index: init.charIndex,
            char_length: init.charLength,
            elapsed_time: *init.elapsedTime,
            name: init.name.clone().traced(),
        }
    }
}

impl SpeechSynthesisEventMethods<crate::DomTypeHolder> for SpeechSynthesisEvent {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &SpeechSynthesisEventInit,
    ) -> DomRoot<Self> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(Self::new_inherited(type_, init)),
            window,
            proto,
        )
    }

    fn Utterance(&self) -> DomRoot<SpeechSynthesisUtterance> {
        DomRoot::from_ref(&self.utterance)
    }

    fn CharIndex(&self) -> u32 {
        self.char_index
    }

    fn CharLength(&self) -> u32 {
        self.char_length
    }

    fn ElapsedTime(&self) -> Finite<f32> {
        Finite::wrap(self.elapsed_time)
    }

    fn Name(&self) -> DOMString {
        self.name.clone().root()
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
