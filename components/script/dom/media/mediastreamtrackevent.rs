/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::inheritance::Castable;
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::EventBinding::Event_Binding::EventMethods;
use crate::dom::bindings::codegen::Bindings::EventBinding::EventInit;
use crate::dom::bindings::codegen::Bindings::MediaStreamTrackEventBinding::{
    MediaStreamTrackEventInit, MediaStreamTrackEventMethods,
};
use crate::dom::bindings::error::Fallible;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::mediastreamtrack::MediaStreamTrack;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct MediaStreamTrackEvent {
    event: Event,
    track: Dom<MediaStreamTrack>,
}

impl MediaStreamTrackEvent {
    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        name: Atom,
        flags: &EventInit,
        track: &MediaStreamTrack,
    ) -> DomRoot<Self> {
        let event = reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                event: Event::new_inherited(),
                track: Dom::from_ref(track),
            }),
            window,
            proto,
        );
        let base = event.upcast::<Event>();
        base.init_event(name, flags.bubbles, flags.cancelable);
        base.set_composed(flags.composed);
        event
    }
}

impl MediaStreamTrackEventMethods<crate::DomTypeHolder> for MediaStreamTrackEvent {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        name: DOMString,
        init: &MediaStreamTrackEventInit,
    ) -> Fallible<DomRoot<Self>> {
        Ok(Self::new(
            cx,
            window,
            proto,
            name.into(),
            &init.parent,
            &init.track,
        ))
    }

    fn Track(&self) -> DomRoot<MediaStreamTrack> {
        DomRoot::from_ref(&*self.track)
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
