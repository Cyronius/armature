/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::RTCSctpTransportBinding::{
    RTCSctpTransportMethods, RTCSctpTransportState,
};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::DomRoot;
use crate::dom::event::{Event, EventBubbles, EventCancelable};
use crate::dom::eventtarget::EventTarget;
use crate::dom::window::Window;

/// <https://www.w3.org/TR/webrtc/#rtcsctptransport-interface>
#[dom_struct]
pub(crate) struct RTCSctpTransport {
    eventtarget: EventTarget,
    state: Cell<RTCSctpTransportState>,
}

impl RTCSctpTransport {
    fn new_inherited() -> RTCSctpTransport {
        RTCSctpTransport {
            eventtarget: EventTarget::new_inherited(),
            state: Cell::new(RTCSctpTransportState::New),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
    ) -> DomRoot<RTCSctpTransport> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(RTCSctpTransport::new_inherited()),
            window,
            proto,
        )
    }

    pub(crate) fn set_state(&self, cx: &mut JSContext, state: RTCSctpTransportState) {
        if self.state.get() == state {
            return;
        }
        self.state.set(state);
        let event = Event::new(
            cx,
            &self.global(),
            Atom::from("statechange"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
    }
}

impl RTCSctpTransportMethods<crate::DomTypeHolder> for RTCSctpTransport {
    /// <https://www.w3.org/TR/webrtc/#dom-rtcsctptransport-state>
    fn State(&self) -> RTCSctpTransportState {
        self.state.get()
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcsctptransport-maxmessagesize>
    fn MaxMessageSize(&self) -> u32 {
        // Matches the data channel payloads webrtc-rs accepts.
        65_536
    }

    event_handler!(statechange, GetOnstatechange, SetOnstatechange);
}
