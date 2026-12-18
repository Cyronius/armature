/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::ptr;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::conversions::ToJSValConvertible;
use js::jsapi::JSObject;
use js::jsval::UndefinedValue;
use js::realm::CurrentRealm;
use js::rust::CustomAutoRooterGuard;
use js::typedarray::{ArrayBuffer, ArrayBufferU8, ArrayBufferView};
use script_bindings::cell::DomRefCell;
use script_bindings::domstring::TracedDOMString;
use script_bindings::match_domstring_ascii;
use script_bindings::reflector::reflect_dom_object;
use script_bindings::weakref::WeakRef;
use servo_constellation_traits::BlobImpl;
use servo_media::webrtc::{
    DataChannelId, DataChannelInit, DataChannelMessage, DataChannelState, WebRtcError,
};

use crate::conversions::Convert;
use crate::dom::bindings::buffer_source::create_buffer_source;
use crate::dom::bindings::codegen::Bindings::RTCDataChannelBinding::{
    RTCDataChannelInit, RTCDataChannelMethods, RTCDataChannelState,
};
use crate::dom::bindings::codegen::Bindings::RTCErrorBinding::{RTCErrorDetailType, RTCErrorInit};
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::{DOMString, USVString};
use crate::dom::blob::Blob;
use crate::dom::event::{Event, EventBubbles, EventCancelable};
use crate::dom::eventtarget::EventTarget;
use crate::dom::globalscope::GlobalScope;
use crate::dom::messageevent::MessageEvent;
use crate::dom::rtcerror::RTCError;
use crate::dom::rtcerrorevent::RTCErrorEvent;
use crate::dom::rtcpeerconnection::RTCPeerConnection;

#[derive(JSTraceable, MallocSizeOf)]
struct DroppableRTCDataChannel {
    servo_media_id: DataChannelId,
    peer_connection: WeakRef<RTCPeerConnection>,
}

impl DroppableRTCDataChannel {
    fn new(peer_connection: WeakRef<RTCPeerConnection>, servo_media_id: DataChannelId) -> Self {
        DroppableRTCDataChannel {
            servo_media_id,
            peer_connection,
        }
    }

    pub(crate) fn get_servo_media_id(&self) -> DataChannelId {
        self.servo_media_id
    }
}

impl Drop for DroppableRTCDataChannel {
    fn drop(&mut self) {
        if let Some(root) = self.peer_connection.root() {
            root.unregister_data_channel(&self.get_servo_media_id());
        }
    }
}

#[dom_struct]
pub(crate) struct RTCDataChannel {
    eventtarget: EventTarget,
    label: USVString,
    ordered: bool,
    max_packet_life_time: Option<u16>,
    max_retransmits: Option<u16>,
    protocol: USVString,
    negotiated: bool,
    id: Cell<Option<u16>>,
    ready_state: Cell<RTCDataChannelState>,
    queued_bytes: Cell<u64>,
    drained_bytes: Cell<u64>,
    buffered_amount_low_threshold: Cell<u32>,
    binary_type: DomRefCell<TracedDOMString>,
    peer_connection: Dom<RTCPeerConnection>,
    droppable: DroppableRTCDataChannel,
}

