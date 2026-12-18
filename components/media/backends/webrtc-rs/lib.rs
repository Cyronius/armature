/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::any::Any;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bytes::BytesMut;
use log::warn;
use servo_media_streams::registry::{
    MediaStreamId, RegisteredStream, get_stream, register_stream, unregister_stream,
};
use servo_media_streams::{LiveVideoFrame, MediaStream, MediaStreamType};
use servo_media_webrtc::datachannel::{
    DataChannelEvent, DataChannelId, DataChannelInit, DataChannelMessage, DataChannelState,
};
use servo_media_webrtc::thread::InternalEvent;
use servo_media_webrtc::{
    BundlePolicy, GatheringState, IceCandidate, IceConnectionState, SdpType, SessionDescription,
    SignalingState, StatsEntry, TransceiverDirection, TransceiverId, TransceiverInit,
    TransceiverState, WebRtcBackend, WebRtcCallback, WebRtcController as WebRtcThread,
    WebRtcControllerBackend, WebRtcDataChannelResult, WebRtcError, WebRtcResult, WebRtcSignaller,
};
use webrtc::data_channel::{DataChannel, DataChannelEvent as DcEvent};
use webrtc::media_stream::MediaStreamTrack;
use webrtc::media_stream::track_local::TrackLocal;
use webrtc::media_stream::track_local::static_sample::TrackLocalStaticSample;
use webrtc::media_stream::track_remote::{TrackRemote, TrackRemoteEvent};
use webrtc::peer_connection::{
    MediaEngine, PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler,
    RTCBundlePolicy, RTCConfigurationBuilder, RTCIceConnectionState, RTCIceGatheringState,
    RTCIceServer, RTCPeerConnectionIceErrorEvent, RTCPeerConnectionIceEvent, RTCSdpType,
    RTCSessionDescription, RTCSignalingState, Registry, StatsSelector,
    register_default_interceptors,
};
use webrtc::rtp_transceiver::RtpTransceiver;

pub struct PureRustBackend;

type DcMap = Arc<Mutex<HashMap<DataChannelId, Arc<dyn DataChannel>>>>;

fn be(e: impl std::fmt::Display) -> WebRtcError {
    WebRtcError::Backend(e.to_string())
}

fn map_signaling(s: RTCSignalingState) -> SignalingState {
    use RTCSignalingState::*;
    match s {
        Stable => SignalingState::Stable,
        HaveLocalOffer => SignalingState::HaveLocalOffer,
        HaveRemoteOffer => SignalingState::HaveRemoteOffer,
        HaveLocalPranswer => SignalingState::HaveLocalPranswer,
        HaveRemotePranswer => SignalingState::HaveRemotePranswer,
        _ => SignalingState::Closed,
    }
}

fn map_gathering(s: RTCIceGatheringState) -> GatheringState {
    use RTCIceGatheringState::*;
    match s {
        Gathering => GatheringState::Gathering,
        Complete => GatheringState::Complete,
        _ => GatheringState::New,
    }
}

fn map_ice_conn(s: RTCIceConnectionState) -> IceConnectionState {
    use RTCIceConnectionState::*;
    match s {
        Checking => IceConnectionState::Checking,
        Connected => IceConnectionState::Connected,
        Completed => IceConnectionState::Completed,
        Disconnected => IceConnectionState::Disconnected,
        Failed => IceConnectionState::Failed,
        Closed => IceConnectionState::Closed,
        _ => IceConnectionState::New,
    }
}

fn to_webrtc_desc(desc: &SessionDescription) -> Result<RTCSessionDescription, WebRtcError> {
    let r = match desc.type_ {
        SdpType::Offer => RTCSessionDescription::offer(desc.sdp.clone()),
        SdpType::Answer => RTCSessionDescription::answer(desc.sdp.clone()),
        SdpType::Pranswer => RTCSessionDescription::pranswer(desc.sdp.clone()),
        SdpType::Rollback => {
            let mut d = RTCSessionDescription::offer(
                "v=0\r\no=- 0 0 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\n".to_owned(),
            )
            .map_err(be)?;
            d.sdp_type = RTCSdpType::Rollback;
            d.sdp = String::new();
            return Ok(d);
        },
    };
    r.map_err(be)
}

fn from_webrtc_desc(d: &RTCSessionDescription) -> SessionDescription {
    let type_ = match d.sdp_type {
        RTCSdpType::Offer => SdpType::Offer,
        RTCSdpType::Answer => SdpType::Answer,
        RTCSdpType::Pranswer => SdpType::Pranswer,
        RTCSdpType::Rollback => SdpType::Rollback,
        _ => SdpType::Offer,
    };
    SessionDescription {
        type_,
        sdp: d.sdp.clone(),
    }
}

fn to_webrtc_dir(d: TransceiverDirection) -> rtc::rtp_transceiver::RTCRtpTransceiverDirection {
    use rtc::rtp_transceiver::RTCRtpTransceiverDirection as W;
    match d {
        TransceiverDirection::SendRecv => W::Sendrecv,
        TransceiverDirection::SendOnly => W::Sendonly,
        TransceiverDirection::RecvOnly => W::Recvonly,
        TransceiverDirection::Inactive => W::Inactive,
    }
}

fn from_webrtc_dir(
    d: rtc::rtp_transceiver::RTCRtpTransceiverDirection,
) -> Option<TransceiverDirection> {
    use rtc::rtp_transceiver::RTCRtpTransceiverDirection as W;
    Some(match d {
        W::Sendrecv => TransceiverDirection::SendRecv,
        W::Sendonly => TransceiverDirection::SendOnly,
        W::Recvonly => TransceiverDirection::RecvOnly,
        W::Inactive => TransceiverDirection::Inactive,
        W::Unspecified => return None,
        _ => return None,
    })
}

fn stats_type_name(t: rtc::statistics::stats::RTCStatsType) -> String {
    use rtc::statistics::stats::RTCStatsType::*;
    match t {
        PeerConnection => "peer-connection",
        Transport => "transport",
        CandidatePair => "candidate-pair",
        LocalCandidate => "local-candidate",
        RemoteCandidate => "remote-candidate",
        Certificate => "certificate",
        Codec => "codec",
        DataChannel => "data-channel",
        InboundRTP => "inbound-rtp",
        OutboundRTP => "outbound-rtp",
        RemoteInboundRTP => "remote-inbound-rtp",
        RemoteOutboundRTP => "remote-outbound-rtp",
        MediaSource => "media-source",
        MediaPlayout => "media-playout",
        _ => "unknown",
    }
    .to_owned()
}

/// One parsed media section of a remote description.
#[derive(Clone, Default)]
struct RemoteSection {
    ice_ufrag: Option<String>,
    mid: Option<String>,
    kind: Option<MediaStreamType>,
    direction: String,
    port_zero: bool,
    stream_ids: Vec<String>,
    track_id: Option<String>,
}

fn parse_remote_sections(sdp: &str) -> Vec<RemoteSection> {
    let mut out: Vec<RemoteSection> = Vec::new();
    for line in sdp.lines() {
        if let Some(rest) = line.strip_prefix("m=") {
            let mut parts = rest.split_whitespace();
            let kind = match parts.next() {
                Some("audio") => Some(MediaStreamType::Audio),
                Some("video") => Some(MediaStreamType::Video),
                _ => None,
            };
            let port_zero = parts.next().is_some_and(|p| p == "0");
            out.push(RemoteSection {
                kind,
                port_zero,
                direction: "sendrecv".to_owned(),
                ..Default::default()
            });
        } else if let Some(cur) = out.last_mut() {
            if let Some(rest) = line.strip_prefix("a=ice-ufrag:") {
                cur.ice_ufrag = Some(rest.trim().to_owned());
            } else if let Some(rest) = line.strip_prefix("a=mid:") {
                cur.mid = Some(rest.trim().to_owned());
            } else if let Some(rest) = line.strip_prefix("a=msid:") {
                let mut parts = rest.split_whitespace();
                if let Some(stream) = parts.next() {
                    if stream != "-" && !cur.stream_ids.iter().any(|s| s == stream) {
                        cur.stream_ids.push(stream.to_owned());
                    }
                }
                if let Some(track) = parts.next() {
                    cur.track_id = Some(track.to_owned());
                }
            } else if let Some(rest) = line.strip_prefix("a=ssrc:") {
                if let Some(msid) = rest.split(" msid:").nth(1) {
                    let mut parts = msid.split_whitespace();
                    if let Some(stream) = parts.next() {
                        if stream != "-" && !cur.stream_ids.iter().any(|s| s == stream) {
                            cur.stream_ids.push(stream.to_owned());
                        }
                    }
                    if let Some(track) = parts.next() {
                        cur.track_id = Some(track.to_owned());
                    }
                }
            } else if line == "a=sendrecv" {
                cur.direction = "sendrecv".to_owned();
            } else if line == "a=sendonly" {
                cur.direction = "sendonly".to_owned();
            } else if line == "a=recvonly" {
                cur.direction = "recvonly".to_owned();
            } else if line == "a=inactive" {
                cur.direction = "inactive".to_owned();
            }
        }
    }
    out.into_iter().filter(|s| s.kind.is_some()).collect()
}

