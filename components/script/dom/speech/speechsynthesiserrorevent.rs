/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::reflector::reflect_dom_object_with_proto;

use super::speechsynthesisevent::SpeechSynthesisEvent;
use crate::dom::bindings::codegen::Bindings::WebSpeechBinding::{
    SpeechSynthesisErrorCode, SpeechSynthesisErrorEventInit, SpeechSynthesisErrorEventMethods,
    SpeechSynthesisEventMethods,
};
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct SpeechSynthesisErrorEvent {
    event: SpeechSynthesisEvent,
    error: SpeechSynthesisErrorCode,
}

impl SpeechSynthesisErrorEventMethods<crate::DomTypeHolder> for SpeechSynthesisErrorEvent {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &SpeechSynthesisErrorEventInit,
    ) -> DomRoot<Self> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                event: SpeechSynthesisEvent::new_inherited(type_, &init.parent),
                error: init.error,
            }),
            window,
            proto,
        )
    }

    fn Error(&self) -> SpeechSynthesisErrorCode {
        self.error
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
