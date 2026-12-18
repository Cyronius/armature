/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

use crate::dom::audio::audiobuffer::AudioBuffer;
use crate::dom::bindings::codegen::Bindings::AudioProcessingEventBinding::{
    AudioProcessingEventInit, AudioProcessingEventMethods,
};
use crate::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct AudioProcessingEvent {
    event: Event,
    playback_time: f64,
    input_buffer: Dom<AudioBuffer>,
    output_buffer: Dom<AudioBuffer>,
}

impl AudioProcessingEvent {
    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: Atom,
        init: &AudioProcessingEventInit,
    ) -> DomRoot<Self> {
        let event = Box::new(Self {
            event: Event::new_inherited(),
            playback_time: *init.playbackTime,
            input_buffer: Dom::from_ref(&init.inputBuffer),
            output_buffer: Dom::from_ref(&init.outputBuffer),
        });
        let event = reflect_dom_object_with_proto(cx, event, window, proto);
        event
            .upcast::<Event>()
            .init_event(type_, init.parent.bubbles, init.parent.cancelable);
        event.upcast::<Event>().set_composed(init.parent.composed);
        event
    }
}

impl AudioProcessingEventMethods<crate::DomTypeHolder> for AudioProcessingEvent {
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &AudioProcessingEventInit,
    ) -> DomRoot<Self> {
        Self::new(cx, window, proto, Atom::from(type_), init)
    }

    fn PlaybackTime(&self) -> Finite<f64> {
        Finite::wrap(self.playback_time)
    }

    fn InputBuffer(&self) -> DomRoot<AudioBuffer> {
        DomRoot::from_ref(&self.input_buffer)
    }

    fn OutputBuffer(&self) -> DomRoot<AudioBuffer> {
        DomRoot::from_ref(&self.output_buffer)
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