#[derive(Default)]
struct ReceiverState {
    latest_rgba: Option<(u32, u32, Vec<u8>)>,
    frame_count: u64,
    /// Interleaved stereo f32 at 48 kHz from decoded Opus.
    audio: VecDeque<f32>,
}

/// A registered stream backing a remote (receiver) track. Decoded
/// samples/frames are kept as the latest media for DOM consumption
/// through the `MediaStream` live-pull methods.
struct ReceiverStream {
    id: MediaStreamId,
    ty: MediaStreamType,
    state: Arc<Mutex<ReceiverState>>,
}

impl MediaStream for ReceiverStream {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_mut_any(&mut self) -> &mut dyn Any {
        self
    }
    fn set_id(&mut self, id: MediaStreamId) {
        self.id = id;
    }
    fn ty(&self) -> MediaStreamType {
        self.ty
    }
    fn latest_video_frame(&self) -> Option<LiveVideoFrame> {
        let st = self.state.lock().unwrap();
        let (width, height, rgba) = st.latest_rgba.as_ref()?;
        Some(LiveVideoFrame {
            width: *width,
            height: *height,
            rgba: Arc::from(rgba.as_slice()),
            sequence: st.frame_count,
        })
    }
    fn pull_live_audio(&self, frames: usize, _sample_rate: f32) -> Option<Vec<f32>> {
        // Receiver audio is kept at its native 48 kHz stereo; callers
        // pull using `capture_settings`, which reports exactly that.
        let mut st = self.state.lock().unwrap();
        let mut out = vec![0.0f32; frames * 2];
        for slot in out.iter_mut() {
            *slot = st.audio.pop_front().unwrap_or(0.0);
        }
        Some(out)
    }
    fn capture_settings(&self) -> servo_media_streams::capture::CaptureSettings {
        match self.ty {
            MediaStreamType::Audio => servo_media_streams::capture::CaptureSettings {
                sample_rate: 48_000,
                channel_count: 2,
                ..Default::default()
            },
            MediaStreamType::Video => {
                let st = self.state.lock().unwrap();
                let (width, height) = st.latest_rgba.as_ref().map_or((0, 0), |(w, h, _)| (*w, *h));
                servo_media_streams::capture::CaptureSettings {
                    width,
                    height,
                    frame_rate: 30.0,
                    ..Default::default()
                }
            },
        }
    }
}

impl Drop for ReceiverStream {
    fn drop(&mut self) {
        unregister_stream(&self.id);
    }
}

fn register_receiver(kind: MediaStreamType) -> Arc<RegisteredStream> {
    let id = register_stream(Arc::new(Mutex::new(ReceiverStream {
        id: MediaStreamId::new(),
        ty: kind,
        state: Arc::new(Mutex::new(ReceiverState::default())),
    })));
    Arc::new(RegisteredStream::new(id))
}

fn receiver_state(id: &MediaStreamId) -> Option<Arc<Mutex<ReceiverState>>> {
    let stream = get_stream(id)?;
    let locked = stream.lock().unwrap();
    locked
        .as_any()
        .downcast_ref::<ReceiverStream>()
        .map(|r| r.state.clone())
}

/// RGBA (tightly packed) -> I420 for the VP8 encoder.
fn rgba_to_i420(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0u8; w * h + 2 * w.div_ceil(2) * h.div_ceil(2)];
    let (y_plane, rest) = out.split_at_mut(w * h);
    let (u_plane, v_plane) = rest.split_at_mut(w.div_ceil(2) * h.div_ceil(2));
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if i + 2 >= rgba.len() {
                continue;
            }
            let r = rgba[i] as f32 / 255.0;
            let g = rgba[i + 1] as f32 / 255.0;
            let b = rgba[i + 2] as f32 / 255.0;
            y_plane[y * w + x] = (16.0 + 65.481 * r + 128.553 * g + 24.966 * b) as u8;
            if x % 2 == 0 && y % 2 == 0 {
                let ci = (y / 2) * w.div_ceil(2) + x / 2;
                u_plane[ci] = (128.0 - 37.797 * r - 74.203 * g + 112.0 * b) as u8;
                v_plane[ci] = (128.0 + 112.0 * r - 93.786 * g - 18.214 * b) as u8;
            }
        }
    }
    out
}

/// I420 planes (with strides) -> RGBA for DOM tracks.
fn i420_picture_to_rgba(picture: &vp8_decoder::Picture<'_>) -> (u32, u32, Vec<u8>) {
    let (w, h) = (picture.width as usize, picture.height as usize);
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let yy = picture.y[y * picture.y_stride + x] as f32 / 255.0;
            let uv_idx = (y / 2) * picture.uv_stride + x / 2;
            let uu = picture.u[uv_idx] as f32 / 255.0;
            let vv = picture.v[uv_idx] as f32 / 255.0;
            let c = yy - 16.0 / 255.0;
            let d = uu - 128.0 / 255.0;
            let e = vv - 128.0 / 255.0;
            let i = (y * w + x) * 4;
            rgba[i] = ((c * 1.164 + e * 1.596).clamp(0.0, 1.0) * 255.0) as u8;
            rgba[i + 1] = ((c * 1.164 - d * 0.392 - e * 0.813).clamp(0.0, 1.0) * 255.0) as u8;
            rgba[i + 2] = ((c * 1.164 + d * 2.017).clamp(0.0, 1.0) * 255.0) as u8;
            rgba[i + 3] = 255;
        }
    }
    (picture.width, picture.height, rgba)
}

fn spawn_receiver_pump(
    track: Arc<dyn TrackRemote>,
    ty: MediaStreamType,
    state: Arc<Mutex<ReceiverState>>,
    handle: tokio::runtime::Handle,
) {
    handle.spawn(async move {
        let mut opus_decoder = opus_pure::OpusDecoder::new(48_000, 2).ok();
        let mut vp8_decoder = vp8_decoder::Decoder::new();
        let mut vp8_frame: Vec<u8> = Vec::new();
        while let Some(ev) = track.poll().await {
            match ev {
                TrackRemoteEvent::OnRtpPacket(pkt) => match ty {
                    MediaStreamType::Audio => {
                        if let Some(dec) = opus_decoder.as_mut() {
                            let mut out = vec![0.0f32; 960 * 2];
                            if let Ok(n) = dec.decode(&pkt.payload, 960, &mut out) {
                                let mut st = state.lock().unwrap();
                                let cap = 48_000 * 2 * 5;
                                for s in &out[..n * 2] {
                                    if st.audio.len() < cap {
                                        st.audio.push_back(*s);
                                    }
                                }
                            }
                        }
                    },
                    MediaStreamType::Video => {
                        use rtp::packetizer::Depacketizer;
                        let mut dep = rtp::codecs::vp8::Vp8Packet::default();
                        if let Ok(payload) = dep.depacketize(&pkt.payload) {
                            vp8_frame.extend_from_slice(&payload);
                        }
                        if pkt.header.marker && !vp8_frame.is_empty() {
                            if let Ok(Some(picture)) = vp8_decoder.decode(&vp8_frame) {
                                let rgba_pic = i420_picture_to_rgba(&picture);
                                let mut st = state.lock().unwrap();
                                st.latest_rgba = Some(rgba_pic);
                                st.frame_count += 1;
                            }
                            vp8_frame.clear();
                        }
                    },
                },
                TrackRemoteEvent::OnEnded | TrackRemoteEvent::OnEnding => break,
                _ => {},
            }
        }
    });
}

#[derive(Default)]
struct SentState {
    sent: u64,
    drained: u64,
    low_threshold: u32,
}

type SentMap = Arc<Mutex<HashMap<DataChannelId, SentState>>>;

/// Per-channel lifecycle shared between the pump thread, the
/// controller (close/quit paths) and script-facing state. Decides
/// which pump events are synthesized vs suppressed so close/error
/// ordering is deterministic despite the core's unit `OnError`.
#[derive(Default)]
struct DcLifecycleState {
    local_close: AtomicBool,
    error_sent: AtomicBool,
    closing_sent: AtomicBool,
    closed: AtomicBool,
    negotiated: AtomicBool,
}

