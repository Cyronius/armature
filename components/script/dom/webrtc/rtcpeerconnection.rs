/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::rc::Rc;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::realm::CurrentRealm;
use js::rust::HandleObject;
use rustc_hash::FxHashMap;
use script_bindings::cell::DomRefCell;
use script_bindings::reflector::reflect_weak_referenceable_dom_object_with_proto;
use servo_media::ServoMedia;
use servo_media::streams::MediaStreamType;
use servo_media::streams::registry::MediaStreamId;
use servo_media::webrtc::{
    BundlePolicy, DataChannelEvent, DataChannelId, DataChannelInit, DescriptionType,
    GatheringState, IceCandidate, IceConnectionState, SdpType, SessionDescription, SignalingState,
    TransceiverDirection, TransceiverInit, WebRtcCallback, WebRtcController, WebRtcError,
    WebRtcSignaller,
};

use crate::conversions::Convert;
use crate::dom::bindings::codegen::Bindings::MediaStreamBinding::MediaStreamMethods;
use crate::dom::bindings::codegen::Bindings::RTCDataChannelBinding::RTCDataChannelInit;
use crate::dom::bindings::codegen::Bindings::RTCIceCandidateBinding::RTCIceCandidateInit;
use crate::dom::bindings::codegen::Bindings::RTCPeerConnectionBinding::{
    RTCAnswerOptions, RTCBundlePolicy, RTCConfiguration, RTCIceConnectionState,
    RTCIceGatheringState, RTCOfferOptions, RTCPeerConnectionMethods, RTCRtpTransceiverInit,
    RTCSignalingState,
};
use crate::dom::bindings::codegen::Bindings::RTCRtpTransceiverBinding::RTCRtpTransceiverDirection;
use crate::dom::bindings::codegen::Bindings::RTCSessionDescriptionBinding::{
    RTCLocalSessionDescriptionInit, RTCSdpType, RTCSessionDescriptionInit,
};
use crate::dom::bindings::codegen::Bindings::RTCTrackEventBinding::RTCTrackEventInit;
use crate::dom::bindings::codegen::UnionTypes::{MediaStreamTrackOrString, StringOrStringSequence};
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::refcounted::{Trusted, TrustedPromise};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot, MutNullableDom};
use crate::dom::bindings::str::USVString;
use crate::dom::event::{Event, EventBubbles, EventCancelable};
use crate::dom::eventtarget::EventTarget;
use crate::dom::media::mediastreamtrackevent::MediaStreamTrackEvent;
use crate::dom::mediastream::MediaStream;
use crate::dom::mediastreamtrack::MediaStreamTrack;
use crate::dom::rtcdatachannel::RTCDataChannel;
use crate::dom::rtcdatachannelevent::RTCDataChannelEvent;
use crate::dom::rtcicecandidate::RTCIceCandidate;
use crate::dom::rtcpeerconnectioniceevent::RTCPeerConnectionIceEvent;
use crate::dom::rtcrtpreceiver::RTCRtpReceiver;
use crate::dom::rtcrtpsender::RTCRtpSender;
use crate::dom::rtcrtptransceiver::{RTCRtpTransceiver, backend_direction};
use crate::dom::rtcsessiondescription::RTCSessionDescription;
use crate::dom::rtctrackevent::RTCTrackEvent;
use crate::dom::window::Window;
use crate::dom::{Promise, RootedPromise, TracedPromise};
use crate::realms::enter_auto_realm;
use crate::tasks::task_source::SendableTaskSource;

#[dom_struct]
pub(crate) struct RTCPeerConnection {
    eventtarget: EventTarget,
    #[no_trace]
    controller: DomRefCell<Option<WebRtcController>>,
    closed: Cell<bool>,
    // Helps track state changes between the time createOffer/createAnswer
    // is called and resolved
    offer_answer_generation: Cell<u32>,
    offer_promises: DomRefCell<Vec<TracedPromise>>,
    answer_promises: DomRefCell<Vec<TracedPromise>>,
    current_local_description: MutNullableDom<RTCSessionDescription>,
    pending_local_description: MutNullableDom<RTCSessionDescription>,
    current_remote_description: MutNullableDom<RTCSessionDescription>,
    pending_remote_description: MutNullableDom<RTCSessionDescription>,
    last_created_offer: DomRefCell<Option<String>>,
    last_created_answer: DomRefCell<Option<String>>,
    gathering_state: Cell<RTCIceGatheringState>,
    ice_connection_state: Cell<RTCIceConnectionState>,
    signaling_state: Cell<RTCSignalingState>,
    data_channels: DomRefCell<FxHashMap<DataChannelId, Dom<RTCDataChannel>>>,
    transceivers: DomRefCell<Vec<Dom<RTCRtpTransceiver>>>,
    remote_streams: DomRefCell<FxHashMap<Option<String>, Dom<MediaStream>>>,
}

struct RTCSignaller {
    trusted: Trusted<RTCPeerConnection>,
    task_source: SendableTaskSource,
}

impl WebRtcSignaller for RTCSignaller {
    fn on_ice_candidate(&self, _: &WebRtcController, candidate: IceCandidate) {
        let this = self.trusted.clone();
        self.task_source.queue(task!(on_ice_candidate: move |cx| {
            let this = this.root();
            this.on_ice_candidate(cx, candidate);
        }));
    }

    fn on_negotiation_needed(&self, _: &WebRtcController) {
        let this = self.trusted.clone();
        self.task_source
            .queue(task!(on_negotiation_needed: move |cx| {
                let this = this.root();
                this.on_negotiation_needed(cx);
            }));
    }

    fn update_gathering_state(&self, state: GatheringState) {
        let this = self.trusted.clone();
        self.task_source
            .queue(task!(update_gathering_state: move |cx| {
                let this = this.root();
                this.update_gathering_state(cx, state);
            }));
    }

