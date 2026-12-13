/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern crate log;
extern crate servo_media_streams;
extern crate uuid;

use std::fmt::Display;
use std::str::FromStr;

use servo_media_streams::MediaStreamType;
use servo_media_streams::registry::{MediaStreamId, RegisteredStream};

pub mod datachannel;
pub mod thread;

pub use datachannel::{
    DataChannelEvent, DataChannelId, DataChannelInit, DataChannelMessage, DataChannelState,
};
pub use thread::WebRtcController;

#[derive(Debug)]
pub enum WebRtcError {
    Backend(String),
}

pub type WebRtcResult = Result<(), WebRtcError>;
pub type WebRtcDataChannelResult = Result<DataChannelId, WebRtcError>;

pub type TransceiverId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransceiverDirection {
    SendRecv,
    SendOnly,
    RecvOnly,
    Inactive,
}

pub struct TransceiverInit {
    pub kind: MediaStreamType,
    pub direction: TransceiverDirection,
    pub track: Option<MediaStreamId>,
    pub stream_id: Option<String>,
}

pub struct TransceiverState {
    pub id: TransceiverId,
    pub kind: MediaStreamType,
    pub receiver_track: std::sync::Arc<RegisteredStream>,
    pub mid: Option<String>,
    pub direction: TransceiverDirection,
    pub current_direction: Option<TransceiverDirection>,
    pub remote_sending: bool,
    pub remote_stream_ids: Option<Vec<String>>,
}

/// A completion sent back to script even if the media thread drops the operation.
pub struct WebRtcCallback<T>(Option<Box<dyn FnOnce(Result<T, WebRtcError>) + Send>>);

impl<T> WebRtcCallback<T> {
    pub fn new(callback: impl FnOnce(Result<T, WebRtcError>) + Send + 'static) -> Self {
        Self(Some(Box::new(callback)))
    }

    pub fn complete(mut self, result: Result<T, WebRtcError>) {
        if let Some(callback) = self.0.take() {
            callback(result);
        }
    }
}

impl<T> Drop for WebRtcCallback<T> {
    fn drop(&mut self) {
        if let Some(callback) = self.0.take() {
            callback(Err(WebRtcError::from("WebRTC operation did not complete")));
        }
    }
}

impl<T: Display> From<T> for WebRtcError {
    fn from(x: T) -> Self {
        WebRtcError::Backend(x.to_string())
    }
}

/// This trait is implemented by backends and should never be used directly by
/// the client. Use WebRtcController instead
pub trait WebRtcControllerBackend: Send {
    fn configure(&mut self, stun_server: &str, policy: BundlePolicy) -> WebRtcResult;
    fn set_remote_description(&mut self, _: SessionDescription, cb: WebRtcCallback<()>);
    fn set_local_description(&mut self, _: SessionDescription, cb: WebRtcCallback<()>);
    fn add_ice_candidate(&mut self, candidate: IceCandidate) -> WebRtcResult;
    fn create_offer(&mut self, cb: WebRtcCallback<SessionDescription>);
    fn create_answer(&mut self, cb: WebRtcCallback<SessionDescription>);
    fn add_stream(&mut self, stream: &MediaStreamId) -> WebRtcResult;
    /// Request an ICE restart on the next offer. Default: no-op (backends
    /// without ICE restart support).
    fn restart_ice(&mut self) -> WebRtcResult {
        Ok(())
    }
    /// Gather stats entries (id/type/timestamp). Default: none.
    fn get_stats(&mut self) -> Vec<StatsEntry> {
        Vec::new()
    }
    fn add_transceiver(&mut self, init: TransceiverInit) -> Result<TransceiverState, WebRtcError>;
    fn transceiver_states(&mut self) -> Result<Vec<TransceiverState>, WebRtcError>;
    fn set_transceiver_direction(
        &mut self,
        id: TransceiverId,
        direction: TransceiverDirection,
    ) -> WebRtcResult;
    fn set_transceiver_track(
        &mut self,
        id: TransceiverId,
        track: Option<MediaStreamId>,
        stream_id: Option<String>,
        direction: Option<TransceiverDirection>,
    ) -> WebRtcResult;

    /// Bytes handed to `send` that the backend has not yet released
    /// (acknowledged or abandoned). Default: `u32::MAX` (unknown), so
    /// callers fall back to event-driven accounting.
    fn data_channel_outstanding(&mut self, _: &DataChannelId) -> u32 {
        u32::MAX
    }

    /// Forward a script `bufferedAmountLowThreshold` change to the
    /// backend so its low-water events fire at the user's watermark.
    /// Default: no-op.
    fn set_data_channel_buffered_amount_low_threshold(
        &mut self,
        _: &DataChannelId,
        _: u32,
    ) -> WebRtcResult {
        Ok(())
    }