type DcLifecycleMap = Arc<Mutex<HashMap<DataChannelId, Arc<DcLifecycleState>>>>;

fn spawn_dc_pump(
    dc: Arc<dyn DataChannel>,
    id: DataChannelId,
    thread: WebRtcThread,
    handle: tokio::runtime::Handle,
    lifecycle: Arc<DcLifecycleState>,
    seen_dc_channels: Arc<Mutex<HashSet<usize>>>,
    states: Arc<Mutex<States>>,
) {
    let dc_stream_id = dc.id();
    handle.spawn(async move {
        while let Some(ev) = dc.poll().await {
            match ev {
                DcEvent::OnOpen => {
                    thread.internal_event(InternalEvent::OnDataChannelEvent(
                        id,
                        DataChannelEvent::Open(Some(dc.id() as u16)),
                    ));
                },
                DcEvent::OnClosing => {
                    if !lifecycle.closing_sent.swap(true, Ordering::SeqCst) {
                        thread.internal_event(InternalEvent::OnDataChannelEvent(
                            id,
                            DataChannelEvent::StateChange(DataChannelState::Closing),
                        ));
                    }
                },
                DcEvent::OnClose => {
                    if lifecycle.closed.swap(true, Ordering::SeqCst) {
                        break;
                    }
                    if !lifecycle.closing_sent.swap(true, Ordering::SeqCst) {
                        thread.internal_event(InternalEvent::OnDataChannelEvent(
                            id,
                            DataChannelEvent::StateChange(DataChannelState::Closing),
                        ));
                    }
                },
                DcEvent::OnClose => {
                    if lifecycle.closed.swap(true, Ordering::SeqCst) {
                        break;
                    }
                    // A channel that dies because the peer PC aborted
                    // (DTLS transport closed) gets error then close;
                    // a graceful peer reset gets close only. The core
                    // emits the same OnClose for both, but transport
                    // closure is observable via connection/ICE state,
                    // which may be delivered just after OnClose: poll
                    // briefly for it before deciding.
                    if !lifecycle.local_close.load(Ordering::SeqCst) &&
                        !lifecycle.error_sent.load(Ordering::SeqCst)
                    {
                        let mut aborted = states.lock().unwrap().transport_closed;
                        if !aborted {
                            for _ in 0..20 {
                                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                                if states.lock().unwrap().transport_closed {
                                    aborted = true;
                                    break;
                                }
                            }
                        }
                        if aborted && !lifecycle.error_sent.swap(true, Ordering::SeqCst) {
                            thread.internal_event(InternalEvent::OnDataChannelEvent(
                                id,
                                DataChannelEvent::Error(be("data channel error")),
                            ));
                        }
                    }
                    // The SCTP stream id is free for reuse once the
                    // channel is gone; forget it so a later channel
                    // reusing the id is treated as new.
                    seen_dc_channels.lock().unwrap().remove(&dc_stream_id);
                    if !lifecycle.closing_sent.swap(true, Ordering::SeqCst) {
                        thread.internal_event(InternalEvent::OnDataChannelEvent(
                            id,
                            DataChannelEvent::StateChange(DataChannelState::Closing),
                        ));
                    }
                    thread.internal_event(InternalEvent::OnDataChannelEvent(
                        id,
                        DataChannelEvent::Close,
                    ));
                    break;
                },
                DcEvent::OnError => {
                    // Suppress errors for locally initiated closes and
                    // duplicate errors; PC-close synthesis in `quit`
                    // guarantees exactly one error before close there.
                    if !lifecycle.local_close.load(Ordering::SeqCst) &&
                        !lifecycle.error_sent.swap(true, Ordering::SeqCst)
                    {
                        thread.internal_event(InternalEvent::OnDataChannelEvent(
                            id,
                            DataChannelEvent::Error(be("data channel error")),
                        ));
                    }
                },
                DcEvent::OnBufferedAmountLow => {
                    thread.internal_event(InternalEvent::DataChannelBufferChanged(id));
                },
                DcEvent::OnBufferedAmountHigh => {},
                DcEvent::OnMessage(msg) => {
                    let m = if msg.is_string {
                        DataChannelMessage::Text(String::from_utf8_lossy(&msg.data).into_owned())
                    } else {
                        DataChannelMessage::Binary(msg.data.to_vec())
                    };
                    thread.internal_event(InternalEvent::OnDataChannelEvent(
                        id,
                        DataChannelEvent::OnMessage(m),
                    ));
                },
                _ => {},
            }
        }
    });
}

struct States {
    signaling: Option<SignalingState>,
    gathering: GatheringState,
    ice_connection: IceConnectionState,
    /// PC connection or ICE state reached Closed (transport aborted),
    /// as opposed to a graceful per-channel reset.
    transport_closed: bool,
}

impl Default for States {
    fn default() -> Self {
        States {
            signaling: None,
            gathering: GatheringState::New,
            ice_connection: IceConnectionState::New,
            transport_closed: false,
        }
    }
}

struct PendingRemote {
    track_id: String,
    kind: MediaStreamType,
    receiver_track: Arc<RegisteredStream>,
}

#[derive(Default)]
struct RemoteTracks {
    by_track_id: HashMap<String, Arc<RegisteredStream>>,
    pending: Vec<PendingRemote>,
}

type RemoteTrackMap = Arc<Mutex<RemoteTracks>>;

