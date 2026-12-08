/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::reflector::{Reflector, reflect_dom_object};

use super::speechrecognitionalternative::SpeechRecognitionAlternative;
use crate::dom::bindings::codegen::Bindings::SpeechRecognitionResultBinding::SpeechRecognitionResultMethods;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct SpeechRecognitionResult {
    reflector: Reflector,
    item: Dom<SpeechRecognitionAlternative>,
}

impl SpeechRecognitionResult {
    pub(super) fn new(
        cx: &mut JSContext,
        window: &Window,
        item: &SpeechRecognitionAlternative,
    ) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector: Reflector::new(),
                item: Dom::from_ref(item),
            }),
            window,
        )
    }
}

impl SpeechRecognitionResultMethods<crate::DomTypeHolder> for SpeechRecognitionResult {
    fn Length(&self) -> u32 {
        1
    }

    fn Item(&self, index: u32) -> Option<DomRoot<SpeechRecognitionAlternative>> {
        self.IndexedGetter(index)
    }

    fn IndexedGetter(&self, index: u32) -> Option<DomRoot<SpeechRecognitionAlternative>> {
        (index == 0).then(|| self.item.as_rooted())
    }

    fn IsFinal(&self) -> bool {
        true
    }
}
