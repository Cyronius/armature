/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::RTCDtlsTransportBinding::{
    RTCDtlsTransportMethods, RTCDtlsTransportState,
};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::event::{Event, EventBubbles, EventCancelable};
use crate::dom::eventtarget::EventTarget;
use crate::dom::rtcicetransport::RTCIceTransport;
use crate::dom::window::Window;

/// <https://www.w3.org/TR/webrtc/#rtcdtlstransport-interface>
#[dom_struct]
pub(crate) struct RTCDtlsTransport {
    eventtarget: EventTarget,
    state: Cell<RTCDtlsTransportState>,
    transport: Dom<RTCIceTransport>,
}

impl RTCDtlsTransport {
    fn new_inherited(transport: &RTCIceTransport) -> RTCDtlsTransport {
        RTCDtlsTransport {
            eventtarget: EventTarget::new_inherited(),
            state: Cell::new(RTCDtlsTransportState::New),
            transport: Dom::from_ref(transport),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        transport: &RTCIceTransport,
    ) -> DomRoot<RTCDtlsTransport> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(RTCDtlsTransport::new_inherited(transport)),
            window,
            proto,
        )
    }

    pub(crate) fn set_state(&self, cx: &mut JSContext, state: RTCDtlsTransportState) {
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

impl RTCDtlsTransportMethods<crate::DomTypeHolder> for RTCDtlsTransport {
    /// <https://www.w3.org/TR/webrtc/#dom-rtcdtlstransport-state>
    fn State(&self) -> RTCDtlsTransportState {
        self.state.get()
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcdtlstransport-transport>
    fn Transport(&self) -> DomRoot<RTCIceTransport> {
        DomRoot::from_ref(&*self.transport)
    }

    event_handler!(statechange, GetOnstatechange, SetOnstatechange);
}