struct Handler {
    thread: WebRtcThread,
    channels: DcMap,
    next_id: Arc<AtomicUsize>,
    states: Arc<Mutex<States>>,
    seen_dc_channels: Arc<Mutex<HashSet<usize>>>,
    dc_lifecycle: DcLifecycleMap,
    remote_tracks: RemoteTrackMap,
    handle: tokio::runtime::Handle,
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Handler {
    async fn on_negotiation_needed(&self) {
        self.thread
            .internal_event(InternalEvent::OnNegotiationNeeded);
    }

    async fn on_ice_candidate(&self, event: RTCPeerConnectionIceEvent) {
        if let Ok(init) = event.candidate.to_json() {
            self.thread
                .internal_event(InternalEvent::OnIceCandidate(IceCandidate {
                    sdp_mline_index: init.sdp_mline_index.unwrap_or(0) as u32,
                    candidate: init.candidate,
                }));
        }
    }

    async fn on_ice_candidate_error(&self, event: RTCPeerConnectionIceErrorEvent) {
        self.thread
            .internal_event(InternalEvent::OnIceCandidateError {
                address: event.address,
                port: event.port,
                url: event.url,
                error_code: event.error_code,
                error_text: event.error_text,
            });
    }

    async fn on_signaling_state_change(&self, state: RTCSignalingState) {
        self.states.lock().unwrap().signaling = Some(map_signaling(state));
        self.thread
            .internal_event(InternalEvent::UpdateSignalingState);
    }

    async fn on_connection_state_change(
        &self,
        state: webrtc::peer_connection::RTCPeerConnectionState,
    ) {
        if state == webrtc::peer_connection::RTCPeerConnectionState::Closed {
            self.states.lock().unwrap().transport_closed = true;
        }
    }

    async fn on_ice_gathering_state_change(&self, state: RTCIceGatheringState) {
        self.states.lock().unwrap().gathering = map_gathering(state);
        self.thread
            .internal_event(InternalEvent::UpdateGatheringState);
    }

    async fn on_ice_connection_state_change(&self, state: RTCIceConnectionState) {
        {
            let mut states = self.states.lock().unwrap();
            states.ice_connection = map_ice_conn(state);
            if state == RTCIceConnectionState::Closed {
                states.transport_closed = true;
            }
        }
        self.thread
            .internal_event(InternalEvent::UpdateIceConnectionState);
    }

    async fn on_data_channel(&self, dc: Arc<dyn DataChannel>) {
        // The driver re-announces existing (including closed) channels;
        // only the first announcement for a given channel is a real new
        // remote channel.
        if !self.seen_dc_channels.lock().unwrap().insert(dc.id()) {
            return;
        }
        let negotiated = dc.negotiated().await.unwrap_or(false);
        let init = DataChannelInit {
            label: dc.label().await.unwrap_or_default(),
            ordered: dc.ordered().await.unwrap_or(true),
            max_packet_life_time: dc.max_packet_life_time().await.ok().flatten(),
            max_retransmits: dc.max_retransmits().await.ok().flatten(),
            protocol: dc.protocol().await.unwrap_or_default(),
            negotiated,
            id: negotiated.then(|| dc.id() as u16),
        };
        let _ = dc.set_buffered_amount_low_threshold(0).await;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.channels.lock().unwrap().insert(id, dc.clone());
        let lifecycle = Arc::new(DcLifecycleState::default());
        lifecycle.negotiated.store(negotiated, Ordering::SeqCst);
        self.dc_lifecycle
            .lock()
            .unwrap()
            .insert(id, lifecycle.clone());
        spawn_dc_pump(
            dc,
            id,
            self.thread.clone(),
            self.handle.clone(),
            lifecycle,
            self.seen_dc_channels.clone(),
            self.states.clone(),
        );
        self.thread
            .internal_event(InternalEvent::OnDataChannelEvent(
                id,
                DataChannelEvent::NewChannel(init),
            ));
    }

    async fn on_track(&self, track: Arc<dyn TrackRemote>) {
        let ty = match track.kind().await {
            rtc::rtp_transceiver::rtp_sender::RtpCodecKind::Audio => MediaStreamType::Audio,
            rtc::rtp_transceiver::rtp_sender::RtpCodecKind::Video => MediaStreamType::Video,
            _ => return,
        };
        let track_id = track.track_id().await.to_string();
        let stream_id = {
            let mut reg = self.remote_tracks.lock().unwrap();
            if let Some(existing) = reg.by_track_id.get(&track_id) {
                existing.id()
            } else {
                let receiver_track = register_receiver(ty);
                let stream_id = receiver_track.id();
                reg.by_track_id
                    .insert(track_id.clone(), receiver_track.clone());
                reg.pending.push(PendingRemote {
                    track_id,
                    kind: ty,
                    receiver_track,
                });
                stream_id
            }
        };
        if let Some(state) = receiver_state(&stream_id) {
            spawn_receiver_pump(track, ty, state, self.handle.clone());
        }
        self.thread
            .internal_event(InternalEvent::OnIncomingMedia(stream_id));
    }
}

struct BackendTransceiver {
    kind: MediaStreamType,
    receiver_track: Arc<RegisteredStream>,
    transceiver: Option<Arc<dyn RtpTransceiver>>,
    local_track: Option<Arc<TrackLocalStaticSample>>,
    pump_abort: Option<tokio::task::AbortHandle>,
    direction: TransceiverDirection,
    remote_track_id: Option<String>,
    mid: Option<String>,
}

pub struct Controller {
    thread: WebRtcThread,
    #[allow(dead_code)]
    signaller: Box<dyn WebRtcSignaller>,
    runtime: tokio::runtime::Runtime,
    pc: Option<Arc<dyn PeerConnection>>,
    ice_servers: Vec<String>,
    bundle_policy: BundlePolicy,
    next_id: Arc<AtomicUsize>,
    next_ssrc: Arc<AtomicU32>,
    channels: DcMap,
    sent: SentMap,
    seen_dc_channels: Arc<Mutex<HashSet<usize>>>,
    dc_lifecycle: DcLifecycleMap,
    states: Arc<Mutex<States>>,
    remote_tracks: RemoteTrackMap,
    transceivers: Vec<BackendTransceiver>,
    local_pumps: HashMap<MediaStreamId, tokio::task::AbortHandle>,
    remote_sections: Vec<RemoteSection>,
    restart_pending: bool,
    restart_staged: bool,
    last_remote_ufrags: Vec<Option<String>>,
    closed: bool,
}

impl WebRtcBackend for PureRustBackend {
    type Controller = Controller;

    fn construct_webrtc_controller(
        signaller: Box<dyn WebRtcSignaller>,
        thread: WebRtcThread,
    ) -> Self::Controller {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to build WebRTC runtime");
        Controller {
            thread,
            signaller,
            runtime,
            pc: None,
            ice_servers: Vec::new(),
            bundle_policy: BundlePolicy::Balanced,
            next_id: Arc::new(AtomicUsize::new(0)),
            next_ssrc: Arc::new(AtomicU32::new(1000)),
            channels: Arc::new(Mutex::new(HashMap::new())),
            sent: Arc::new(Mutex::new(HashMap::new())),
            seen_dc_channels: Arc::new(Mutex::new(HashSet::new())),
            dc_lifecycle: Arc::new(Mutex::new(HashMap::new())),
            states: Arc::new(Mutex::new(States::default())),
            remote_tracks: Arc::new(Mutex::new(RemoteTracks::default())),
            transceivers: Vec::new(),
            local_pumps: HashMap::new(),
            remote_sections: Vec::new(),
            restart_pending: false,
            restart_staged: false,
            last_remote_ufrags: Vec::new(),
            closed: false,
        }
    }
}

impl Controller {
    fn ensure_pc(&mut self) -> Result<Arc<dyn PeerConnection>, WebRtcError> {
        if let Some(pc) = &self.pc {
            return Ok(pc.clone());
        }
        let mut me = MediaEngine::default();
        me.register_default_codecs().map_err(be)?;
        let registry = register_default_interceptors(Registry::new(), &mut me).map_err(be)?;
        let config = RTCConfigurationBuilder::new()
            .with_ice_servers(
                self.ice_servers
                    .iter()
                    .map(|url| RTCIceServer {
                        urls: vec![url.clone()],
                        username: String::new(),
                        credential: String::new(),
                    })
                    .collect(),
            )
            .with_bundle_policy(match self.bundle_policy {
                BundlePolicy::Balanced => RTCBundlePolicy::Balanced,
                BundlePolicy::MaxCompat => RTCBundlePolicy::MaxCompat,
                BundlePolicy::MaxBundle => RTCBundlePolicy::MaxBundle,
            })
            .build();
        let handler = Arc::new(Handler {
            thread: self.thread.clone(),
            channels: self.channels.clone(),
            next_id: self.next_id.clone(),
            states: self.states.clone(),
            seen_dc_channels: self.seen_dc_channels.clone(),
            dc_lifecycle: self.dc_lifecycle.clone(),
            remote_tracks: self.remote_tracks.clone(),
            handle: self.runtime.handle().clone(),
        });
        let pc: Arc<dyn PeerConnection> = Arc::new(
            self.runtime
                .block_on(
                    PeerConnectionBuilder::new()
                        .with_configuration(config)
                        .with_media_engine(me)
                        .with_interceptor_registry(registry)
                        .with_handler(handler as Arc<dyn PeerConnectionEventHandler>)
                        .with_udp_addrs(vec!["0.0.0.0:0".to_owned()])
                        .build(),
                )
                .map_err(be)?,
        );
        self.pc = Some(pc.clone());
        Ok(pc)
    }

    /// webrtc 0.21's `add_track`/`add_transceiver` do not wake its driver
    /// loop, so core-emitted events (negotiation-needed) can sit stranded
    /// in the event queue on an otherwise quiet connection.
    /// `set_configuration` with the current config sends a harmless driver
    /// event that wakes the loop to drain pending events.
    fn wake_driver(&self, pc: &Arc<dyn PeerConnection>) {
        let config = self.runtime.block_on(pc.get_configuration());
        if let Err(e) = self.runtime.block_on(pc.set_configuration(config)) {
            warn!("pure-rust webrtc wake failed: {e}");
        }
    }

    fn codec_for(
        ty: MediaStreamType,
    ) -> (
        rtc::rtp_transceiver::rtp_sender::RtpCodecKind,
        rtc::rtp_transceiver::rtp_sender::RTCRtpCodec,
    ) {
        Self::codec_for_channels(ty, 2)
    }

    fn codec_for_channels(
        ty: MediaStreamType,
        channels: u16,
    ) -> (
        rtc::rtp_transceiver::rtp_sender::RtpCodecKind,
        rtc::rtp_transceiver::rtp_sender::RTCRtpCodec,
    ) {
        match ty {
            MediaStreamType::Audio => (
                rtc::rtp_transceiver::rtp_sender::RtpCodecKind::Audio,
                rtc::rtp_transceiver::rtp_sender::RTCRtpCodec {
                    mime_type: "audio/opus".to_owned(),
                    clock_rate: 48_000,
                    channels,
                    sdp_fmtp_line: "minptime=10;useinbandfec=1".to_owned(),
                    rtcp_feedback: vec![],
                },
            ),
            MediaStreamType::Video => (
                rtc::rtp_transceiver::rtp_sender::RtpCodecKind::Video,
                rtc::rtp_transceiver::rtp_sender::RTCRtpCodec {
                    mime_type: "video/VP8".to_owned(),
                    clock_rate: 90_000,
                    channels: 0,
                    sdp_fmtp_line: String::new(),
                    rtcp_feedback: vec![],
                },
            ),
        }
    }

