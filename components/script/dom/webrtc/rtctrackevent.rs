/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::{HandleObject, MutableHandleValue};
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::EventBinding::Event_Binding::EventMethods;
use crate::dom::bindings::codegen::Bindings::RTCTrackEventBinding::{self, RTCTrackEventMethods};
use crate::dom::bindings::error::Fallible;
use crate::dom::bindings::frozenarray::CachedFrozenArray;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::mediastream::MediaStream;
use crate::dom::mediastreamtrack::MediaStreamTrack;
use crate::dom::rtcrtpreceiver::RTCRtpReceiver;
use crate::dom::rtcrtptransceiver::RTCRtpTransceiver;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct RTCTrackEvent {
    event: Event,
    track: Dom<MediaStreamTrack>,
    receiver: Dom<RTCRtpReceiver>,
    transceiver: Dom<RTCRtpTransceiver>,
    streams: Vec<Dom<MediaStream>>,
    #[ignore_malloc_size_of = "Defined in rust-mozjs"]
    frozen_streams: CachedFrozenArray,
}

impl RTCTrackEvent {
    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: Atom,
        init: &RTCTrackEventBinding::RTCTrackEventInit,
    ) -> DomRoot<Self> {
        let event = reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                event: Event::new_inherited(),
                track: Dom::from_ref(&*init.track),
                receiver: Dom::from_ref(&*init.receiver),
                transceiver: Dom::from_ref(&*init.transceiver),
                streams: init
                    .streams
                    .iter()
                    .map(|stream| Dom::from_ref(&**stream))
                    .collect(),
                frozen_streams: CachedFrozenArray::new(),
            }),
            window,
            proto,
        );
        event
            .upcast::<Event>()
            .init_event(type_, init.parent.bubbles, init.parent.cancelable);
        event.upcast::<Event>().set_composed(init.parent.composed);
        event
    }
}

impl RTCTrackEventMethods<crate::DomTypeHolder> for RTCTrackEvent {
    /// <https://w3c.github.io/webrtc-pc/#dom-rtctrackevent-constructor>
    fn Constructor(
        cx: &mut js::context::JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &RTCTrackEventBinding::RTCTrackEventInit,
    ) -> Fallible<DomRoot<RTCTrackEvent>> {
        Ok(RTCTrackEvent::new(
            cx,
            window,
            proto,
            Atom::from(type_),
            init,
        ))
    }

    fn Receiver(&self) -> DomRoot<RTCRtpReceiver> {
        DomRoot::from_ref(&*self.receiver)
    }

    fn Transceiver(&self) -> DomRoot<RTCRtpTransceiver> {
        DomRoot::from_ref(&*self.transceiver)
    }

    fn Streams(&self, cx: &mut JSContext, retval: MutableHandleValue) {
        self.frozen_streams.get_or_init(
            cx,
            || {
                self.streams
                    .iter()
                    .map(|stream| DomRoot::from_ref(&**stream))
                    .collect::<Vec<_>>()
            },
            retval,
        );
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtctrackevent-track>
    fn Track(&self) -> DomRoot<MediaStreamTrack> {
        DomRoot::from_ref(&*self.track)
    }

    /// <https://dom.spec.whatwg.org/#dom-event-istrusted>
    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
