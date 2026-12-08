/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::cell::DomRefCell;
use script_bindings::reflector::{Reflector, reflect_dom_object};

use crate::dom::bindings::codegen::Bindings::RTCRtpReceiverBinding::RTCRtpReceiverMethods;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::globalscope::GlobalScope;
use crate::dom::mediastream::MediaStream;
use crate::dom::mediastreamtrack::MediaStreamTrack;

#[dom_struct]
pub(crate) struct RTCRtpReceiver {
    reflector_: Reflector,
    track: Dom<MediaStreamTrack>,
    associated_streams: DomRefCell<Vec<Dom<MediaStream>>>,
    receiving: Cell<bool>,
}

pub(crate) struct ReceiverStreamChanges {
    pub(crate) added: Vec<DomRoot<MediaStream>>,
    pub(crate) removed: Vec<DomRoot<MediaStream>>,
    pub(crate) fire_track: bool,
}

impl RTCRtpReceiver {
    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        track: &MediaStreamTrack,
    ) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector_: Reflector::new(),
                track: Dom::from_ref(track),
                associated_streams: Default::default(),
                receiving: Cell::new(false),
            }),
            global,
        )
    }

    pub(crate) fn track(&self) -> &MediaStreamTrack {
        &self.track
    }

    pub(crate) fn receiving(&self) -> bool {
        self.receiving.get()
    }

    pub(crate) fn update_streams(
        &self,
        cx: &mut JSContext,
        streams: &[DomRoot<MediaStream>],
        receiving: bool,
    ) -> ReceiverStreamChanges {
        let mut previous = self.associated_streams.safe_borrow_mut(cx.no_gc());
        let mut added = Vec::new();
        let mut removed = Vec::new();
        for stream in previous
            .iter()
            .filter(|stream| !streams.iter().any(|item| std::ptr::eq(&***stream, &**item)))
        {
            if stream.remove_track(self.track()) {
                removed.push(DomRoot::from_ref(&**stream));
            }
        }
        let mut has_added_stream = false;
        for stream in streams.iter().filter(|stream| {
            !previous
                .iter()
                .any(|item| std::ptr::eq(&***stream, &**item))
        }) {
            if !stream
                .get_tracks()
                .iter()
                .any(|track| track == &self.track())
            {
                stream.add_track(self.track());
                added.push(stream.clone());
            }
            has_added_stream = true;
        }
        *previous = streams
            .iter()
            .map(|stream| Dom::from_ref(&**stream))
            .collect();
        let was_receiving = self.receiving.replace(receiving);
        ReceiverStreamChanges {
            added,
            removed,
            fire_track: receiving && (!was_receiving || has_added_stream),
        }
    }
}

impl RTCRtpReceiverMethods<crate::DomTypeHolder> for RTCRtpReceiver {
    fn Track(&self) -> DomRoot<MediaStreamTrack> {
        DomRoot::from_ref(self.track())
    }
}
