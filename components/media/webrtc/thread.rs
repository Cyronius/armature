/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::mpsc::{Sender, channel};
use std::thread;

use log::error;
use malloc_size_of_derive::MallocSizeOf;

use crate::datachannel::{DataChannelEvent, DataChannelId, DataChannelInit, DataChannelMessage};
use crate::{
    BundlePolicy, DescriptionType, IceCandidate, MediaStreamId, SdpType, SessionDescription,
    StatsEntry, TransceiverDirection, TransceiverId, TransceiverInit, TransceiverState,
    WebRtcBackend, WebRtcCallback, WebRtcControllerBackend, WebRtcError, WebRtcResult,
    WebRtcSignaller,
};

#[derive(Clone, MallocSizeOf)]
/// Entry point for all client webrtc interactions.
pub struct WebRtcController {
    sender: Sender<RtcThreadEvent>,
}

impl WebRtcController {
    pub fn new<T: WebRtcBackend>(signaller: Box<dyn WebRtcSignaller>) -> Self {
        let (sender, receiver) = channel();

        let t = WebRtcController { sender };

        let mut controller = T::construct_webrtc_controller(signaller, t.clone());

        thread::spawn(move || {
            while let Ok(event) = receiver.recv() {
                if !handle_rtc_event(&mut controller, event) {
                    // shut down event loop
                    break;
                }
            }
        });

        t
    }
    pub fn configure(&self, stun_server: String, policy: BundlePolicy) {
        let _ = self
            .sender
            .send(RtcThreadEvent::ConfigureStun(stun_server, policy));
    }
    pub fn set_remote_description(&self, desc: SessionDescription, cb: WebRtcCallback<()>) {
        let _ = self
            .sender
            .send(RtcThreadEvent::SetRemoteDescription(desc, cb));
    }
    pub fn set_local_description(&self, desc: SessionDescription, cb: WebRtcCallback<()>) {
        let _ = self
            .sender
            .send(RtcThreadEvent::SetLocalDescription(desc, cb));
    }
    pub fn add_ice_candidate(&self, candidate: IceCandidate) {
        let _ = self.sender.send(RtcThreadEvent::AddIceCandidate(candidate));
    }
    pub fn create_offer(&self, cb: WebRtcCallback<SessionDescription>) {
        let _ = self.sender.send(RtcThreadEvent::CreateOffer(cb));
    }
    pub fn create_answer(&self, cb: WebRtcCallback<SessionDescription>) {
        let _ = self.sender.send(RtcThreadEvent::CreateAnswer(cb));
    }
    pub fn add_stream(&self, stream: &MediaStreamId) {
        let _ = self.sender.send(RtcThreadEvent::AddStream(*stream));
    }
    pub fn restart_ice(&self) {
        let _ = self.sender.send(RtcThreadEvent::RestartIce);
    }
    pub fn get_stats(&self) -> Vec<StatsEntry> {
        let (sender, receiver) = channel();
        let _ = self.sender.send(RtcThreadEvent::GetStats(sender));
        receiver.recv().unwrap_or_default()
    }
    fn transceiver_operation<T>(
        &self,
        event: impl FnOnce(Sender<Result<T, WebRtcError>>) -> RtcThreadEvent,
    ) -> Result<T, WebRtcError> {
        let (sender, receiver) = channel();
        self.sender
            .send(event(sender))
            .map_err(|_| WebRtcError::from("The WebRTC controller has stopped"))?;
        receiver
            .recv()
            .map_err(|_| WebRtcError::from("The WebRTC controller has stopped"))?
    }

    pub fn add_transceiver(&self, init: TransceiverInit) -> Result<TransceiverState, WebRtcError> {
        self.transceiver_operation(|reply| RtcThreadEvent::AddTransceiver(init, reply))
    }

    pub fn transceiver_states(&self) -> Result<Vec<TransceiverState>, WebRtcError> {
        self.transceiver_operation(RtcThreadEvent::TransceiverStates)
    }

