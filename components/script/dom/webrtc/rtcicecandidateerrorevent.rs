/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::domstring::TracedDOMString;
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::dom::bindings::codegen::Bindings::RTCIceCandidateErrorEventBinding::{
    RTCIceCandidateErrorEventInit, RTCIceCandidateErrorEventMethods,
};
use crate::dom::bindings::error::Fallible;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct RTCIceCandidateErrorEvent {
    event: Event,
    address: Option<TracedDOMString>,
    port: u16,
    url: Option<TracedDOMString>,
    error_code: i32,
    error_text: Option<TracedDOMString>,
}

impl RTCIceCandidateErrorEvent {
    pub(crate) fn new_inherited(
        address: Option<DOMString>,
        port: u16,
        url: Option<DOMString>,
        error_code: i32,
        error_text: Option<DOMString>,
    ) -> RTCIceCandidateErrorEvent {
        RTCIceCandidateErrorEvent {
            event: Event::new_inherited(),
            address: address.map(|s| s.traced()),
            port,
            url: url.map(|s| s.traced()),
            error_code,
            error_text: error_text.map(|s| s.traced()),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        ty: Atom,
        address: Option<DOMString>,
        port: u16,
        url: Option<DOMString>,
        error_code: i32,
        error_text: Option<DOMString>,
    ) -> DomRoot<RTCIceCandidateErrorEvent> {
        Self::new_with_proto(
            cx, window, None, ty, address, port, url, error_code, error_text, true,
        )
    }

    fn new_with_proto(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        ty: Atom,
        address: Option<DOMString>,
        port: u16,
        url: Option<DOMString>,
        error_code: i32,
        error_text: Option<DOMString>,
        trusted: bool,
    ) -> DomRoot<RTCIceCandidateErrorEvent> {
        let e = reflect_dom_object_with_proto(
            cx,
            Box::new(RTCIceCandidateErrorEvent::new_inherited(
                address, port, url, error_code, error_text,
            )),
            window,
            proto,
        );
        let evt = e.upcast::<Event>();
        evt.init_event(ty, false, false);
        evt.set_trusted(trusted);
        e
    }
}

impl RTCIceCandidateErrorEventMethods<crate::DomTypeHolder> for RTCIceCandidateErrorEvent {
    /// <https://w3c.github.io/webrtc-pc/#dom-rtcicecandidateerrorevent-constructor>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        ty: DOMString,
        init: &RTCIceCandidateErrorEventInit,
    ) -> Fallible<DomRoot<RTCIceCandidateErrorEvent>> {
        Ok(RTCIceCandidateErrorEvent::new_with_proto(
            cx,
            window,
            proto,
            ty.into(),
            init.address.as_ref().and_then(|x| x.clone()),
            init.port,
            init.url.as_ref().and_then(|x| x.clone()),
            init.errorCode,
            init.errorText.as_ref().and_then(|x| x.clone()),
            false,
        ))
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcicecandidateerrorevent-address>
    fn GetAddress(&self) -> Option<DOMString> {
        self.address.clone().map(|s| s.root())
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcicecandidateerrorevent-port>
    fn Port(&self) -> u16 {
        self.port
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcicecandidateerrorevent-url>
    fn GetUrl(&self) -> Option<DOMString> {
        self.url.clone().map(|s| s.root())
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcicecandidateerrorevent-errorcode>
    fn ErrorCode(&self) -> i32 {
        self.error_code
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcicecandidateerrorevent-errortext>
    fn GetErrorText(&self) -> Option<DOMString> {
        self.error_text.clone().map(|s| s.root())
    }

    /// <https://dom.spec.whatwg.org/#dom-event-istrusted>
    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