    fn update_ice_connection_state(&self, state: IceConnectionState) {
        let this = self.trusted.clone();
        self.task_source
            .queue(task!(update_ice_connection_state: move |cx| {
                let this = this.root();
                this.update_ice_connection_state(cx, state);
            }));
    }

    fn update_signaling_state(&self, state: SignalingState) {
        let this = self.trusted.clone();
        self.task_source
            .queue(task!(update_signaling_state: move |cx| {
                let this = this.root();
                this.update_signaling_state(cx, state);
            }));
    }

    fn on_incoming_media(&self, track: MediaStreamId) {
        let this = self.trusted.clone();
        self.task_source.queue(task!(on_incoming_media: move |cx| {
            this.root().on_incoming_media(cx, track);
        }));
    }

    fn on_data_channel_event(
        &self,
        channel: DataChannelId,
        event: DataChannelEvent,
        _: &WebRtcController,
    ) {
        // XXX(ferjm) get label and options from channel properties.
        let this = self.trusted.clone();
        self.task_source
            .queue(task!(on_data_channel_event: move |cx| {
                let this = this.root();
                let global = this.global();
                let mut realm = enter_auto_realm(cx, &*global);
                this.on_data_channel_event(&mut realm.current_realm(), channel, event);
            }));
    }

    fn close(&self) {
        // do nothing
    }
}

impl RTCPeerConnection {
    pub(crate) fn new_inherited() -> RTCPeerConnection {
        RTCPeerConnection {
            eventtarget: EventTarget::new_inherited(),
            controller: DomRefCell::new(None),
            closed: Cell::new(false),
            offer_answer_generation: Cell::new(0),
            offer_promises: DomRefCell::new(vec![]),
            answer_promises: DomRefCell::new(vec![]),
            current_local_description: Default::default(),
            pending_local_description: Default::default(),
            current_remote_description: Default::default(),
            pending_remote_description: Default::default(),
            last_created_offer: Default::default(),
            last_created_answer: Default::default(),
            gathering_state: Cell::new(RTCIceGatheringState::New),
            ice_connection_state: Cell::new(RTCIceConnectionState::New),
            signaling_state: Cell::new(RTCSignalingState::Stable),
            data_channels: DomRefCell::new(FxHashMap::default()),
            transceivers: DomRefCell::new(Vec::new()),
            remote_streams: Default::default(),
        }
    }

    fn new(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        config: &RTCConfiguration,
    ) -> DomRoot<RTCPeerConnection> {
        let this = reflect_weak_referenceable_dom_object_with_proto(
            cx,
            Rc::new(RTCPeerConnection::new_inherited()),
            window,
            proto,
        );
        let signaller = this.make_signaller();
        *this.controller.safe_borrow_mut(cx) = Some(ServoMedia::get().create_webrtc(signaller));
        if let Some(ref servers) = config.iceServers
            && let Some(server) = servers.first()
        {
            let server = match server.urls {
                StringOrStringSequence::String(ref s) => Some(s.clone()),
                StringOrStringSequence::StringSequence(ref s) => s.first().cloned(),
            };
            if let Some(server) = server {
                let policy = match config.bundlePolicy {
                    RTCBundlePolicy::Balanced => BundlePolicy::Balanced,
                    RTCBundlePolicy::Max_compat => BundlePolicy::MaxCompat,
                    RTCBundlePolicy::Max_bundle => BundlePolicy::MaxBundle,
                };
                this.controller
                    .borrow()
                    .as_ref()
                    .unwrap()
                    .configure(String::from(server), policy);
            }
        }
        this
    }

    pub(crate) fn get_webrtc_controller(&self) -> &DomRefCell<Option<WebRtcController>> {
        &self.controller
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed.get()
    }

    pub(crate) fn media_controller(&self) -> Option<WebRtcController> {
        (!self.closed.get())
            .then(|| self.controller.borrow().clone())
            .flatten()
    }

    fn create_transceiver(
        &self,
        cx: &mut JSContext,
        kind: MediaStreamType,
        track: Option<&MediaStreamTrack>,
        direction: RTCRtpTransceiverDirection,
        stream_id: String,
    ) -> Fallible<DomRoot<RTCRtpTransceiver>> {
        let controller = self.media_controller().ok_or(Error::InvalidState(None))?;
        let state = controller
            .add_transceiver(TransceiverInit {
                kind,
                track: track.map(MediaStreamTrack::id),
                direction: backend_direction(direction)?,
                stream_id: Some(stream_id),
            })
            .map_err(Self::backend_operation_error)?;
        let transceiver = RTCRtpTransceiver::new(cx, self, &state, track);
        self.transceivers
            .safe_borrow_mut(cx.no_gc())
            .push(Dom::from_ref(&*transceiver));
        self.invalidate_generated_descriptions();
        Ok(transceiver)
    }

    fn make_signaller(&self) -> Box<dyn WebRtcSignaller> {
        let trusted = Trusted::new(self);
        Box::new(RTCSignaller {
            trusted,
            task_source: self.global().task_manager().networking_task_source().into(),
        })
    }