    pub fn set_transceiver_direction(
        &self,
        id: TransceiverId,
        direction: TransceiverDirection,
    ) -> WebRtcResult {
        self.transceiver_operation(|reply| {
            RtcThreadEvent::SetTransceiverDirection(id, direction, reply)
        })
    }

    pub fn set_transceiver_track(
        &self,
        id: TransceiverId,
        track: Option<MediaStreamId>,
        stream_id: Option<String>,
        direction: Option<TransceiverDirection>,
    ) -> WebRtcResult {
        self.transceiver_operation(|reply| {
            RtcThreadEvent::SetTransceiverTrack(id, track, stream_id, direction, reply)
        })
    }

    pub fn data_channel_outstanding(&self, id: &DataChannelId) -> u32 {
        let (sender, receiver) = channel();
        let _ = self
            .sender
            .send(RtcThreadEvent::DataChannelOutstanding(*id, sender));
        receiver.recv().unwrap_or(u32::MAX)
    }

    pub fn create_data_channel(&self, init: DataChannelInit) -> Option<DataChannelId> {
        let (sender, receiver) = channel();
        self.sender
            .send(RtcThreadEvent::CreateDataChannel(init, sender))
            .ok()?;
        receiver.recv().ok().flatten()
    }
    pub fn send_data_channel_message(
        &self,
        id: &DataChannelId,
        message: DataChannelMessage,
    ) -> WebRtcResult {
        self.sender
            .send(RtcThreadEvent::SendDataChannelMessage(*id, message))
            .map_err(|_| WebRtcError::Backend("The data channel controller has stopped".to_owned()))
    }
    pub fn close_data_channel(&self, id: &DataChannelId) {
        let _ = self.sender.send(RtcThreadEvent::CloseDataChannel(*id));
    }
    pub fn set_data_channel_buffered_amount_low_threshold(
        &self,
        id: &DataChannelId,
        threshold: u32,
    ) {
        let _ = self
            .sender
            .send(RtcThreadEvent::SetDataChannelBufferedAmountLowThreshold(
                *id, threshold,
            ));
    }

    /// This should not be invoked by clients
    pub fn internal_event(&self, event: InternalEvent) {
        let _ = self.sender.send(RtcThreadEvent::InternalEvent(event));
    }

    pub fn quit(&self) {
        let _ = self.sender.send(RtcThreadEvent::Quit);
    }
}

pub enum RtcThreadEvent {
    ConfigureStun(String, BundlePolicy),
    SetRemoteDescription(SessionDescription, WebRtcCallback<()>),
    SetLocalDescription(SessionDescription, WebRtcCallback<()>),
    AddIceCandidate(IceCandidate),
    CreateOffer(WebRtcCallback<SessionDescription>),
    CreateAnswer(WebRtcCallback<SessionDescription>),
    AddStream(MediaStreamId),
    RestartIce,
    GetStats(Sender<Vec<StatsEntry>>),
    AddTransceiver(
        TransceiverInit,
        Sender<Result<TransceiverState, WebRtcError>>,
    ),
    TransceiverStates(Sender<Result<Vec<TransceiverState>, WebRtcError>>),
    SetTransceiverDirection(TransceiverId, TransceiverDirection, Sender<WebRtcResult>),
    SetTransceiverTrack(
        TransceiverId,
        Option<MediaStreamId>,
        Option<String>,
        Option<TransceiverDirection>,
        Sender<WebRtcResult>,
    ),
    DataChannelOutstanding(DataChannelId, Sender<u32>),
    CreateDataChannel(DataChannelInit, Sender<Option<DataChannelId>>),
    CloseDataChannel(DataChannelId),
    SetDataChannelBufferedAmountLowThreshold(DataChannelId, u32),
    SendDataChannelMessage(DataChannelId, DataChannelMessage),
    InternalEvent(InternalEvent),
    Quit,
}

