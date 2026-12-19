/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::jsval::UndefinedValue;
use js::realm::CurrentRealm;
use js::rust::HandleObject;
use script_bindings::reflector::{Reflector, reflect_dom_object_with_proto};

use crate::dom::abortsignal::AbortAlgorithm;
use crate::dom::bindings::codegen::Bindings::AbortSignalBinding::AbortSignalMethods;
use crate::dom::bindings::codegen::Bindings::EyeDropperBinding::{
    ColorSelectionOptions, EyeDropperMethods,
};
use crate::dom::bindings::root::DomRoot;
use crate::dom::globalscope::GlobalScope;
use crate::dom::observable::observable::ObservableAbortAlgorithm;
use crate::dom::promise::{Promise, RootedPromise};
use crate::dom::window::Window;

/// <https://wicg.github.io/eyedropper-api/>
#[dom_struct]
pub(crate) struct EyeDropper {
    reflector_: Reflector,
}

impl EyeDropper {
    fn new_inherited() -> EyeDropper {
        EyeDropper {
            reflector_: Reflector::new(),
        }
    }

    pub(crate) fn new_with_proto(
        cx: &mut JSContext,
        global: &GlobalScope,
        proto: Option<HandleObject>,
    ) -> DomRoot<EyeDropper> {
        reflect_dom_object_with_proto(cx, Box::new(EyeDropper::new_inherited()), global, proto)
    }
}

impl EyeDropperMethods<crate::DomTypeHolder> for EyeDropper {
    fn Constructor(
        cx: &mut JSContext,
        global: &Window,
        proto: Option<HandleObject>,
    ) -> DomRoot<EyeDropper> {
        EyeDropper::new_with_proto(cx, global.as_global_scope(), proto)
    }

    fn Open(&self, realm: &mut CurrentRealm, options: &ColorSelectionOptions) -> RootedPromise {
        let promise = Promise::new_in_realm(realm);

        // Arm the abort path if the options dict carries a signal. Servo has no eye
        // tracking hardware, so the only concretely observable behavior of `open` is
        // the abort one: when the given signal aborts, `open`'s promise rejects with
        // the signal's abort reason (an "AbortError" DOMException when none was given).
        if let Some(signal) = &options.signal {
            if signal.aborted() {
                // The signal is already aborted: reject immediately with its reason.
                rooted!(&in(realm) let mut reason = UndefinedValue());
                signal.Reason(reason.handle_mut());
                promise.reject(realm, reason.handle());
            } else {
                // Otherwise, register an abort algorithm that rejects the promise with the
                // abort reason when the signal aborts.
                signal.add(&AbortAlgorithm::Observable(
                    ObservableAbortAlgorithm::RejectPromise(promise.to_traced()),
                ));
            }
        }

        promise
    }
}
