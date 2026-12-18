/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::reflector::reflect_dom_object_with_proto;

use super::speechrecognitionresultlist::SpeechRecognitionResultList;
use crate::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::dom::bindings::codegen::Bindings::WebSpeechBinding::{
    SpeechRecognitionEventInit, SpeechRecognitionEventMethods,
};
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct SpeechRecognitionEvent {
    event: Event,
    result_index: u32,
    results: Dom<SpeechRecognitionResultList>,
}

impl SpeechRecognitionEventMethods<crate::DomTypeHolder> for SpeechRecognitionEvent {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &SpeechRecognitionEventInit,
    ) -> DomRoot<Self> {
        let event = Event::new_inherited();
        event.init_event(type_.into(), init.parent.bubbles, init.parent.cancelable);
        event.set_composed(init.parent.composed);
        reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                event,
                result_index: init.resultIndex,
                results: Dom::from_ref(&init.results),
            }),
            window,
            proto,
        )
    }

    fn ResultIndex(&self) -> u32 {
        self.result_index
    }

    fn Results(&self) -> DomRoot<SpeechRecognitionResultList> {
        DomRoot::from_ref(&self.results)
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
