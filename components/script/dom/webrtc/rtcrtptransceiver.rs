/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::cell::DomRefCell;
use script_bindings::reflector::{Reflector, reflect_dom_object};
use servo_media::streams::MediaStreamType;
use servo_media::webrtc::{TransceiverDirection, TransceiverId, TransceiverState};

use crate::dom::bindings::codegen::Bindings::RTCRtpTransceiverBinding::{
    RTCRtpTransceiverDirection, RTCRtpTransceiverMethods,
};
use crate::dom::bindings::error::{Error, ErrorResult};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::mediastreamtrack::MediaStreamTrack;
use crate::dom::rtcpeerconnection::RTCPeerConnection;
use crate::dom::rtcrtpreceiver::RTCRtpReceiver;
use crate::dom::rtcrtpsender::RTCRtpSender;

#[dom_struct]
pub(crate) struct RTCRtpTransceiver {
    reflector_: Reflector,
    connection: Dom<RTCPeerConnection>,
    sender: Dom<RTCRtpSender>,
    receiver: Dom<RTCRtpReceiver>,
    id: usize,
    #[no_trace]
    kind: MediaStreamType,
    direction: Cell<RTCRtpTransceiverDirection>,
    mid: DomRefCell<Option<DOMString>>,
    current_direction: Cell<Option<RTCRtpTransceiverDirection>>,
    has_sent: Cell<bool>,
    stopped: Cell<bool>,
}

impl RTCRtpTransceiver {
    pub(crate) fn new(
        cx: &mut JSContext,
        connection: &RTCPeerConnection,
        state: &TransceiverState,
        track: Option<&MediaStreamTrack>,
    ) -> DomRoot<Self> {
        let global = connection.global();
        let sender = RTCRtpSender::new(cx, connection, state.id, state.kind, track);
        let receiver_track =
            MediaStreamTrack::new_remote(cx, &global, state.receiver_track.clone(), state.kind);
        let receiver = RTCRtpReceiver::new(cx, &global, &receiver_track);
        if let Some(dtls) = connection.dtls_transport() {
            sender.set_transport(&dtls);
            receiver.set_transport(&dtls);
        }
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector_: Reflector::new(),
                connection: Dom::from_ref(connection),
                sender: Dom::from_ref(&*sender),
                receiver: Dom::from_ref(&*receiver),
                id: state.id,
                kind: state.kind,
                direction: Cell::new(dom_direction(state.direction)),
                mid: DomRefCell::new(None),
                current_direction: Cell::new(None),
                has_sent: Cell::new(false),
                stopped: Cell::new(false),
            }),
            &*connection.global(),
        )
    }

    pub(crate) fn id(&self) -> TransceiverId {
        self.id
    }

    pub(crate) fn sender(&self) -> &RTCRtpSender {
        &self.sender
    }

    pub(crate) fn receiver(&self) -> &RTCRtpReceiver {
        &self.receiver
    }

    pub(crate) fn preferred_direction(&self) -> RTCRtpTransceiverDirection {
        self.direction.get()
    }

    pub(crate) fn set_preferred_direction(&self, direction: RTCRtpTransceiverDirection) {
        self.direction.set(direction);
    }

    pub(crate) fn can_reuse_sender(&self, kind: MediaStreamType) -> bool {
        self.kind == kind && self.sender.track().is_none() && !self.has_sent.get()
    }

    pub(crate) fn update_negotiated_state(&self, state: &TransceiverState) {
        *self.mid.borrow_mut() = state.mid.as_ref().map(|mid| mid.as_str().into());
        self.current_direction
            .set(state.current_direction.map(dom_direction));
        if matches!(
            state.current_direction,
            Some(TransceiverDirection::SendRecv | TransceiverDirection::SendOnly)
        ) {
            self.has_sent.set(true);
        }
    }
}

fn dom_direction(direction: TransceiverDirection) -> RTCRtpTransceiverDirection {
    match direction {
        TransceiverDirection::SendRecv => RTCRtpTransceiverDirection::Sendrecv,
        TransceiverDirection::SendOnly => RTCRtpTransceiverDirection::Sendonly,
        TransceiverDirection::RecvOnly => RTCRtpTransceiverDirection::Recvonly,
        TransceiverDirection::Inactive => RTCRtpTransceiverDirection::Inactive,
    }
}

pub(crate) fn backend_direction(
    direction: RTCRtpTransceiverDirection,
) -> Result<TransceiverDirection, Error> {
    Ok(match direction {
        RTCRtpTransceiverDirection::Sendrecv => TransceiverDirection::SendRecv,
        RTCRtpTransceiverDirection::Sendonly => TransceiverDirection::SendOnly,
        RTCRtpTransceiverDirection::Recvonly => TransceiverDirection::RecvOnly,
        RTCRtpTransceiverDirection::Inactive => TransceiverDirection::Inactive,
        RTCRtpTransceiverDirection::Stopped => {
            return Err(Error::Type(
                c"stopped is not a preferred direction".to_owned(),
            ));
        },
    })
}

impl RTCRtpTransceiverMethods<crate::DomTypeHolder> for RTCRtpTransceiver {
    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtptransceiver-mid>
    fn GetMid(&self) -> Option<DOMString> {
        self.mid.borrow().clone()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtptransceiver-currentdirection>
    fn GetCurrentDirection(&self) -> Option<RTCRtpTransceiverDirection> {
        if self.stopped.get() || self.connection.is_closed() {
            return Some(RTCRtpTransceiverDirection::Stopped);
        }
        self.current_direction.get()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtptransceiver-stopped>
    fn Stopped(&self) -> bool {
        self.stopped.get()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtptransceiver-stop>
    fn Stop(&self) {
        if self.stopped.get() {
            return;
        }
        self.stopped.set(true);
        self.direction.set(RTCRtpTransceiverDirection::Stopped);
        if let Some(controller) = self.connection.media_controller() {
            let _ = controller.set_transceiver_direction(self.id, TransceiverDirection::Inactive);
        }
        self.sender.set_track(None);
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtptransceiver-direction>
    fn Direction(&self) -> RTCRtpTransceiverDirection {
        if self.connection.is_closed() {
            return RTCRtpTransceiverDirection::Stopped;
        }
        self.direction.get()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtptransceiver-direction>
    fn SetDirection(&self, direction: RTCRtpTransceiverDirection) -> ErrorResult {
        let backend_direction = backend_direction(direction)?;
        let controller = self
            .connection
            .media_controller()
            .ok_or_else(|| Error::InvalidState(Some("Peer connection is closed.".to_owned())))?;
        if self.direction.get() != direction {
            controller
                .set_transceiver_direction(self.id, backend_direction)
                .map_err(RTCPeerConnection::backend_operation_error)?;
            self.direction.set(direction);
            self.connection.invalidate_generated_descriptions();
        }
        Ok(())
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtptransceiver-sender>
    fn Receiver(&self) -> DomRoot<RTCRtpReceiver> {
        DomRoot::from_ref(self.receiver())
    }

    fn Sender(&self) -> DomRoot<RTCRtpSender> {
        DomRoot::from_ref(&*self.sender)
    }
}