    fn build_local_track(
        &mut self,
        stream_id: &MediaStreamId,
        msid_stream: Option<&str>,
        ty: MediaStreamType,
    ) -> Result<(Arc<TrackLocalStaticSample>, u32), WebRtcError> {
        let track_id = stream_id.id().to_string();
        let ssrc = self.next_ssrc.fetch_add(1, Ordering::Relaxed);
        let channels = if ty == MediaStreamType::Audio {
            get_stream(stream_id)
                .map(|st| {
                    st.lock()
                        .unwrap()
                        .capture_settings()
                        .channel_count
                        .clamp(1, 2) as u16
                })
                .unwrap_or(2)
        } else {
            2
        };
        let (kind, codec) = Self::codec_for_channels(ty, channels);
        let stream_label = match msid_stream {
            Some(s) if s != "-" && !s.is_empty() => s.to_owned(),
            _ => track_id.clone(),
        };
        let track = MediaStreamTrack::new(
            stream_label,
            track_id.clone(),
            track_id,
            kind,
            vec![rtc::rtp_transceiver::rtp_sender::RTCRtpEncodingParameters {
                rtp_coding_parameters: rtc::rtp_transceiver::rtp_sender::RTCRtpCodingParameters {
                    ssrc: Some(ssrc),
                    ..Default::default()
                },
                codec,
                ..Default::default()
            }],
        );
        let local = Arc::new(TrackLocalStaticSample::new(Instant::now(), track).map_err(be)?);
        Ok((local, ssrc))
    }

    fn silent_track(
        &mut self,
        ty: MediaStreamType,
    ) -> Result<Arc<TrackLocalStaticSample>, WebRtcError> {
        // A placeholder local track used when a sender's track is removed;
        // the transceiver direction (also updated) stops actual sending.
        let id = MediaStreamId::new();
        Ok(self.build_local_track(&id, None, ty)?.0)
    }

