/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::reflector::{Reflector, reflect_dom_object};

use crate::dom::bindings::codegen::Bindings::AudioSinkInfoBinding::{
    AudioSinkInfoMethods, AudioSinkType,
};
use crate::dom::bindings::root::DomRoot;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct AudioSinkInfo {
    reflector: Reflector,
}

impl AudioSinkInfo {
    pub(crate) fn new(cx: &mut JSContext, window: &Window) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector: Reflector::new(),
            }),
            window,
        )
    }
}

impl AudioSinkInfoMethods<crate::DomTypeHolder> for AudioSinkInfo {
    fn Type(&self) -> AudioSinkType {
        AudioSinkType::None
    }
}
