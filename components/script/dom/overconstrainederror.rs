/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// https://w3c.github.io/mediacapture-main/#overconstrainederror-interface

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::domstring::TracedDOMString;
use script_bindings::reflector::reflect_dom_object;
use script_bindings::str::DOMString;

use crate::dom::bindings::codegen::Bindings::OverconstrainedErrorBinding::OverconstrainedErrorMethods;
use crate::dom::bindings::root::DomRoot;
use crate::dom::domexception::DOMException;
use crate::dom::globalscope::GlobalScope;

#[dom_struct]
pub(crate) struct OverconstrainedError {
    domexception: DOMException,
    constraint: TracedDOMString,
}

impl OverconstrainedError {
    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        message: String,
        constraint: &str,
    ) -> DomRoot<OverconstrainedError> {
        reflect_dom_object(
            cx,
            Box::new(OverconstrainedError {
                domexception: DOMException::new_inherited(
                    DOMString::from(message),
                    DOMString::from("OverconstrainedError"),
                ),
                constraint: DOMString::from(constraint).traced(),
            }),
            global,
        )
    }
}

impl OverconstrainedErrorMethods<crate::DomTypeHolder> for OverconstrainedError {
    /// <https://w3c.github.io/mediacapture-main/#dom-overconstrainederror-constraint>
    fn Constraint(&self) -> DOMString {
        self.constraint.clone().root()
    }
}