    fn on_ice_candidate(&self, cx: &mut JSContext, candidate: IceCandidate) {
        if self.closed.get() {
            return;
        }
        let candidate = RTCIceCandidate::new(
            cx,
            self.global().as_window(),
            candidate.candidate.into(),
            None,
            Some(candidate.sdp_mline_index as u16),
            None,
        );
        let event = RTCPeerConnectionIceEvent::new(
            cx,
            self.global().as_window(),
            atom!("icecandidate"),
            Some(&candidate),
            None,
            true,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
    }

    fn on_negotiation_needed(&self, cx: &mut JSContext) {
        if self.closed.get() {
            return;
        }
        let event = Event::new(
            cx,
            &self.global(),
            atom!("negotiationneeded"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
    }

    fn on_incoming_media(&self, cx: &mut JSContext, track: MediaStreamId) {
        if self.closed.get() {
            return;
        }
        let receiver_track = self
            .transceivers
            .borrow()
            .iter()
            .map(|transceiver| transceiver.receiver())
            .find(|receiver| receiver.receiving() && receiver.track().id() == track)
            .map(|receiver| DomRoot::from_ref(receiver.track()));
        if let Some(track) = receiver_track {
            track.set_muted(cx, false);
        }
    }

    fn update_transceivers(&self, cx: &mut JSContext, side: DescriptionType, kind: SdpType) {
        let Some(controller) = self.media_controller() else {
            return;
        };
        let Ok(states) = controller.transceiver_states() else {
            return;
        };
        let global = self.global();
        let mut events = Vec::new();
        let mut mute_tracks = Vec::new();
        let mut added_tracks = Vec::new();
        let mut removed_tracks = Vec::new();
        for state in states {
            let existing = self
                .transceivers
                .borrow()
                .iter()
                .find(|item| item.id() == state.id)
                .map(|item| DomRoot::from_ref(&**item));
            let transceiver = if let Some(transceiver) = existing {
                transceiver
            } else {
                if state.mid.is_none() {
                    continue;
                }
                let transceiver = RTCRtpTransceiver::new(cx, self, &state, None);
                self.transceivers
                    .safe_borrow_mut(cx.no_gc())
                    .push(Dom::from_ref(&*transceiver));
                transceiver
            };
            transceiver.update_negotiated_state(&state);
            if side == DescriptionType::Local && kind == SdpType::Offer {
                continue;
            }
            let receives = state.remote_sending
                && (side == DescriptionType::Remote
                    || matches!(
                        state.current_direction,
                        Some(TransceiverDirection::RecvOnly | TransceiverDirection::SendRecv)
                    ));
            let streams = if receives {
                state
                    .remote_stream_ids
                    .map_or_else(|| vec![None], |ids| ids.into_iter().map(Some).collect())
                    .into_iter()
                    .map(|id| {
                        let existing = self
                            .remote_streams
                            .borrow()
                            .get(&id)
                            .map(|stream| DomRoot::from_ref(&**stream));
                        existing.unwrap_or_else(|| {
                            let stream = if let Some(id) = &id {
                                MediaStream::new_remote(cx, &global, id.as_str().into())
                            } else {
                                MediaStream::new(cx, &global)
                            };
                            self.remote_streams
                                .safe_borrow_mut(cx.no_gc())
                                .insert(id, Dom::from_ref(&*stream));
                            stream
                        })
                    })
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            let receiver = transceiver.receiver();
            let was_receiving = receiver.receiving();
            let changes = receiver.update_streams(cx, &streams, receives);
            added_tracks.extend(
                changes
                    .added
                    .into_iter()
                    .map(|stream| (stream, DomRoot::from_ref(receiver.track()))),
            );
            removed_tracks.extend(
                changes
                    .removed
                    .into_iter()
                    .map(|stream| (stream, DomRoot::from_ref(receiver.track()))),
            );
            if was_receiving && !receives {
                mute_tracks.push(DomRoot::from_ref(receiver.track()));
            }
            if changes.fire_track {
                let init = RTCTrackEventInit {
                    parent: Default::default(),
                    track: DomRoot::from_ref(receiver.track()),
                    receiver: DomRoot::from_ref(receiver),
                    streams,
                    transceiver,
                };
                events.push(RTCTrackEvent::new(
                    cx,
                    global.as_window(),
                    None,
                    atom!("track"),
                    &init,
                ));
            }
        }
        for track in mute_tracks {
            track.set_muted(cx, true);
        }
        for (name, pairs) in [
            (atom!("removetrack"), removed_tracks),
            (atom!("addtrack"), added_tracks),
        ] {
            for (stream, track) in pairs {
                let event = MediaStreamTrackEvent::new(
                    cx,
                    global.as_window(),
                    None,
                    name.clone(),
                    &Default::default(),
                    &track,
                );
                event.upcast::<Event>().fire(cx, stream.upcast());
            }
        }
        for event in events {
            if self.closed.get() {
                break;
            }
            event.upcast::<Event>().fire(cx, self.upcast());
        }
    }

    fn on_data_channel_event(
        &self,
        cx: &mut CurrentRealm,
        channel_id: DataChannelId,
        event: DataChannelEvent,
    ) {
        if self.closed.get() {
            return;
        }

        match event {
            DataChannelEvent::NewChannel(options) => {
                let channel = RTCDataChannel::new(cx, &self.global(), self, options, channel_id);
                channel.mark_open();

                let event = RTCDataChannelEvent::new(
                    cx,
                    self.global().as_window(),
                    atom!("datachannel"),
                    false,
                    false,
                    &channel,
                );
                event.upcast::<Event>().fire(cx, self.upcast());
            },
            _ => {
                let channel: DomRoot<RTCDataChannel> =
                    if let Some(channel) = self.data_channels.borrow().get(&channel_id) {
                        DomRoot::from_ref(&**channel)
                    } else {
                        warn!(
                            "Got an event for an unregistered data channel {:?}",
                            channel_id
                        );
                        return;
                    };

                match event {
                    DataChannelEvent::Open(id) => channel.on_open(cx, id),
                    DataChannelEvent::Close => channel.on_close(cx),
                    DataChannelEvent::Error(error) => channel.on_error(cx, error),
                    DataChannelEvent::OnMessage(message) => channel.on_message(cx, message),
                    DataChannelEvent::StateChange(state) => channel.on_state_change(cx, state),
                    DataChannelEvent::DrainedBytes(total) => channel.on_drained_bytes(cx, total),
                    DataChannelEvent::NewChannel(_) => unreachable!(),
                }
            },
        };
    }

    pub(crate) fn register_data_channel(&self, id: DataChannelId, channel: &RTCDataChannel) {
        if self
            .data_channels
            .borrow_mut()
            .insert(id, Dom::from_ref(channel))
            .is_some()
        {
            warn!("Data channel already registered {:?}", id);
        }
    }

    pub(crate) fn unregister_data_channel(&self, id: &DataChannelId) {
        self.data_channels.borrow_mut().remove(id);
    }

    /// <https://www.w3.org/TR/webrtc/#update-ice-gathering-state>
    fn update_gathering_state(&self, cx: &mut JSContext, state: GatheringState) {
        // step 1
        if self.closed.get() {
            return;
        }

        // step 2 (state derivation already done by gstreamer)
        let state: RTCIceGatheringState = state.convert();

        // step 3
        if state == self.gathering_state.get() {
            return;
        }

        // step 4
        self.gathering_state.set(state);

        // step 5
        let event = Event::new(
            cx,
            &self.global(),
            atom!("icegatheringstatechange"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());

        // step 6
        if state == RTCIceGatheringState::Complete {
            let event = RTCPeerConnectionIceEvent::new(
                cx,
                self.global().as_window(),
                atom!("icecandidate"),
                None,
                None,
                true,
            );
            event.upcast::<Event>().fire(cx, self.upcast());
        }
    }

    /// <https://www.w3.org/TR/webrtc/#update-ice-connection-state>
    fn update_ice_connection_state(&self, cx: &mut JSContext, state: IceConnectionState) {
        // step 1
        if self.closed.get() {
            return;
        }

        // step 2 (state derivation already done by gstreamer)
        let state: RTCIceConnectionState = state.convert();

        // step 3
        if state == self.ice_connection_state.get() {
            return;
        }

        // step 4
        self.ice_connection_state.set(state);

        // step 5
        let event = Event::new(
            cx,
            &self.global(),
            atom!("iceconnectionstatechange"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
    }

    fn update_signaling_state(&self, cx: &mut JSContext, state: SignalingState) {
        if self.closed.get() {
            return;
        }

        let state: RTCSignalingState = state.convert();

        if state == self.signaling_state.get() {
            return;
        }

        self.signaling_state.set(state);

        let event = Event::new(
            cx,
            &self.global(),
            atom!("signalingstatechange"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
    }

    pub(crate) fn backend_operation_error(error: WebRtcError) -> Error {
        let WebRtcError::Backend(message) = error;
        Error::Operation(Some(message))
    }

    pub(crate) fn invalidate_generated_descriptions(&self) {
        self.offer_answer_generation
            .set(self.offer_answer_generation.get().wrapping_add(1));
        self.last_created_offer.borrow_mut().take();
        self.last_created_answer.borrow_mut().take();
    }

    fn update_description(
        &self,
        cx: &mut JSContext,
        side: DescriptionType,
        description: SessionDescription,
    ) {
        if side == DescriptionType::Remote
            || matches!(description.type_, SdpType::Answer | SdpType::Rollback)
        {
            self.invalidate_generated_descriptions();
        }
        let (current, pending, other_current, other_pending) = match side {
            DescriptionType::Local => (
                &self.current_local_description,
                &self.pending_local_description,
                &self.current_remote_description,
                &self.pending_remote_description,
            ),
            DescriptionType::Remote => (
                &self.current_remote_description,
                &self.pending_remote_description,
                &self.current_local_description,
                &self.pending_local_description,
            ),
        };
        if description.type_ == SdpType::Rollback {
            pending.set(None);
            other_pending.set(None);
            self.update_transceivers(cx, side, description.type_);
            return;
        }
        let kind = description.type_;
        let description = description.convert();
        let desc = RTCSessionDescription::new(
            cx,
            self.global().as_window(),
            None,
            description.type_,
            description.sdp,
        );
        if description.type_ == RTCSdpType::Answer {
            current.set(Some(&desc));
            other_current.set(other_pending.get().as_deref());
            pending.set(None);
            other_pending.set(None);
        } else {
            pending.set(Some(&desc));
        }
        self.update_transceivers(cx, side, kind);
    }

    fn apply_local_description(&self, description: SessionDescription, promise: TrustedPromise) {
        let this = Trusted::new(self);
        let task_source = self
            .global()
            .task_manager()
            .networking_task_source()
            .to_sendable();
        self.controller
            .borrow()
            .as_ref()
            .unwrap()
            .set_local_description(
                description.clone(),
                WebRtcCallback::new(move |result| {
                    task_source.queue(task!(local_description_set: move |cx| {
                        let this = this.root();
                        if this.closed.get() {
                            return;
                        }
                        let promise = promise.root(cx);
                        if let Err(error) = result {
                            promise.reject_error(cx, Self::backend_operation_error(error));
                            return;
                        }
                        this.update_description(cx, DescriptionType::Local, description);
                        promise.resolve_native(cx, &());
                    }));
                }),
            );
    }

    fn create_offer(&self) {
        let generation = self.offer_answer_generation.get();
        let task_source = self
            .global()
            .task_manager()
            .networking_task_source()
            .to_sendable();
        let this = Trusted::new(self);
        self.controller
            .borrow_mut()
            .as_ref()
            .unwrap()
            .create_offer(WebRtcCallback::<SessionDescription>::new(move |result| {
                task_source.queue(task!(offer_created: move |cx| {
                    let this = this.root();
                    if this.closed.get() {
                        return;
                    }
                    match result {
                        Ok(_) if this.offer_answer_generation.get() != generation => {
                            this.create_offer();
                            return;
                        },
                        Ok(description) => {
                            *this.last_created_offer.borrow_mut() = Some(description.sdp.clone());
                            let init: RTCSessionDescriptionInit = description.convert();
                            for promise in this.offer_promises.borrow().iter() {
                                promise.resolve_native(cx, &init);
                            }
                        },
                        Err(error) => {
                            let WebRtcError::Backend(message) = error;
                            for promise in this.offer_promises.borrow().iter() {
                                promise.root(cx).reject_error(cx, Error::Operation(Some(message.clone())));
                            }
                        },
                    }
                    this.offer_promises.safe_borrow_mut(cx.no_gc()).clear();
                }));
            }));
    }

    fn create_answer(&self) {
        let generation = self.offer_answer_generation.get();
        let task_source = self
            .global()
            .task_manager()
            .networking_task_source()
            .to_sendable();
        let this = Trusted::new(self);
        self.controller
            .borrow_mut()
            .as_ref()
            .unwrap()
            .create_answer(WebRtcCallback::<SessionDescription>::new(move |result| {
                task_source.queue(task!(answer_created: move |cx| {
                    let this = this.root();
                    if this.closed.get() {
                        return;
                    }
                    match result {
                        Ok(_) if this.offer_answer_generation.get() != generation => {
                            this.create_answer();
                            return;
                        },
                        Ok(description) => {
                            *this.last_created_answer.borrow_mut() = Some(description.sdp.clone());
                            let init: RTCSessionDescriptionInit = description.convert();
                            for promise in this.answer_promises.borrow().iter() {
                                promise.resolve_native(cx, &init);
                            }
                        },
                        Err(error) => {
                            let WebRtcError::Backend(message) = error;
                            for promise in this.answer_promises.borrow().iter() {
                                promise.root(cx).reject_error(cx, Error::Operation(Some(message.clone())));
                            }
                        },
                    }
                    this.answer_promises.safe_borrow_mut(cx.no_gc()).clear();
                }));
            }));
    }
}

impl RTCPeerConnectionMethods<crate::DomTypeHolder> for RTCPeerConnection {
    /// <https://w3c.github.io/webrtc-pc/#dom-peerconnection>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        config: &RTCConfiguration,
    ) -> Fallible<DomRoot<RTCPeerConnection>> {
        Ok(RTCPeerConnection::new(cx, window, proto, config))
    }

    // https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-icecandidate
    event_handler!(icecandidate, GetOnicecandidate, SetOnicecandidate);

    // https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-ontrack
    event_handler!(track, GetOntrack, SetOntrack);

    // https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-iceconnectionstatechange
    event_handler!(
        iceconnectionstatechange,
        GetOniceconnectionstatechange,
        SetOniceconnectionstatechange
    );

    // https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-icegatheringstatechange
    event_handler!(
        icegatheringstatechange,
        GetOnicegatheringstatechange,
        SetOnicegatheringstatechange
    );

    // https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-onnegotiationneeded
    event_handler!(
        negotiationneeded,
        GetOnnegotiationneeded,
        SetOnnegotiationneeded
    );

    // https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-signalingstatechange
    event_handler!(
        signalingstatechange,
        GetOnsignalingstatechange,
        SetOnsignalingstatechange
    );

    // https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-ondatachannel
    event_handler!(datachannel, GetOndatachannel, SetOndatachannel);

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-addicecandidate>
    fn AddIceCandidate(
        &self,
        current_realm: &mut CurrentRealm,
        candidate: &RTCIceCandidateInit,
    ) -> RootedPromise {
        let p = Promise::new_in_realm(current_realm);
        if candidate.sdpMid.is_none() && candidate.sdpMLineIndex.is_none() {
            p.reject_error(
                current_realm,
                Error::Type(c"one of sdpMid and sdpMLineIndex must be set".to_owned()),
            );
            return p;
        }

        // XXXManishearth add support for sdpMid
        if candidate.sdpMLineIndex.is_none() {
            p.reject_error(
                current_realm,
                Error::Type(c"servo only supports sdpMLineIndex right now".to_owned()),
            );
            return p;
        }

        // XXXManishearth this should be enqueued
        // https://w3c.github.io/webrtc-pc/#enqueue-an-operation

        self.controller
            .safe_borrow_mut(current_realm.no_gc())
            .as_ref()
            .unwrap()
            .add_ice_candidate(IceCandidate {
                sdp_mline_index: candidate.sdpMLineIndex.unwrap() as u32,
                candidate: candidate.candidate.to_string(),
            });

        // XXXManishearth add_ice_candidate should have a callback
        p.resolve_native(current_realm, &());
        p
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-createoffer>
    fn CreateOffer(
        &self,
        current_realm: &mut CurrentRealm,
        _options: &RTCOfferOptions,
    ) -> RootedPromise {
        let p = Promise::new_in_realm(current_realm);
        if self.closed.get() {
            p.reject_error(current_realm, Error::InvalidState(None));
            return p;
        }
        self.offer_promises
            .safe_borrow_mut(current_realm.no_gc())
            .push(p.to_traced());
        self.create_offer();
        p
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-createoffer>
    fn CreateAnswer(
        &self,
        current_realm: &mut CurrentRealm,
        _options: &RTCAnswerOptions,
    ) -> RootedPromise {
        let p = Promise::new_in_realm(current_realm);
        if self.closed.get() {
            p.reject_error(current_realm, Error::InvalidState(None));
            return p;
        }
        self.answer_promises
            .safe_borrow_mut(current_realm.no_gc())
            .push(p.to_traced());
        self.create_answer();
        p
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-localdescription>
    fn GetLocalDescription(&self) -> Option<DomRoot<RTCSessionDescription>> {
        self.GetPendingLocalDescription()
            .or_else(|| self.GetCurrentLocalDescription())
    }

    fn GetCurrentLocalDescription(&self) -> Option<DomRoot<RTCSessionDescription>> {
        self.current_local_description.get()
    }

    fn GetPendingLocalDescription(&self) -> Option<DomRoot<RTCSessionDescription>> {
        self.pending_local_description.get()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-remotedescription>
    fn GetRemoteDescription(&self) -> Option<DomRoot<RTCSessionDescription>> {
        self.GetPendingRemoteDescription()
            .or_else(|| self.GetCurrentRemoteDescription())
    }

    fn GetCurrentRemoteDescription(&self) -> Option<DomRoot<RTCSessionDescription>> {
        self.current_remote_description.get()
    }

    fn GetPendingRemoteDescription(&self) -> Option<DomRoot<RTCSessionDescription>> {
        self.pending_remote_description.get()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-setlocaldescription>
    fn SetLocalDescription(
        &self,
        current_realm: &mut CurrentRealm,
        desc: &RTCLocalSessionDescriptionInit,
    ) -> RootedPromise {
        // XXXManishearth validate the current state
        let p = Promise::new_in_realm(current_realm);
        if self.closed.get() {
            p.reject_error(
                current_realm,
                Error::InvalidState(Some("Peer connection is closed.".to_owned())),
            );
            return p;
        }
        let type_ = desc
            .type_
            .unwrap_or_else(|| match self.signaling_state.get() {
                RTCSignalingState::Stable
                | RTCSignalingState::Have_local_offer
                | RTCSignalingState::Have_remote_pranswer => RTCSdpType::Offer,
                _ => RTCSdpType::Answer,
            });
        let mut desc: SessionDescription = (&RTCSessionDescriptionInit {
            type_,
            sdp: desc.sdp.clone(),
        })
            .convert();
        if desc.sdp.is_empty() {
            let previously_generated = match desc.type_ {
                SdpType::Offer => self.last_created_offer.borrow().clone(),
                SdpType::Answer | SdpType::Pranswer => self.last_created_answer.borrow().clone(),
                SdpType::Rollback => None,
            };
            if let Some(sdp) = previously_generated {
                desc.sdp = sdp;
            }
        }
        let trusted_promise = TrustedPromise::from(&p);
        if !desc.sdp.is_empty() || desc.type_ == SdpType::Rollback {
            self.apply_local_description(desc, trusted_promise);
            return p;
        }

        let this = Trusted::new(self);
        let task_source = self
            .global()
            .task_manager()
            .networking_task_source()
            .to_sendable();
        let kind = desc.type_;
        let callback = WebRtcCallback::<SessionDescription>::new(move |result| {
            task_source.queue(task!(implicit_local_description_created: move |cx| {
                let this = this.root();
                if this.closed.get() {
                    return;
                }
                match result {
                    Ok(mut description) => {
                        if kind == SdpType::Offer {
                            *this.last_created_offer.borrow_mut() = Some(description.sdp.clone());
                        } else {
                            *this.last_created_answer.borrow_mut() = Some(description.sdp.clone());
                        }
                        description.type_ = kind;
                        this.apply_local_description(description, trusted_promise);
                    },
                    Err(error) => trusted_promise.root(cx).reject_error(cx, Self::backend_operation_error(error)),
                }
            }));
        });
        let controller = self.controller.borrow();
        let controller = controller.as_ref().unwrap();
        if kind == SdpType::Offer {
            controller.create_offer(callback);
        } else {
            controller.create_answer(callback);
        }
        p
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-setremotedescription>
    fn SetRemoteDescription(
        &self,
        current_realm: &mut CurrentRealm,
        desc: &RTCSessionDescriptionInit,
    ) -> RootedPromise {
        // XXXManishearth validate the current state
        let p = Promise::new_in_realm(current_realm);
        if self.closed.get() {
            p.reject_error(
                current_realm,
                Error::InvalidState(Some("Peer connection is closed.".to_owned())),
            );
            return p;
        }
        let this = Trusted::new(self);
        let desc: SessionDescription = desc.convert();
        let trusted_promise = TrustedPromise::from(&p);
        let task_source = self
            .global()
            .task_manager()
            .networking_task_source()
            .to_sendable();
        self.controller
            .borrow()
            .as_ref()
            .unwrap()
            .set_remote_description(
                desc.clone(),
                WebRtcCallback::new(move |result| {
                    task_source.queue(task!(remote_description_set: move |current_realm| {
                        let this = this.root();
                        if this.closed.get() {
                            return;
                        }
                        let promise = trusted_promise.root(current_realm);
                        if let Err(error) = result {
                            promise.reject_error(current_realm, Self::backend_operation_error(error));
                            return;
                        }
                        this.update_description(current_realm, DescriptionType::Remote, desc);
                        promise.resolve_native(current_realm, &())
                    }));
                }),
            );
        p
    }

    /// <https://w3c.github.io/webrtc-pc/#legacy-interface-extensions>
    fn AddStream(&self, stream: &MediaStream) {
        let tracks = stream.get_tracks();
        if !tracks.is_empty() {
            self.invalidate_generated_descriptions();
        }
        for track in &*tracks {
            self.controller
                .borrow()
                .as_ref()
                .unwrap()
                .add_stream(&track.id());
        }
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-icegatheringstate>
    fn IceGatheringState(&self) -> RTCIceGatheringState {
        self.gathering_state.get()
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-iceconnectionstate>
    fn IceConnectionState(&self) -> RTCIceConnectionState {
        self.ice_connection_state.get()
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-signalingstate>
    fn SignalingState(&self) -> RTCSignalingState {
        self.signaling_state.get()
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-close>
    fn Close(&self, cx: &mut JSContext) {
        // Step 1
        if self.closed.get() {
            return;
        }
        // Step 2
        self.closed.set(true);
        for transceiver in self.transceivers.borrow().iter() {
            transceiver.receiver().track().end();
        }
        self.offer_promises.safe_borrow_mut(cx.no_gc()).clear();
        self.answer_promises.safe_borrow_mut(cx.no_gc()).clear();

        // Step 4
        self.signaling_state.set(RTCSignalingState::Closed);

        // Step 5 handled by backend
        self.controller
            .safe_borrow_mut(cx.no_gc())
            .as_ref()
            .unwrap()
            .quit();

        // Step 6
        for val in self.data_channels.borrow().values() {
            val.mark_closed();
        }
        self.data_channels.safe_borrow_mut(cx.no_gc()).clear();

        // Step 7-10
        // (no current support for transports, etc)

        // Step 11
        self.ice_connection_state.set(RTCIceConnectionState::Closed);

        // Step 11
        // (no current support for connection state)
    }

    /// <https://www.w3.org/TR/webrtc/#dom-peerconnection-createdatachannel>
    fn CreateDataChannel(
        &self,
        cx: &mut JSContext,
        label: USVString,
        init: &RTCDataChannelInit,
    ) -> Fallible<DomRoot<RTCDataChannel>> {
        if self.closed.get() {
            return Err(Error::InvalidState(Some(
                "Peer connection is closed.".to_owned(),
            )));
        }
        if label.0.len() > u16::MAX as usize || init.protocol.0.len() > u16::MAX as usize {
            return Err(Error::Type(
                c"Data channel label or protocol exceeds 65535 bytes".to_owned(),
            ));
        }
        if init.maxPacketLifeTime.is_some() && init.maxRetransmits.is_some() {
            return Err(Error::Type(
                c"Only one data channel reliability limit may be set".to_owned(),
            ));
        }
        if init.negotiated && !matches!(init.id, Some(0..=65534)) {
            return Err(Error::Type(
                c"A negotiated data channel requires an ID from 0 to 65534".to_owned(),
            ));
        }

        let mut backend_init: DataChannelInit = init.convert();
        backend_init.label = label.0.clone();
        if !init.negotiated {
            backend_init.id = None;
        }
        let channel_id = self
            .controller
            .borrow()
            .as_ref()
            .and_then(|controller| controller.create_data_channel(backend_init.clone()))
            .ok_or_else(|| {
                Error::Operation(Some("Could not create a WebRTC data channel.".to_owned()))
            })?;
        if self.data_channels.borrow().is_empty() {
            self.invalidate_generated_descriptions();
        }
        Ok(RTCDataChannel::new(
            cx,
            &self.global(),
            self,
            backend_init,
            channel_id,
        ))
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-addtransceiver>
    fn AddTransceiver(
        &self,
        cx: &mut JSContext,
        track_or_kind: MediaStreamTrackOrString,
        init: &RTCRtpTransceiverInit,
    ) -> Fallible<DomRoot<RTCRtpTransceiver>> {
        let (kind, track) = match &track_or_kind {
            MediaStreamTrackOrString::MediaStreamTrack(track) => (track.ty(), Some(&**track)),
            MediaStreamTrackOrString::String(kind) => (
                match &*kind.str() {
                    "audio" => MediaStreamType::Audio,
                    "video" => MediaStreamType::Video,
                    _ => return Err(Error::Type(c"Expected audio or video".to_owned())),
                },
                None,
            ),
        };
        if self.closed.get() {
            return Err(Error::InvalidState(Some(
                "Peer connection is closed.".to_owned(),
            )));
        }
        let mut rids = std::collections::HashSet::new();
        for encoding in &init.sendEncodings {
            if let Some(rid) = &encoding.parent.rid {
                let rid = rid.str();
                if rid.is_empty()
                    || rid.len() > 16
                    || !rid
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
                    || !rids.insert(rid.to_string())
                {
                    return Err(Error::Type(
                        c"Invalid or duplicate RTP stream identifier".to_owned(),
                    ));
                }
            }
            if kind == MediaStreamType::Video
                && encoding
                    .scaleResolutionDownBy
                    .is_some_and(|scale| *scale < 1.0)
            {
                return Err(Error::Range(
                    c"scaleResolutionDownBy must be at least 1".to_owned(),
                ));
            }
        }
        if !rids.is_empty() && rids.len() != init.sendEncodings.len() {
            return Err(Error::Type(
                c"All RTP encodings must specify a RID".to_owned(),
            ));
        }
        self.create_transceiver(
            cx,
            kind,
            track,
            init.direction,
            first_stream_id(init.streams.first().map(|stream| &**stream)),
        )
    }

    fn GetTransceivers(&self) -> Vec<DomRoot<RTCRtpTransceiver>> {
        self.transceivers
            .borrow()
            .iter()
            .map(|item| DomRoot::from_ref(&**item))
            .collect()
    }

    fn GetReceivers(&self) -> Vec<DomRoot<RTCRtpReceiver>> {
        if self.closed.get() {
            return Vec::new();
        }
        self.transceivers
            .borrow()
            .iter()
            .map(|item| DomRoot::from_ref(item.receiver()))
            .collect()
    }

    fn GetSenders(&self) -> Vec<DomRoot<RTCRtpSender>> {
        if self.closed.get() {
            return Vec::new();
        }
        self.transceivers
            .borrow()
            .iter()
            .map(|item| DomRoot::from_ref(item.sender()))
            .collect()
    }

    fn AddTrack(
        &self,
        cx: &mut JSContext,
        track: &MediaStreamTrack,
        streams: &[&MediaStream],
    ) -> Fallible<DomRoot<RTCRtpSender>> {
        let controller = self
            .media_controller()
            .ok_or_else(|| Error::InvalidState(Some("Peer connection is closed.".to_owned())))?;
        let stream_id = first_stream_id(streams.first().copied());
        let transceivers = self.transceivers.borrow();
        if transceivers.iter().any(|item| {
            item.sender()
                .track()
                .as_deref()
                .is_some_and(|other| std::ptr::eq(track, other))
        }) {
            return Err(Error::InvalidAccess(Some(
                "The peer connection already sends this track.".to_owned(),
            )));
        }
        if let Some(item) = transceivers
            .iter()
            .find(|item| item.can_reuse_sender(track.ty()))
        {
            let direction = match item.preferred_direction() {
                RTCRtpTransceiverDirection::Recvonly => RTCRtpTransceiverDirection::Sendrecv,
                RTCRtpTransceiverDirection::Inactive => RTCRtpTransceiverDirection::Sendonly,
                direction => direction,
            };
            controller
                .set_transceiver_track(
                    item.id(),
                    Some(track.id()),
                    Some(stream_id),
                    Some(backend_direction(direction)?),
                )
                .map_err(Self::backend_operation_error)?;
            item.sender().set_track(Some(track));
            item.set_preferred_direction(direction);
            self.invalidate_generated_descriptions();
            return Ok(DomRoot::from_ref(item.sender()));
        }
        drop(transceivers);
        let transceiver = self.create_transceiver(
            cx,
            track.ty(),
            Some(track),
            RTCRtpTransceiverDirection::Sendrecv,
            stream_id,
        )?;
        Ok(DomRoot::from_ref(transceiver.sender()))
    }

    fn RemoveTrack(&self, sender: &RTCRtpSender) -> Result<(), Error> {
        let controller = self
            .media_controller()
            .ok_or_else(|| Error::InvalidState(Some("Peer connection is closed.".to_owned())))?;
        let transceivers = self.transceivers.borrow();
        let transceiver = transceivers
            .iter()
            .find(|item| std::ptr::eq(item.sender(), sender))
            .ok_or_else(|| {
                Error::InvalidAccess(Some(
                    "The sender belongs to a different peer connection.".to_owned(),
                ))
            })?;
        if sender.track().is_none() {
            return Ok(());
        }
        let direction = match transceiver.preferred_direction() {
            RTCRtpTransceiverDirection::Sendrecv => RTCRtpTransceiverDirection::Recvonly,
            RTCRtpTransceiverDirection::Sendonly => RTCRtpTransceiverDirection::Inactive,
            direction => direction,
        };
        controller
            .set_transceiver_track(
                transceiver.id(),
                None,
                None,
                Some(backend_direction(direction)?),
            )
            .map_err(Self::backend_operation_error)?;
        sender.set_track(None);
        transceiver.set_preferred_direction(direction);
        self.invalidate_generated_descriptions();
        Ok(())
    }
}

fn first_stream_id(stream: Option<&MediaStream>) -> String {
    stream.map_or_else(|| "-".to_owned(), |stream| String::from(stream.Id()))
}

impl Convert<RTCSessionDescriptionInit> for SessionDescription {
    fn convert(self) -> RTCSessionDescriptionInit {
        let type_ = match self.type_ {
            SdpType::Answer => RTCSdpType::Answer,
            SdpType::Offer => RTCSdpType::Offer,
            SdpType::Pranswer => RTCSdpType::Pranswer,
            SdpType::Rollback => RTCSdpType::Rollback,
        };
        RTCSessionDescriptionInit {
            type_,
            sdp: self.sdp.into(),
        }
    }
}

impl Convert<SessionDescription> for &RTCSessionDescriptionInit {
    fn convert(self) -> SessionDescription {
        let type_ = match self.type_ {
            RTCSdpType::Answer => SdpType::Answer,
            RTCSdpType::Offer => SdpType::Offer,
            RTCSdpType::Pranswer => SdpType::Pranswer,
            RTCSdpType::Rollback => SdpType::Rollback,
        };
        SessionDescription {
            type_,
            sdp: self.sdp.to_string(),
        }
    }
}

impl Convert<RTCIceGatheringState> for GatheringState {
    fn convert(self) -> RTCIceGatheringState {
        match self {
            GatheringState::New => RTCIceGatheringState::New,
            GatheringState::Gathering => RTCIceGatheringState::Gathering,
            GatheringState::Complete => RTCIceGatheringState::Complete,
        }
    }
}

impl Convert<RTCIceConnectionState> for IceConnectionState {
    fn convert(self) -> RTCIceConnectionState {
        match self {
            IceConnectionState::New => RTCIceConnectionState::New,
            IceConnectionState::Checking => RTCIceConnectionState::Checking,
            IceConnectionState::Connected => RTCIceConnectionState::Connected,
            IceConnectionState::Completed => RTCIceConnectionState::Completed,
            IceConnectionState::Disconnected => RTCIceConnectionState::Disconnected,
            IceConnectionState::Failed => RTCIceConnectionState::Failed,
            IceConnectionState::Closed => RTCIceConnectionState::Closed,
        }
    }
}

impl Convert<RTCSignalingState> for SignalingState {
    fn convert(self) -> RTCSignalingState {
        match self {
            SignalingState::Stable => RTCSignalingState::Stable,
            SignalingState::HaveLocalOffer => RTCSignalingState::Have_local_offer,
            SignalingState::HaveRemoteOffer => RTCSignalingState::Have_remote_offer,
            SignalingState::HaveLocalPranswer => RTCSignalingState::Have_local_pranswer,
            SignalingState::HaveRemotePranswer => RTCSignalingState::Have_remote_pranswer,
            SignalingState::Closed => RTCSignalingState::Closed,
        }
    }
}
