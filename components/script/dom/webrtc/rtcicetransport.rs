/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::RTCIceTransportBinding::{
    RTCIceTransportMethods, RTCIceTransportState,
};
use crate::dom::bindings::codegen::Bindings::RTCPeerConnectionBinding::RTCIceGatheringState;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::DomRoot;
use crate::dom::event::{Event, EventBubbles, EventCancelable};
use crate::dom::eventtarget::EventTarget;
use crate::dom::window::Window;

/// <https://www.w3.org/TR/webrtc/#rtcicetransport-interface>
#[dom_struct]
pub(crate) struct RTCIceTransport {
    eventtarget: EventTarget,
    state: Cell<RTCIceTransportState>,
    gathering_state: Cell<RTCIceGatheringState>,
}

impl RTCIceTransport {
    fn new_inherited() -> RTCIceTransport {
        RTCIceTransport {
            eventtarget: EventTarget::new_inherited(),
            state: Cell::new(RTCIceTransportState::New),
            gathering_state: Cell::new(RTCIceGatheringState::New),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
    ) -> DomRoot<RTCIceTransport> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(RTCIceTransport::new_inherited()),
            window,
            proto,
        )
    }

    pub(crate) fn set_state(&self, cx: &mut JSContext, state: RTCIceTransportState) {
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

    pub(crate) fn set_gathering_state(&self, cx: &mut JSContext, state: RTCIceGatheringState) {
        if self.gathering_state.get() == state {
            return;
        }
        self.gathering_state.set(state);
        let event = Event::new(
            cx,
            &self.global(),
            Atom::from("gatheringstatechange"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
    }
}

impl RTCIceTransportMethods<crate::DomTypeHolder> for RTCIceTransport {
    /// <https://www.w3.org/TR/webrtc/#dom-rtcicetransport-state>
    fn State(&self) -> RTCIceTransportState {
        self.state.get()
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcicetransport-gatheringstate>
    fn GatheringState(&self) -> RTCIceGatheringState {
        self.gathering_state.get()
    }

    event_handler!(statechange, GetOnstatechange, SetOnstatechange);
    event_handler!(
        gatheringstatechange,
        GetOngatheringstatechange,
        SetOngatheringstatechange
    );
}