    /// Pump encoded samples from a live source stream into a local
    /// track: Opus for audio, VP8 for video. The pump resolves the
    /// negotiated payload type from the sender each iteration and
    /// tolerates pre-negotiation write errors.
    fn spawn_local_pump(
        &mut self,
        stream_id: &MediaStreamId,
        local: Arc<TrackLocalStaticSample>,
        sender: Arc<dyn webrtc::rtp_transceiver::RtpSender>,
        ty: MediaStreamType,
        ssrc: u32,
    ) -> tokio::task::AbortHandle {
        let stream_id = stream_id.clone();
        self.runtime
            .handle()
            .spawn(async move {
                let mut opus_encoder: Option<opus_pure::OpusEncoder> = None;
                let mut opus_channels = 0usize;
                let mut vp8_encoder: Option<vp8_encoder::Encoder> = None;
                let mut vp8_size = (0u32, 0u32);
                let mut last_seq = 0u64;
                loop {
                    let payload_type = match sender.get_parameters().await {
                        Ok(params) => params.rtp_parameters.codecs.first().map(|c| c.payload_type),
                        Err(_) => None,
                    };
                    let Some(payload_type) = payload_type else {
                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                        continue;
                    };
                    let Some(registered) = get_stream(&stream_id) else {
                        break;
                    };
                    let sample: Option<(Vec<u8>, std::time::Duration)> = match ty {
                        MediaStreamType::Audio => {
                            let samples = {
                                let st = registered.lock().unwrap();
                                st.pull_live_audio(960, 48_000.0).unwrap_or_default()
                            };
                            let in_ch = (samples.len() / 960).clamp(1, 2);
                            if in_ch == 0 {
                                None
                            } else {
                                if opus_encoder.is_none() || opus_channels != in_ch {
                                    match opus_pure::OpusEncoder::new(
                                        48_000,
                                        in_ch,
                                        opus_pure::Application::Voip,
                                    ) {
                                        Ok(enc) => {
                                            opus_encoder = Some(enc);
                                            opus_channels = in_ch;
                                        },
                                        Err(_) => {
                                            break;
                                        },
                                    }
                                }
                                let mut out = vec![0u8; 4000];
                                match opus_encoder
                                    .as_mut()
                                    .unwrap()
                                    .encode(&samples, 960, &mut out)
                                {
                                    Ok(n) => {
                                        out.truncate(n);
                                        Some((out, std::time::Duration::from_millis(20)))
                                    },
                                    Err(_) => None,
                                }
                            }
                        },
                        MediaStreamType::Video => {
                            let frame = {
                                let st = registered.lock().unwrap();
                                st.latest_video_frame()
                            };
                            match frame {
                                Some(f) if f.sequence != last_seq && f.sequence > 0 => {
                                    last_seq = f.sequence;
                                    let settings = registered.lock().unwrap().capture_settings();
                                    let fps = if settings.frame_rate > 0.0 {
                                        settings.frame_rate.round().clamp(1.0, 120.0) as u32
                                    } else {
                                        30
                                    };
                                    if vp8_encoder.is_none() || vp8_size != (f.width, f.height) {
                                        let bitrate =
                                            ((f.width as u64 * f.height as u64 * fps as u64 * 2)
                                                .clamp(300_000, 8_000_000))
                                                as u32;
                                        let cfg = vp8_encoder::EncoderConfig::new(
                                            f.width, f.height, fps, bitrate,
                                        )
                                        .with_keyframe_interval(Some(120));
                                        match vp8_encoder::Encoder::new(cfg) {
                                            Ok(enc) => {
                                                vp8_encoder = Some(enc);
                                                vp8_size = (f.width, f.height);
                                            },
                                            Err(_) => {
                                                continue;
                                            },
                                        }
                                    }
                                    let i420 = rgba_to_i420(&f.rgba, f.width, f.height);
                                    let duration =
                                        std::time::Duration::from_secs_f64(1.0 / fps as f64);
                                    match vp8_decoder::Picture::from_i420(&i420, f.width, f.height)
                                    {
                                        Some(picture) => match vp8_encoder
                                            .as_mut()
                                            .unwrap()
                                            .encode(&picture, false)
                                        {
                                            Ok(Some(encoded)) => Some((encoded.data, duration)),
                                            _ => None,
                                        },
                                        None => None,
                                    }
                                },
                                _ => None,
                            }
                        },
                    };
                    if let Some((data, duration)) = sample {
                        let sample = rtc::media::Sample {
                            data: BytesMut::from(&data[..]).freeze(),
                            duration,
                            ..rtc::media::Sample::new(Instant::now())
                        };
                        let _ = local
                            .sample_writer(ssrc, payload_type)
                            .write_sample(&sample)
                            .await;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
            })
            .abort_handle()
    }

    fn stream_kind(&self, stream_id: &MediaStreamId) -> Result<MediaStreamType, WebRtcError> {
        let stream = get_stream(stream_id).ok_or_else(|| be("stream not found in registry"))?;
        Ok(stream.lock().unwrap().ty())
    }

    /// Fold remote tracks announced via `on_track` into the transceiver list.
    fn absorb_pending_remote(&mut self) {
        let pending: Vec<PendingRemote> = {
            let mut reg = self.remote_tracks.lock().unwrap();
            std::mem::take(&mut reg.pending)
        };
        for p in pending {
            if self
                .transceivers
                .iter()
                .any(|t| t.remote_track_id.as_deref() == Some(p.track_id.as_str()))
            {
                continue;
            }
            self.transceivers.push(BackendTransceiver {
                kind: p.kind,
                receiver_track: p.receiver_track,
                transceiver: None,
                local_track: None,
                pump_abort: None,
                direction: TransceiverDirection::RecvOnly,
                remote_track_id: Some(p.track_id),
                mid: None,
            });
        }
    }

    /// Create backend transceiver entries for remote SDP sections that do
    /// not match an existing entry yet, so `transceiver_states` can report
    /// them (with mids) at SRD time.
    fn absorb_remote_sections(&mut self) {
        self.absorb_pending_remote();
        let sections = self.remote_sections.clone();
        for section in &sections {
            let Some(kind) = section.kind else { continue };
            let matched = section.mid.as_ref().is_some_and(|mid| {
                self.transceivers
                    .iter()
                    .any(|t| t.mid.as_deref() == Some(mid.as_str()))
            }) || section.track_id.as_ref().is_some_and(|tid| {
                self.transceivers
                    .iter()
                    .any(|t| t.remote_track_id.as_deref() == Some(tid.as_str()))
            });
            if matched {
                continue;
            }
            let receiver_track = if let Some(tid) = &section.track_id {
                let mut reg = self.remote_tracks.lock().unwrap();
                if let Some(existing) = reg.by_track_id.get(tid) {
                    existing.clone()
                } else {
                    let receiver_track = register_receiver(kind);
                    reg.by_track_id.insert(tid.clone(), receiver_track.clone());
                    receiver_track
                }
            } else {
                register_receiver(kind)
            };
            self.transceivers.push(BackendTransceiver {
                kind,
                receiver_track,
                transceiver: None,
                local_track: None,
                pump_abort: None,
                direction: TransceiverDirection::RecvOnly,
                remote_track_id: section.track_id.clone(),
                mid: section.mid.clone(),
            });
        }
    }

    fn snapshot_transceiver(&mut self, id: usize) -> TransceiverState {
        // Lazily attach the core transceiver object by mid, and refresh
        // the cached mid from the core when available.
        if self.transceivers[id].transceiver.is_none() &&
            let Some(pc) = self.pc.clone()
        {
            let wanted_mid = self.transceivers[id].mid.clone();
            let core_txs = self.runtime.block_on(pc.get_transceivers());
            let found = core_txs.into_iter().find(|tx| {
                if let Some(wanted) = &wanted_mid {
                    self.runtime.block_on(tx.mid()).ok().flatten().as_deref() ==
                        Some(wanted.as_str())
                } else {
                    false
                }
            });
            if let Some(tx) = found {
                self.transceivers[id].transceiver = Some(tx);
            }
        }
        let entry = &self.transceivers[id];
        let mut mid = entry.mid.clone();
        let mut current_direction = None;
        if let Some(tx) = &entry.transceiver {
            if let Ok(Some(core_mid)) = self.runtime.block_on(tx.mid()) {
                mid = Some(core_mid);
            }
            if let Ok(dir) = self.runtime.block_on(tx.current_direction()) {
                current_direction = from_webrtc_dir(dir);
            }
        }
        // Remote-side info from the latest remote SDP by mid (falling back
        // to section order for entries whose mid is not known yet).
        let section = self
            .remote_sections
            .iter()
            .find(|s| mid.is_some() && s.mid == mid)
            .or_else(|| {
                if mid.is_none() {
                    self.remote_sections.get(id)
                } else {
                    None
                }
            });
        if mid.is_none() {
            mid = section.and_then(|s| s.mid.clone());
        }
        let remote_sending = section.is_some_and(|s| {
            !s.port_zero && matches!(s.direction.as_str(), "sendrecv" | "sendonly")
        });
        let remote_stream_ids = if remote_sending {
            let ids = section.map(|s| s.stream_ids.clone()).unwrap_or_default();
            if ids.is_empty() { None } else { Some(ids) }
        } else {
            None
        };
        let kind = entry.kind;
        let receiver_track = entry.receiver_track.clone();
        let direction = entry.direction;
        self.transceivers[id].mid = mid.clone();
        TransceiverState {
            id,
            kind,
            receiver_track,
            mid,
            direction,
            current_direction,
            remote_sending,
            remote_stream_ids,
        }
    }

    fn post_drained(&mut self, channel_id: DataChannelId) {
        let Some(dc) = self.channels.lock().unwrap().get(&channel_id).cloned() else {
            return;
        };
        let outstanding = self.runtime.block_on(dc.outstanding_bytes()).unwrap_or(0) as u64;
        let drained = {
            let mut sent = self.sent.lock().unwrap();
            let state = sent.entry(channel_id).or_default();
            let drained = state.sent.saturating_sub(outstanding);
            if drained > state.drained {
                state.drained = drained;
                Some(drained)
            } else {
                None
            }
        };
        if let Some(drained) = drained {
            self.signaller.on_data_channel_event(
                channel_id,
                DataChannelEvent::DrainedBytes(drained),
                &self.thread,
            );
        }
    }
}

impl WebRtcControllerBackend for Controller {
    fn configure(&mut self, stun_server: &str, policy: BundlePolicy) -> WebRtcResult {
        if self.pc.is_none() {
            if !stun_server.is_empty() && !self.ice_servers.iter().any(|s| s == stun_server) {
                self.ice_servers.push(stun_server.to_owned());
            }
            self.bundle_policy = policy;
        }
        Ok(())
    }

    fn set_remote_description(&mut self, desc: SessionDescription, cb: WebRtcCallback<()>) {
        let result = (|| {
            let pc = self.ensure_pc()?;
            // A remote ICE restart satisfies an unresolved local restart
            // only when the ufrag changed in every section that carries
            // one: a partial restart (some sections keep their ufrag)
            // must not consume a full local restart. See `restart_ice`.
            let remote_sections_now = parse_remote_sections(&desc.sdp);
            let remote_ufrags: Vec<Option<String>> = remote_sections_now
                .iter()
                .map(|s| s.ice_ufrag.clone())
                .collect();
            if !self.last_remote_ufrags.is_empty() {
                let mut any_present = false;
                let mut all_changed = true;
                for (old, new) in self.last_remote_ufrags.iter().zip(remote_ufrags.iter()) {
                    if let (Some(old), Some(new)) = (old, new) {
                        any_present = true;
                        if old == new {
                            all_changed = false;
                        }
                    }
                }
                if any_present && all_changed {
                    self.restart_pending = false;
                }
            }
            if remote_ufrags.iter().any(|u| u.is_some()) {
                self.last_remote_ufrags = remote_ufrags;
            }
            let sdp = desc.sdp.clone();
            let converted = to_webrtc_desc(&desc)?;
            match self.runtime.block_on(pc.set_remote_description(converted)) {
                Ok(()) => {
                    if desc.type_ == SdpType::Offer || desc.type_ == SdpType::Answer {
                        self.remote_sections = parse_remote_sections(&sdp);
                        self.absorb_remote_sections();
                    }
                },
                Err(e) => warn!("pure-rust webrtc set_remote_description failed: {e}"),
            }
            Ok::<(), WebRtcError>(())
        })();
        if let Err(e) = &result {
            warn!("pure-rust webrtc set_remote_description failed: {e:?}");
        }
        cb.complete(result);
    }

    fn set_local_description(&mut self, desc: SessionDescription, cb: WebRtcCallback<()>) {
        let result = (|| {
            let pc = self.ensure_pc()?;
            let converted = to_webrtc_desc(&desc)?;
            if let Err(e) = self.runtime.block_on(pc.set_local_description(converted)) {
                warn!("pure-rust webrtc set_local_description failed: {e}");
            }
            // Applying a restarting offer stages the restart; it resolves
            // when that negotiation completes (handled on return to
            // stable). A rollback un-stages it, so the restart survives.
            if desc.type_ == SdpType::Offer && self.restart_pending {
                self.restart_staged = true;
            } else if desc.type_ == SdpType::Rollback {
                self.restart_staged = false;
            }
            Ok::<(), WebRtcError>(())
        })();
        if let Err(e) = &result {
            warn!("pure-rust webrtc set_local_description failed: {e:?}");
        }
        cb.complete(result);
    }

    fn add_ice_candidate(&mut self, candidate: IceCandidate) -> WebRtcResult {
        let pc = self.ensure_pc()?;
        let init = webrtc::peer_connection::RTCIceCandidateInit {
            candidate: candidate.candidate,
            sdp_mid: None,
            sdp_mline_index: Some(candidate.sdp_mline_index as u16),
            username_fragment: None,
            url: None,
        };
        self.runtime
            .block_on(pc.add_ice_candidate(init))
            .map_err(be)?;
        Ok(())
    }

    fn create_offer(&mut self, cb: WebRtcCallback<SessionDescription>) {
        let result = (|| {
            let pc = self.ensure_pc()?;
            // Creating an offer stages any pending restart in the core:
            // arm it now if still unresolved (see `restart_ice`).
            if self.restart_pending && !self.restart_staged {
                self.runtime.block_on(pc.restart_ice()).map_err(be)?;
            }
            let desc = self.runtime.block_on(pc.create_offer(None)).map_err(be)?;
            Ok(from_webrtc_desc(&desc))
        })();
        cb.complete(result);
    }

    fn create_answer(&mut self, cb: WebRtcCallback<SessionDescription>) {
        let result = (|| {
            let pc = self.ensure_pc()?;
            let desc = self.runtime.block_on(pc.create_answer(None)).map_err(be)?;
            Ok(from_webrtc_desc(&desc))
        })();
        cb.complete(result);
    }

    fn restart_ice(&mut self) -> WebRtcResult {
        let pc = self.ensure_pc()?;
        // Deliberately do not call `pc.restart_ice()` yet: the core cannot
        // cancel a flagged restart, but a remote restart received before
        // the next local offer must satisfy this one. `create_offer`
        // arms the core restart if it is still unresolved at that point.
        //
        // webrtc 0.21's core only flags the restart; its
        // negotiation-needed check does not consider a pending restart, so
        // no `negotiationneeded` event fires for a restart on its own.
        // Synthesize it here when stable with a negotiated description, or
        // defer it until signaling returns to stable (handled in
        // `internal_event` for `UpdateSignalingState`). The flag means "a
        // restart is unresolved"; it is cleared when a restarting offer
        // negotiation completes or a remote restart satisfies it. On a
        // fresh connection (no current or pending local description) a
        // restart is simply consumed by the first offer, with no event.
        let stable = matches!(
            self.states.lock().unwrap().signaling,
            None | Some(SignalingState::Stable)
        );
        let has_current = self
            .runtime
            .block_on(pc.current_local_description())
            .is_some();
        let has_pending_local = self
            .runtime
            .block_on(pc.pending_local_description())
            .is_some();
        if has_current || has_pending_local {
            self.restart_pending = true;
            if stable && has_current {
                self.signaller.on_negotiation_needed(&self.thread);
            }
        }
        Ok(())
    }

    fn get_stats(&mut self) -> Vec<StatsEntry> {
        let pc = match self.ensure_pc() {
            Ok(pc) => pc,
            Err(_) => return Vec::new(),
        };
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        let report = self
            .runtime
            .block_on(pc.get_stats(Instant::now(), StatsSelector::None));
        report
            .iter()
            .map(|entry| StatsEntry {
                id: entry.id().to_owned(),
                type_: stats_type_name(entry.stats_type()),
                timestamp: now_ms,
            })
            .collect()
    }

    fn add_stream(&mut self, stream_id: &MediaStreamId) -> WebRtcResult {
        let ty = self.stream_kind(stream_id)?;
        let pc = self.ensure_pc()?;
        let (local, ssrc) = self.build_local_track(stream_id, None, ty)?;
        let sender = self
            .runtime
            .block_on(pc.add_track(local.clone()))
            .map_err(be)?;
        if let Some(old) = self.local_pumps.remove(stream_id) {
            old.abort();
        }
        let abort = self.spawn_local_pump(stream_id, local, sender, ty, ssrc);
        self.local_pumps.insert(stream_id.clone(), abort);
        self.wake_driver(&pc);
        Ok(())
    }

    fn add_transceiver(&mut self, init: TransceiverInit) -> Result<TransceiverState, WebRtcError> {
        self.absorb_pending_remote();
        let pc = self.ensure_pc()?;
        let id = self.transceivers.len();
        let receiver_track = register_receiver(init.kind);
        // The core requires send encodings for sending directions, and
        // rejects non-sending directions for `add_transceiver_from_track`.
        // So: create from kind (Recvonly creation for Inactive, corrected
        // below), then replace the sender track if one was given.
        let create_direction = match init.direction {
            TransceiverDirection::Inactive => TransceiverDirection::RecvOnly,
            other => other,
        };
        let (kind, codec) = Self::codec_for(init.kind);
        let mut rtc_init = rtc::rtp_transceiver::RTCRtpTransceiverInit {
            direction: to_webrtc_dir(create_direction),
            ..Default::default()
        };
        if matches!(
            create_direction,
            TransceiverDirection::SendRecv | TransceiverDirection::SendOnly
        ) {
            let ssrc = self.next_ssrc.fetch_add(1, Ordering::Relaxed);
            rtc_init.send_encodings =
                vec![rtc::rtp_transceiver::rtp_sender::RTCRtpEncodingParameters {
                    rtp_coding_parameters:
                        rtc::rtp_transceiver::rtp_sender::RTCRtpCodingParameters {
                            ssrc: Some(ssrc),
                            ..Default::default()
                        },
                    codec,
                    ..Default::default()
                }];
        }
        let tx = self
            .runtime
            .block_on(pc.add_transceiver_from_kind(kind, Some(rtc_init)))
            .map_err(be)?;
        let mut local_track = None;
        let mut pump_abort = None;
        if let Some(track_id) = init.track.clone() {
            let (local, ssrc) =
                self.build_local_track(&track_id, init.stream_id.as_deref(), init.kind)?;
            if let Ok(Some(sender)) = self.runtime.block_on(tx.sender()) {
                self.runtime
                    .block_on(sender.replace_track(local.clone()))
                    .map_err(be)?;
                let abort =
                    self.spawn_local_pump(&track_id, local.clone(), sender, init.kind, ssrc);
                pump_abort = Some(abort);
            }
            local_track = Some(local);
        }
        if init.direction == TransceiverDirection::Inactive {
            self.runtime
                .block_on(tx.set_direction(to_webrtc_dir(TransceiverDirection::Inactive)))
                .map_err(be)?;
        }
        let transceiver = Some(tx);
        self.transceivers.push(BackendTransceiver {
            kind: init.kind,
            receiver_track,
            transceiver,
            pump_abort,
            local_track,
            direction: init.direction,
            remote_track_id: None,
            mid: None,
        });
        self.wake_driver(&pc);
        Ok(self.snapshot_transceiver(id))
    }

    fn transceiver_states(&mut self) -> Result<Vec<TransceiverState>, WebRtcError> {
        self.absorb_remote_sections();
        Ok((0..self.transceivers.len())
            .map(|id| self.snapshot_transceiver(id))
            .collect())
    }

    fn set_transceiver_direction(
        &mut self,
        id: TransceiverId,
        direction: TransceiverDirection,
    ) -> WebRtcResult {
        let entry = self
            .transceivers
            .get_mut(id)
            .ok_or_else(|| be("unknown transceiver"))?;
        entry.direction = direction;
        if let Some(tx) = &entry.transceiver {
            self.runtime
                .block_on(tx.set_direction(to_webrtc_dir(direction)))
                .map_err(be)?;
            if let Some(pc) = self.pc.clone() {
                self.wake_driver(&pc);
            }
        }
        Ok(())
    }

    fn set_transceiver_track(
        &mut self,
        id: TransceiverId,
        track: Option<MediaStreamId>,
        stream_id: Option<String>,
        direction: Option<TransceiverDirection>,
    ) -> WebRtcResult {
        let entry = self
            .transceivers
            .get(id)
            .ok_or_else(|| be("unknown transceiver"))?;
        let kind = entry.kind;
        let tx = entry.transceiver.clone();
        let new_local = match &track {
            Some(track_id) => Some(self.build_local_track(track_id, stream_id.as_deref(), kind)?),
            None => None,
        };
        let mut new_pump = None;
        if let Some(tx) = tx &&
            let Ok(Some(sender)) = self.runtime.block_on(tx.sender())
        {
            let replacement: Arc<dyn TrackLocal> = match &new_local {
                Some((local, _)) => local.clone(),
                None => self.silent_track(kind)?,
            };
            self.runtime
                .block_on(sender.replace_track(replacement))
                .map_err(be)?;
            if let (Some((local, ssrc)), Some(track_id)) = (&new_local, &track) {
                new_pump =
                    Some(self.spawn_local_pump(track_id, local.clone(), sender, kind, *ssrc));
            }
        }
        if let Some(old) = self.transceivers[id].pump_abort.take() {
            old.abort();
        }
        if new_pump.is_some() {
            self.transceivers[id].pump_abort = new_pump;
        }
        if let Some((local, _)) = new_local {
            self.transceivers[id].local_track = Some(local);
        }
        if let Some(direction) = direction {
            self.set_transceiver_direction(id, direction)?;
        }
        if let Some(pc) = self.pc.clone() {
            self.wake_driver(&pc);
        }
        Ok(())
    }

    fn data_channel_outstanding(&mut self, id: &DataChannelId) -> u32 {
        let dc = match self.channels.lock().unwrap().get(id).cloned() {
            Some(dc) => dc,
            None => return 0,
        };
        self.runtime.block_on(dc.outstanding_bytes()).unwrap_or(0) as u32
    }

    fn create_data_channel(&mut self, init: &DataChannelInit) -> WebRtcDataChannelResult {
        let pc = self.ensure_pc()?;
        let opts = webrtc::data_channel::RTCDataChannelInit {
            ordered: init.ordered,
            max_packet_life_time: init.max_packet_life_time,
            max_retransmits: init.max_retransmits,
            protocol: init.protocol.clone(),
            negotiated: if init.negotiated {
                init.id.map(Into::into)
            } else {
                None
            },
        };
        let dc = self
            .runtime
            .block_on(pc.create_data_channel(&init.label, Some(opts)))
            .map_err(be)?;
        // Threshold 0 so the core emits buffered-amount-low events when
        // the channel fully drains, which we turn into DrainedBytes.
        let _ = self
            .runtime
            .block_on(dc.set_buffered_amount_low_threshold(0));
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.channels.lock().unwrap().insert(id, dc.clone());
        self.sent.lock().unwrap().insert(id, SentState::default());
        let lifecycle = Arc::new(DcLifecycleState::default());
        lifecycle
            .negotiated
            .store(init.negotiated, Ordering::SeqCst);
        self.dc_lifecycle
            .lock()
            .unwrap()
            .insert(id, lifecycle.clone());
        spawn_dc_pump(
            dc,
            id,
            self.thread.clone(),
            self.runtime.handle().clone(),
            lifecycle,
            self.seen_dc_channels.clone(),
            self.states.clone(),
        );
        Ok(id)
    }

    fn set_data_channel_buffered_amount_low_threshold(
        &mut self,
        id: &DataChannelId,
        threshold: u32,
    ) -> WebRtcResult {
        let dc = self.channels.lock().unwrap().get(id).cloned();
        if let Some(dc) = dc {
            self.runtime
                .block_on(dc.set_buffered_amount_low_threshold(threshold))
                .map_err(be)?;
        }
        self.sent
            .lock()
            .unwrap()
            .entry(*id)
            .or_default()
            .low_threshold = threshold;
        Ok(())
    }

    fn close_data_channel(&mut self, id: &DataChannelId) -> WebRtcResult {
        let dc = self.channels.lock().unwrap().get(id).cloned();
        let lifecycle = self.dc_lifecycle.lock().unwrap().get(id).cloned();
        let negotiated = lifecycle
            .as_ref()
            .is_some_and(|l| l.negotiated.load(Ordering::SeqCst));
        if let Some(l) = &lifecycle {
            l.local_close.store(true, Ordering::SeqCst);
        }
        if let Some(dc) = dc {
            if let Err(e) = self.runtime.block_on(dc.close()) {
                warn!("pure-rust webrtc close_data_channel {id}: {e}");
            }
        }
        if negotiated && let Some(l) = &lifecycle {
            // Negotiated channels have no DCEP handshake; the core may
            // never emit OnClosing/OnClose for them (no reset is driven
            // for a channel that never opened), so synthesize the local
            // closing/close sequence deterministically. The pump's
            // closed flag suppresses a duplicate if it does fire.
            if !l.closed.swap(true, Ordering::SeqCst) {
                self.signaller.on_data_channel_event(
                    *id,
                    DataChannelEvent::StateChange(DataChannelState::Closing),
                    &self.thread,
                );
                self.signaller
                    .on_data_channel_event(*id, DataChannelEvent::Close, &self.thread);
                self.channels.lock().unwrap().remove(id);
                self.sent.lock().unwrap().remove(id);
            }
        }
        Ok(())
    }

    fn send_data_channel_message(
        &mut self,
        id: &DataChannelId,
        message: &DataChannelMessage,
    ) -> WebRtcResult {
        let dc = match self.channels.lock().unwrap().get(id).cloned() {
            Some(dc) => dc,
            None => return Ok(()),
        };
        let r = match message {
            DataChannelMessage::Text(text) => self.runtime.block_on(dc.send_text(text)),
            DataChannelMessage::Binary(data) => {
                self.runtime.block_on(dc.send(BytesMut::from(&data[..])))
            },
        };
        r.map_err(be)?;
        {
            let mut sent = self.sent.lock().unwrap();
            sent.entry(*id).or_default().sent += message.byte_len();
        }
        // The core's buffered-amount-low event can race ahead of the
        // `sent` increment above (the message may drain before this
        // thread records it), in which case `post_drained` sees no new
        // drained total and no further low event will fire. Schedule a
        // deferred re-check; `post_drained` only emits on a monotonic
        // increase, so back-to-back sends still produce one crossing.
        // (An immediate synchronous echo here made every message look
        // like a drain-to-watermark crossing in script.)
        let thread = self.thread.clone();
        let channel_id = *id;
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(15));
            thread.internal_event(InternalEvent::DataChannelBufferChanged(channel_id));
        });
        Ok(())
    }

