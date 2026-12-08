/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::domstring::TracedDOMString;
use script_bindings::reflector::reflect_dom_object_with_proto;

use crate::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::dom::bindings::codegen::Bindings::WebSpeechBinding::{
    SpeechRecognitionErrorCode, SpeechRecognitionErrorEventInit, SpeechRecognitionErrorEventMethods,
};
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct SpeechRecognitionErrorEvent {
    event: Event,
    error: SpeechRecognitionErrorCode,
    message: TracedDOMString,
}

impl SpeechRecognitionErrorEventMethods<crate::DomTypeHolder> for SpeechRecognitionErrorEvent {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &SpeechRecognitionErrorEventInit,
    ) -> DomRoot<Self> {
        let event = Event::new_inherited();
        event.init_event(type_.into(), init.parent.bubbles, init.parent.cancelable);
        event.set_composed(init.parent.composed);
        reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                event,
                error: init.error,
                message: init.message.clone().traced(),
            }),
            window,
            proto,
        )
    }

    fn Error(&self) -> SpeechRecognitionErrorCode {
        self.error
    }

    fn Message(&self) -> DOMString {
        self.message.clone().root()
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