    fn create_data_channel(&mut self, init: &DataChannelInit) -> WebRtcDataChannelResult;
    fn close_data_channel(&mut self, channel: &DataChannelId) -> WebRtcResult;
    fn send_data_channel_message(
        &mut self,
        channel: &DataChannelId,
        message: &DataChannelMessage,
    ) -> WebRtcResult;

    fn internal_event(&mut self, event: thread::InternalEvent) -> WebRtcResult;
    fn quit(&mut self);
}

pub trait WebRtcSignaller: Send {
    fn on_ice_candidate(&self, controller: &WebRtcController, candidate: IceCandidate);
    fn on_negotiation_needed(&self, controller: &WebRtcController);
    fn close(&self);
    fn on_incoming_media(&self, track: MediaStreamId);

    fn update_signaling_state(&self, _: SignalingState) {}
    fn update_gathering_state(&self, _: GatheringState) {}
    fn update_ice_connection_state(&self, _: IceConnectionState) {}

    fn on_data_channel_event(&self, _: DataChannelId, _: DataChannelEvent, _: &WebRtcController) {}

    #[allow(clippy::too_many_arguments)]
    fn on_ice_candidate_error(
        &self,
        _: &WebRtcController,
        _: String,
        _: u16,
        _: String,
        _: u16,
        _: String,
    ) {
    }
}

pub trait WebRtcBackend {
    type Controller: WebRtcControllerBackend + 'static;

    fn construct_webrtc_controller(
        signaller: Box<dyn WebRtcSignaller>,
        thread: WebRtcController,
    ) -> Self::Controller;
}

/// A single stats report entry as exposed to script: the W3C
/// `RTCStats` base members (`type`, `id`, `timestamp`).
#[derive(Clone, Debug)]
pub struct StatsEntry {
    pub id: String,
    pub type_: String,
    pub timestamp: f64,
}

/// <https://www.w3.org/TR/webrtc/#rtcsdptype>
#[derive(Copy, Clone, Hash, Debug, PartialEq, Eq)]
pub enum SdpType {
    Answer,
    Offer,
    Pranswer,
    Rollback,
}

#[derive(Copy, Clone, Hash, Debug, PartialEq, Eq)]
pub enum DescriptionType {
    Local,
    Remote,
}

impl SdpType {
    pub fn as_str(self) -> &'static str {
        match self {
            SdpType::Answer => "answer",
            SdpType::Offer => "offer",
            SdpType::Pranswer => "pranswer",
            SdpType::Rollback => "rollback",
        }
    }
}

impl FromStr for SdpType {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        Ok(match s {
            "answer" => SdpType::Answer,
            "offer" => SdpType::Offer,
            "pranswer" => SdpType::Pranswer,
            "rollback" => SdpType::Rollback,
            _ => return Err(()),
        })
    }
}

/// <https://www.w3.org/TR/webrtc/#rtcsessiondescription-class>
///
/// <https://developer.mozilla.org/en-US/docs/Web/API/RTCSessionDescription>
#[derive(Clone, Hash, Debug, PartialEq, Eq)]
pub struct SessionDescription {
    pub type_: SdpType,
    pub sdp: String,
}

/// <https://www.w3.org/TR/webrtc/#rtcicecandidate-interface>
///
/// <https://developer.mozilla.org/en-US/docs/Web/API/RTCIceCandidate>
#[derive(Clone, Hash, Debug, PartialEq, Eq)]
pub struct IceCandidate {
    pub sdp_mline_index: u32,
    pub candidate: String,
    // XXXManishearth this is missing a bunch
}

/// <https://developer.mozilla.org/en-US/docs/Web/API/RTCPeerConnection#RTCBundlePolicy_enum>
#[derive(Clone, Copy, Hash, Debug, PartialEq, Eq)]
pub enum BundlePolicy {
    Balanced,
    MaxCompat,
    MaxBundle,
}

impl BundlePolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            BundlePolicy::Balanced => "balanced",
            BundlePolicy::MaxCompat => "max-compat",
            BundlePolicy::MaxBundle => "max-bundle",
        }
    }
}

/// <https://www.w3.org/TR/webrtc/#rtcsignalingstate-enum>
#[derive(Clone, Copy, Hash, Debug, PartialEq, Eq)]
pub enum SignalingState {
    Stable,
    HaveLocalOffer,
    HaveRemoteOffer,
    HaveLocalPranswer,
    HaveRemotePranswer,
    Closed,
}

/// <https://www.w3.org/TR/webrtc/#rtcicegatheringstate-enum>
#[derive(Clone, Copy, Hash, Debug, PartialEq, Eq)]
pub enum GatheringState {
    New,
    Gathering,
    Complete,
}

/// <https://www.w3.org/TR/webrtc/#rtciceconnectionstate-enum>
#[derive(Clone, Copy, Hash, Debug, PartialEq, Eq)]
pub enum IceConnectionState {
    New,
    Checking,
    Connected,
    Completed,
    Disconnected,
    Failed,
    Closed,
}
