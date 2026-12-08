/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::reflector::{Reflector, reflect_dom_object};

use super::model::{LANGUAGE, VOICE, VOICE_URI};
use crate::dom::bindings::codegen::Bindings::WebSpeechBinding::SpeechSynthesisVoiceMethods;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct SpeechSynthesisVoice {
    reflector: Reflector,
}

impl SpeechSynthesisVoice {
    pub(super) fn new(cx: &mut JSContext, window: &Window) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector: Reflector::new(),
            }),
            window,
        )
    }
}

impl SpeechSynthesisVoiceMethods<crate::DomTypeHolder> for SpeechSynthesisVoice {
    fn VoiceURI(&self) -> DOMString {
        VOICE_URI.into()
    }

    fn Name(&self) -> DOMString {
        VOICE.into()
    }

    fn Lang(&self) -> DOMString {
        LANGUAGE.into()
    }

    fn LocalService(&self) -> bool {
        true
    }

    fn Default(&self) -> bool {
        true
    }
}