/// To allow everything to occur on the event loop,
/// the backend may need to send signals to itself
///
/// This is a somewhat leaky abstraction, but we don't
/// plan on having too many backends anyway
pub enum InternalEvent {
    OnNegotiationNeeded,
    OnIceCandidate(IceCandidate),
    OnIceCandidateError {
        address: String,
        port: u16,
        url: String,
        error_code: u16,
        error_text: String,
    },
    OnIncomingMedia(MediaStreamId),
    OnDataChannelEvent(DataChannelId, DataChannelEvent),
    DataChannelBufferChanged(DataChannelId),
    DescriptionAdded(
        WebRtcCallback<()>,
        DescriptionType,
        SdpType,
        /* remote offer generation */ u32,
    ),
    UpdateSignalingState,
    UpdateGatheringState,
    UpdateIceConnectionState,
}

pub fn handle_rtc_event(
    controller: &mut dyn WebRtcControllerBackend,
    event: RtcThreadEvent,
) -> bool {
    let result = match event {
        RtcThreadEvent::ConfigureStun(server, policy) => controller.configure(&server, policy),
        RtcThreadEvent::SetRemoteDescription(desc, cb) => {
            controller.set_remote_description(desc, cb);
            Ok(())
        },
        RtcThreadEvent::SetLocalDescription(desc, cb) => {
            controller.set_local_description(desc, cb);
            Ok(())
        },
        RtcThreadEvent::AddIceCandidate(candidate) => controller.add_ice_candidate(candidate),
        RtcThreadEvent::CreateOffer(cb) => {
            controller.create_offer(cb);
            Ok(())
        },
        RtcThreadEvent::CreateAnswer(cb) => {
            controller.create_answer(cb);
            Ok(())
        },
        RtcThreadEvent::AddStream(media) => controller.add_stream(&media),
        RtcThreadEvent::RestartIce => controller.restart_ice(),
        RtcThreadEvent::GetStats(sender) => {
            let _ = sender.send(controller.get_stats());
            Ok(())
        },
        RtcThreadEvent::AddTransceiver(init, reply) => {
            let _ = reply.send(controller.add_transceiver(init));
            Ok(())
        },
        RtcThreadEvent::TransceiverStates(reply) => {
            let _ = reply.send(controller.transceiver_states());
            Ok(())
        },
        RtcThreadEvent::SetTransceiverDirection(id, direction, reply) => {
            let _ = reply.send(controller.set_transceiver_direction(id, direction));
            Ok(())
        },
        RtcThreadEvent::SetTransceiverTrack(id, track, stream_id, direction, reply) => {
            let _ = reply.send(controller.set_transceiver_track(id, track, stream_id, direction));
            Ok(())
        },
        RtcThreadEvent::DataChannelOutstanding(id, sender) => {
            let _ = sender.send(controller.data_channel_outstanding(&id));
            Ok(())
        },
        RtcThreadEvent::CreateDataChannel(init, sender) => controller
            .create_data_channel(&init)
            .map(|id| {
                let _ = sender.send(Some(id));
            })
            .inspect_err(|_| {
                let _ = sender.send(None);
            }),
        RtcThreadEvent::CloseDataChannel(id) => controller.close_data_channel(&id),
        RtcThreadEvent::SetDataChannelBufferedAmountLowThreshold(id, threshold) => {
            controller.set_data_channel_buffered_amount_low_threshold(&id, threshold)
        },
        RtcThreadEvent::SendDataChannelMessage(id, message) => {
            controller.send_data_channel_message(&id, &message)
        },
        RtcThreadEvent::InternalEvent(e) => controller.internal_event(e),
        RtcThreadEvent::Quit => {
            controller.quit();
            return false;
        },
    };
    if let Err(e) = result {
        error!("WebRTC backend encountered error: {:?}", e);
    }
    true
}
