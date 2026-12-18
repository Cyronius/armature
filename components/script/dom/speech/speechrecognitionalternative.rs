/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::domstring::TracedDOMString;
use script_bindings::reflector::{Reflector, reflect_dom_object};

use crate::dom::bindings::codegen::Bindings::WebSpeechBinding::SpeechRecognitionAlternativeMethods;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct SpeechRecognitionAlternative {
    reflector: Reflector,
    transcript: TracedDOMString,
}

impl SpeechRecognitionAlternative {
    pub(super) fn new(cx: &mut JSContext, window: &Window, transcript: DOMString) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector: Reflector::new(),
                transcript: transcript.traced(),
            }),
            window,
        )
    }
}

impl SpeechRecognitionAlternativeMethods<crate::DomTypeHolder> for SpeechRecognitionAlternative {
    fn Transcript(&self) -> DOMString {
        self.transcript.clone().root()
    }

    fn Confidence(&self) -> Finite<f32> {
        // The greedy CTC decoder has no calibrated confidence score.
        Finite::wrap(0.0)
    }
}