    fn internal_event(&mut self, event: InternalEvent) -> WebRtcResult {
        match event {
            InternalEvent::OnNegotiationNeeded => {
                self.signaller.on_negotiation_needed(&self.thread);
            },
            InternalEvent::OnIceCandidate(candidate) => {
                self.signaller.on_ice_candidate(&self.thread, candidate);
            },
            InternalEvent::OnIceCandidateError {
                address,
                port,
                url,
                error_code,
                error_text,
            } => {
                self.signaller.on_ice_candidate_error(
                    &self.thread,
                    address,
                    port,
                    url,
                    error_code,
                    error_text,
                );
            },
            InternalEvent::OnIncomingMedia(track) => {
                self.signaller.on_incoming_media(track);
            },
            InternalEvent::OnDataChannelEvent(channel_id, event) => {
                let present = self.channels.lock().unwrap().contains_key(&channel_id);
                if present {
                    if let DataChannelEvent::Close = event {
                        self.channels.lock().unwrap().remove(&channel_id);
                        self.sent.lock().unwrap().remove(&channel_id);
                        self.dc_lifecycle.lock().unwrap().remove(&channel_id);
                    }
                    self.signaller
                        .on_data_channel_event(channel_id, event, &self.thread);
                }
            },
            InternalEvent::DataChannelBufferChanged(channel_id) => {
                self.post_drained(channel_id);
            },
            InternalEvent::DescriptionAdded(cb, _, _, _) => {
                cb.complete(Ok(()));
            },
            InternalEvent::UpdateSignalingState => {
                let state = self.states.lock().unwrap().signaling;
                if state == Some(SignalingState::Stable) && self.restart_staged {
                    // The restarting negotiation completed: the restart is
                    // resolved, so no synthesis on this stable transition.
                    self.restart_staged = false;
                    self.restart_pending = false;
                }
                if let Some(state) = state {
                    self.signaller.update_signaling_state(state);
                    // Deferred restartIce negotiation-needed synthesis: see
                    // `restart_ice`. Fires on each return to stable while a
                    // restart remains unresolved.
                    if state == SignalingState::Stable &&
                        self.restart_pending &&
                        let Some(pc) = self.pc.clone() &&
                        self.runtime
                            .block_on(pc.current_local_description())
                            .is_some()
                    {
                        self.signaller.on_negotiation_needed(&self.thread);
                    }
                }
            },
            InternalEvent::UpdateGatheringState => {
                let state = self.states.lock().unwrap().gathering;
                self.signaller.update_gathering_state(state);
            },
            InternalEvent::UpdateIceConnectionState => {
                let state = self.states.lock().unwrap().ice_connection;
                self.signaller.update_ice_connection_state(state);
            },
        }
        Ok(())
    }