impl RTCDataChannel {
    pub(crate) fn new_inherited(
        peer_connection: &RTCPeerConnection,
        options: DataChannelInit,
        servo_media_id: DataChannelId,
    ) -> RTCDataChannel {
        RTCDataChannel {
            eventtarget: EventTarget::new_inherited(),
            label: USVString(options.label),
            ordered: options.ordered,
            max_packet_life_time: options.max_packet_life_time,
            max_retransmits: options.max_retransmits,
            protocol: USVString(options.protocol),
            negotiated: options.negotiated,
            id: Cell::new(options.id),
            ready_state: Cell::new(RTCDataChannelState::Connecting),
            queued_bytes: Cell::new(0),
            drained_bytes: Cell::new(0),
            buffered_amount_low_threshold: Cell::new(0),
            binary_type: DomRefCell::new(DOMString::from_static("arraybuffer").traced()),
            peer_connection: Dom::from_ref(peer_connection),
            droppable: DroppableRTCDataChannel::new(WeakRef::new(peer_connection), servo_media_id),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        peer_connection: &RTCPeerConnection,
        options: DataChannelInit,
        servo_media_id: DataChannelId,
    ) -> DomRoot<RTCDataChannel> {
        let rtc_data_channel = reflect_dom_object(
            cx,
            Box::new(RTCDataChannel::new_inherited(
                peer_connection,
                options,
                servo_media_id,
            )),
            global,
        );

        peer_connection
            .register_data_channel(rtc_data_channel.get_servo_media_id(), &rtc_data_channel);

        rtc_data_channel
    }

    pub(crate) fn get_servo_media_id(&self) -> DataChannelId {
        self.droppable.get_servo_media_id()
    }

    pub(crate) fn mark_open(&self) {
        self.ready_state.set(RTCDataChannelState::Open);
    }

    pub(crate) fn on_open(&self, cx: &mut JSContext, id: Option<u16>) {
        if self.is_closing_or_closed() {
            return;
        }
        if let Some(id) = id {
            self.id.set(Some(id));
        }
        self.mark_open();
        let event = Event::new(
            cx,
            &self.global(),
            atom!("open"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
    }

    pub(crate) fn mark_closed(&self) {
        self.ready_state.set(RTCDataChannelState::Closed);
    }

    pub(crate) fn on_close(&self, cx: &mut JSContext) {
        if self.ready_state.get() == RTCDataChannelState::Closed {
            return;
        }
        self.mark_closed();
        let event = Event::new(
            cx,
            &self.global(),
            atom!("close"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());

        self.peer_connection
            .unregister_data_channel(&self.get_servo_media_id());
    }

    pub(crate) fn on_error(&self, cx: &mut CurrentRealm, error: WebRtcError) {
        let global = self.global();
        let window = global.as_window();
        let init = RTCErrorInit {
            errorDetail: RTCErrorDetailType::Sctp_failure,
            httpRequestStatusCode: None,
            receivedAlert: None,
            sctpCauseCode: None,
            sdpLineNumber: None,
            sentAlert: None,
        };
        let message = match error {
            WebRtcError::Backend(message) => DOMString::from(message),
        };
        let error = RTCError::new(cx, window, &init, message);
        let event = RTCErrorEvent::new(cx, window, atom!("error"), false, false, &error);
        event.upcast::<Event>().fire(cx, self.upcast());
    }

    pub(crate) fn on_message(&self, cx: &mut CurrentRealm, channel_message: DataChannelMessage) {
        if self.ready_state.get() != RTCDataChannelState::Open {
            return;
        }
        let global = self.global();
        rooted!(&in(cx) let mut message = UndefinedValue());

        match channel_message {
            DataChannelMessage::Text(text) => {
                text.to_jsval(cx, message.handle_mut());
            },
            DataChannelMessage::Binary(data) => {
                let binary_type = self.binary_type.borrow();
                match_domstring_ascii!(binary_type,
                    "blob" => {
                        let blob = Blob::new(
                            cx,
                            &global,
                            BlobImpl::new_from_bytes(data, String::new()),
                        );
                        blob.to_jsval(cx, message.handle_mut());
                    },
                    "arraybuffer" => {
                        rooted!(&in(cx) let mut array_buffer = ptr::null_mut::<JSObject>());
                        assert!(
                            create_buffer_source::<ArrayBufferU8>(
                                cx,
                                &data,
                                array_buffer.handle_mut()
                            )
                            .is_ok()
                        );
                        (*array_buffer).to_jsval(cx, message.handle_mut());
                    },
                    _ => unreachable!(),
                )
            },
        }

        MessageEvent::dispatch_jsval(
            cx,
            self.upcast(),
            &global,
            message.handle(),
            Some(global.origin().immutable().ascii_serialization().as_ref()),
            None,
            vec![],
        );
    }

    fn is_closing_or_closed(&self) -> bool {
        matches!(
            self.ready_state.get(),
            RTCDataChannelState::Closing | RTCDataChannelState::Closed
        )
    }

    pub(crate) fn on_state_change(&self, cx: &mut JSContext, state: DataChannelState) {
        if matches!(state, DataChannelState::Closing) && !self.is_closing_or_closed() {
            self.ready_state.set(RTCDataChannelState::Closing);
            let event = Event::new(
                cx,
                &self.global(),
                atom!("closing"),
                EventBubbles::DoesNotBubble,
                EventCancelable::NotCancelable,
            );
            event.upcast::<Event>().fire(cx, self.upcast());
        }
    }

    pub(crate) fn on_drained_bytes(&self, cx: &mut JSContext, total_drained: u64) {
        if self.ready_state.get() == RTCDataChannelState::Closed ||
            total_drained <= self.drained_bytes.get()
        {
            return;
        }
        // Backend totals exclude send calls still waiting on the controller thread.
        let before = self.queued_bytes.get() - self.drained_bytes.get();
        self.drained_bytes
            .set(total_drained.min(self.queued_bytes.get()));
        let after = self.queued_bytes.get() - self.drained_bytes.get();
        let threshold = self.buffered_amount_low_threshold.get() as u64;
        if before > threshold && after <= threshold {
            self.upcast::<EventTarget>()
                .fire_event(cx, "bufferedamountlow".into());
        }
    }

    fn send(&self, source: &SendSource) -> Fallible<()> {
        if self.ready_state.get() != RTCDataChannelState::Open {
            return Err(Error::InvalidState(None));
        }

        let message = match source {
            SendSource::String(string) => DataChannelMessage::Text(string.0.clone()),
            SendSource::Blob(blob) => {
                DataChannelMessage::Binary(blob.get_bytes().unwrap_or(vec![]))
            },
            SendSource::ArrayBuffer(array) => {
                DataChannelMessage::Binary(array.to_vec().unwrap_or_default())
            },
            SendSource::ArrayBufferView(array) => {
                DataChannelMessage::Binary(array.to_vec().unwrap_or_default())
            },
        };

        let size = message.byte_len();
        if u64::from(self.BufferedAmount()) + size > u64::from(u32::MAX) {
            return Err(Error::Operation(Some(
                "The data channel send buffer is full".to_owned(),
            )));
        }
        let controller = self.peer_connection.get_webrtc_controller().borrow();
        controller
            .as_ref()
            .ok_or(Error::InvalidState(None))?
            .send_data_channel_message(&self.get_servo_media_id(), message)
            .map_err(|_| Error::Operation(None))?;

        self.queued_bytes.set(self.queued_bytes.get() + size);
        Ok(())
    }
}

enum SendSource<'a, 'b> {
    String(&'a USVString),
    Blob(&'a Blob),
    ArrayBuffer(CustomAutoRooterGuard<'b, ArrayBuffer>),
    ArrayBufferView(CustomAutoRooterGuard<'b, ArrayBufferView>),
}

impl RTCDataChannelMethods<crate::DomTypeHolder> for RTCDataChannel {
    // https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-onopen
    event_handler!(open, GetOnopen, SetOnopen);
    // https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-onbufferedamountlow
    event_handler!(
        bufferedamountlow,
        GetOnbufferedamountlow,
        SetOnbufferedamountlow
    );
    // https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-onerror
    event_handler!(error, GetOnerror, SetOnerror);
    // https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-onclosing
    event_handler!(closing, GetOnclosing, SetOnclosing);
    // https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-onclose
    event_handler!(close, GetOnclose, SetOnclose);
    // https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-onmessage
    event_handler!(message, GetOnmessage, SetOnmessage);

    /// <https://www.w3.org/TR/webrtc/#dom-datachannel-label>
    fn Label(&self) -> USVString {
        self.label.clone()
    }
    /// <https://www.w3.org/TR/webrtc/#dom-datachannel-ordered>
    fn Ordered(&self) -> bool {
        self.ordered
    }

    /// <https://www.w3.org/TR/webrtc/#dom-datachannel-maxpacketlifetime>
    fn GetMaxPacketLifeTime(&self) -> Option<u16> {
        self.max_packet_life_time
    }

    /// <https://www.w3.org/TR/webrtc/#dom-datachannel-maxretransmits>
    fn GetMaxRetransmits(&self) -> Option<u16> {
        self.max_retransmits
    }

    /// <https://www.w3.org/TR/webrtc/#dom-datachannel-protocol>
    fn Protocol(&self) -> USVString {
        self.protocol.clone()
    }

    /// <https://www.w3.org/TR/webrtc/#dom-datachannel-negotiated>
    fn Negotiated(&self) -> bool {
        self.negotiated
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-id>
    fn GetId(&self) -> Option<u16> {
        self.id.get()
    }

    /// <https://www.w3.org/TR/webrtc/#dom-datachannel-readystate>
    fn ReadyState(&self) -> RTCDataChannelState {
        self.ready_state.get()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcdatachannel-bufferedamount>
    fn BufferedAmount(&self) -> u32 {
        // Pull the backend's live outstanding count so the value reflects
        // acknowledgements that have been processed but whose drained
        // event has not been delivered to this task yet.
        if self.ready_state.get() == RTCDataChannelState::Open &&
            let Some(controller) = self
                .peer_connection
                .get_webrtc_controller()
                .borrow()
                .as_ref()
        {
            let outstanding = controller.data_channel_outstanding(&self.get_servo_media_id());
            if outstanding != u32::MAX {
                let drained_now = self
                    .queued_bytes
                    .get()
                    .saturating_sub(u64::from(outstanding));
                if drained_now > self.drained_bytes.get() {
                    self.drained_bytes.set(drained_now);
                }
            }
        }
        (self.queued_bytes.get() - self.drained_bytes.get()) as u32
    }

    fn BufferedAmountLowThreshold(&self) -> u32 {
        self.buffered_amount_low_threshold.get()
    }

    fn SetBufferedAmountLowThreshold(&self, value: u32) {
        self.buffered_amount_low_threshold.set(value);
        if let Some(controller) = self
            .peer_connection
            .get_webrtc_controller()
            .borrow()
            .as_ref()
        {
            controller
                .set_data_channel_buffered_amount_low_threshold(&self.get_servo_media_id(), value);
        }
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-close>
    fn Close(&self) {
        if self.is_closing_or_closed() {
            return;
        }
        self.ready_state.set(RTCDataChannelState::Closing);
        let controller = self.peer_connection.get_webrtc_controller().borrow();
        controller
            .as_ref()
            .unwrap()
            .close_data_channel(&self.get_servo_media_id());
    }

    /// <https://www.w3.org/TR/webrtc/#dom-datachannel-binarytype>
    fn BinaryType(&self) -> DOMString {
        self.binary_type.borrow().clone().root()
    }

    /// <https://www.w3.org/TR/webrtc/#dom-datachannel-binarytype>
    fn SetBinaryType(&self, value: DOMString) {
        if value == "blob" || value == "arraybuffer" {
            *self.binary_type.borrow_mut() = value.traced();
        }
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-send>
    fn Send(&self, data: USVString) -> Fallible<()> {
        self.send(&SendSource::String(&data))
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-send!overload-1>
    fn Send_(&self, data: &Blob) -> Fallible<()> {
        self.send(&SendSource::Blob(data))
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-send!overload-2>
    fn Send__(&self, data: CustomAutoRooterGuard<ArrayBuffer>) -> Fallible<()> {
        self.send(&SendSource::ArrayBuffer(data))
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcdatachannel-send!overload-3>
    fn Send___(&self, data: CustomAutoRooterGuard<ArrayBufferView>) -> Fallible<()> {
        self.send(&SendSource::ArrayBufferView(data))
    }
}

impl Convert<DataChannelInit> for &RTCDataChannelInit {
    fn convert(self) -> DataChannelInit {
        DataChannelInit {
            label: String::new(),
            id: self.id,
            max_packet_life_time: self.maxPacketLifeTime,
            max_retransmits: self.maxRetransmits,
            negotiated: self.negotiated,
            ordered: self.ordered,
            protocol: self.protocol.to_string(),
        }
    }
}
