/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::domstring::TracedDOMString;
use script_bindings::like::Maplike;
use script_bindings::reflector::{Reflector, reflect_dom_object};

use crate::dom::audio::audioparam::AudioParam;
use crate::dom::bindings::codegen::Bindings::AudioParamMapBinding::AudioParamMapMethods;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct AudioParamMap {
    reflector: Reflector,
    entries: Vec<(TracedDOMString, Dom<AudioParam>)>,
}

impl AudioParamMap {
    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        entries: Vec<(DOMString, DomRoot<AudioParam>)>,
    ) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector: Reflector::new(),
                entries: entries
                    .iter()
                    .map(|(key, value)| (key.clone().traced(), Dom::from_ref(&**value)))
                    .collect(),
            }),
            window,
        )
    }
}

impl AudioParamMapMethods<crate::DomTypeHolder> for AudioParamMap {
    fn Size(&self) -> u32 {
        self.entries.len() as u32
    }
}

impl Maplike for AudioParamMap {
    type Key = DOMString;
    type Value = DomRoot<AudioParam>;

    fn get_index(&self, _: &mut JSContext, index: u32) -> Option<(DOMString, DomRoot<AudioParam>)> {
        self.entries
            .get(index as usize)
            .map(|(key, value)| (key.clone().root(), DomRoot::from_ref(&**value)))
    }

    fn get(&self, _: &mut JSContext, key: DOMString) -> Option<DomRoot<AudioParam>> {
        self.entries
            .iter()
            .find(|(name, _)| name.clone().root() == key)
            .map(|(_, value)| DomRoot::from_ref(&**value))
    }

    fn size(&self, _: &mut JSContext) -> u32 {
        self.entries.len() as u32
    }

    fn has(&self, cx: &mut JSContext, key: DOMString) -> bool {
        self.get(cx, key).is_some()
    }

    fn set(&self, _: &mut JSContext, _: DOMString, _: DomRoot<AudioParam>) {
        unreachable!("AudioParamMap is read-only")
    }

    fn delete(&self, _: &mut JSContext, _: DOMString) -> bool {
        unreachable!("AudioParamMap is read-only")
    }

    fn clear(&self, _: &mut JSContext) {
        unreachable!("AudioParamMap is read-only")
    }
}