    fn quit(&mut self) {
        if !self.closed {
            self.closed = true;
            for (_, abort) in self.local_pumps.drain() {
                abort.abort();
            }
            for entry in &mut self.transceivers {
                if let Some(abort) = entry.pump_abort.take() {
                    abort.abort();
                }
            }
            // Deterministic receiver-side sequence: for every channel
            // that is not already closed (and was not locally closed),
            // emit error then closing then close before tearing the
            // connection down, regardless of which poll events the core
            // happens to produce for the abort. Channels are removed
            // from the map first so late pump events are dropped by
            // `internal_event`'s presence check.
            let ids: Vec<DataChannelId> = self.channels.lock().unwrap().keys().cloned().collect();
            for id in &ids {
                let lifecycle = self.dc_lifecycle.lock().unwrap().get(id).cloned();
                self.channels.lock().unwrap().remove(id);
                self.sent.lock().unwrap().remove(id);
                let Some(l) = lifecycle else { continue };
                if l.closed.load(Ordering::SeqCst) {
                    continue;
                }
                l.closed.store(true, Ordering::SeqCst);
                if !l.local_close.load(Ordering::SeqCst) &&
                    !l.error_sent.swap(true, Ordering::SeqCst)
                {
                    self.signaller.on_data_channel_event(
                        *id,
                        DataChannelEvent::Error(be("data channel error")),
                        &self.thread,
                    );
                }
                if !l.closing_sent.swap(true, Ordering::SeqCst) {
                    self.signaller.on_data_channel_event(
                        *id,
                        DataChannelEvent::StateChange(DataChannelState::Closing),
                        &self.thread,
                    );
                }
                self.signaller
                    .on_data_channel_event(*id, DataChannelEvent::Close, &self.thread);
            }
            if let Some(pc) = self.pc.take() {
                let _ = self.runtime.block_on(pc.close());
            }
        }
    }
}
