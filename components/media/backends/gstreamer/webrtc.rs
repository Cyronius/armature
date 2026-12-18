/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::{cmp, mem};

use glib;
use glib::prelude::*;
use gstreamer;
use gstreamer::prelude::*;
use gstreamer_sdp;
use gstreamer_webrtc;
use log::warn;
use servo_media_streams::MediaStreamType;
use servo_media_streams::registry::{MediaStreamId, RegisteredStream, get_stream};
use servo_media_webrtc::datachannel::DataChannelId;
use servo_media_webrtc::thread::InternalEvent;
use servo_media_webrtc::{WebRtcController as WebRtcThread, *};

use super::BACKEND_BASE_TIME;
use crate::datachannel::GStreamerWebRtcDataChannel;
use crate::media_stream::{GStreamerMediaStream, GstreamerMediaSocket, RtpBranch, RtpOutput};

// TODO:
// - figure out purpose of glib loop

#[derive(Debug, Clone)]
pub struct MLineInfo {
    /// The caps for the given m-line
    caps: gstreamer::Caps,
    /// Whether or not this sink pad has already been connected
    is_used: bool,
}

enum DataChannelEventTarget {
    Buffered(Vec<DataChannelEvent>),
    Created(GStreamerWebRtcDataChannel),
}

pub struct GStreamerWebRtcController {
    webrtc: gstreamer::Element,
    pipeline: gstreamer::Pipeline,
    /// We can't trigger a negotiation-needed event until we have streams, or otherwise
    /// a createOffer() call will lead to bad SDP. Instead, we delay negotiation.
    delayed_negotiation: bool,
    /// A handle to the event loop abstraction surrounding the webrtc implementations,
    /// which lets gstreamer callbacks send events back to the event loop to run on this object
    thread: WebRtcThread,
    signaller: Box<dyn WebRtcSignaller>,
    /// All the streams that are actually connected to the webrtcbin (i.e., their presence has already
    /// been negotiated)
    streams: Vec<MediaStreamId>,
    /// Disconnected streams that are waiting to be linked. Streams are
    /// only linked when:
    ///
    /// - An offer is made (all pending streams are flushed)
    /// - An offer is received (all matching pending streams are flushed)
    /// - A stream is added when there is a so-far-disconnected remote-m-line
    ///
    /// In other words, these are all yet to be negotiated
    ///
    /// See link_stream
    pending_streams: Vec<MediaStreamId>,
    /// Each new webrtc stream should have a new payload/pt value, starting at 96
    ///
    /// This is maintained as a known yet-unused payload number, being incremented whenever
    /// we use it, and set to (remote_pt + 1) if the remote sends us a stream with a higher pt
    pt_counter: i32,
    /// We keep track of how many request pads have been created on webrtcbin
    /// so that we can request more to fill in the gaps and acquire a specific pad if necessary
    request_pad_counter: usize,
    /// Streams need to be connected to the relevant sink pad, and we figure this out
    /// by keeping track of the caps of each m-line in the SDP.
    remote_mline_info: Vec<MLineInfo>,
    /// Temporary storage for remote_mline_info until the remote description is applied
    ///
    /// Without this, a unluckily timed call to link_stream() may happen before the webrtcbin
    /// knows the remote description, but while we _think_ it does
    pending_remote_mline_info: Vec<MLineInfo>,
    /// In case we get multiple remote offers, this lets us keep track of which is the newest
    remote_offer_generation: u32,
    _main_loop: glib::MainLoop,
    data_channels: Arc<Mutex<HashMap<DataChannelId, DataChannelEventTarget>>>,
    next_data_channel_id: Arc<AtomicUsize>,
    transceivers: Vec<NativeTransceiver>,
    discovered_transceivers: Arc<Mutex<Vec<NativeRtpTransceiver>>>,
    receivers: NativeReceivers,
}

type NativeRtpTransceiver = gstreamer_webrtc::WebRTCRTPTransceiver;
type NativeReceivers =
    Arc<Mutex<HashMap<NativeRtpTransceiver, (Arc<RegisteredStream>, GstreamerMediaSocket)>>>;

struct NativeTransceiver {
    object: NativeRtpTransceiver,
    kind: MediaStreamType,
    caps: gstreamer::Caps,
    payload: i32,
    sink: Option<gstreamer::Pad>,
    branch: Option<RtpBranch>,
    output: Option<RtpOutput>,
}

fn native_direction(
    direction: TransceiverDirection,
) -> gstreamer_webrtc::WebRTCRTPTransceiverDirection {
    use gstreamer_webrtc::WebRTCRTPTransceiverDirection as Native;
    match direction {
        TransceiverDirection::SendRecv => Native::Sendrecv,
        TransceiverDirection::SendOnly => Native::Sendonly,
        TransceiverDirection::RecvOnly => Native::Recvonly,
        TransceiverDirection::Inactive => Native::Inactive,
    }
}

fn transceiver_direction(
    direction: gstreamer_webrtc::WebRTCRTPTransceiverDirection,
) -> Option<TransceiverDirection> {
    use gstreamer_webrtc::WebRTCRTPTransceiverDirection as Native;
    match direction {
        Native::Sendrecv => Some(TransceiverDirection::SendRecv),
        Native::Sendonly => Some(TransceiverDirection::SendOnly),
        Native::Recvonly => Some(TransceiverDirection::RecvOnly),
        Native::Inactive => Some(TransceiverDirection::Inactive),
        _ => None,
    }
}

fn rtp_caps(kind: MediaStreamType, payload: i32) -> gstreamer::Caps {
    let caps = gstreamer::Caps::builder("application/x-rtp").field("payload", payload);
    match kind {
        MediaStreamType::Audio => caps
            .field("media", "audio")
            .field("encoding-name", "OPUS")
            .field("clock-rate", 48000i32)
            .field("encoding-params", "2")
            .build(),
        MediaStreamType::Video => caps
            .field("media", "video")
            .field("encoding-name", "VP8")
            .field("clock-rate", 90000i32)
            .build(),
    }
}

fn transceiver_mid(object: &NativeRtpTransceiver) -> Option<String> {
    object
        .find_property("mid")
        .and_then(|_| object.property("mid"))
}

fn remote_media<'a>(
    description: Option<&'a gstreamer_sdp::SDPMessageRef>,
    mid: &str,
) -> Option<&'a gstreamer_sdp::SDPMediaRef> {
    description?
        .medias()
        .find(|media| media.attribute_val("mid") == Some(mid))
}

fn receiver_stream(
    receivers: &NativeReceivers,
    transceiver: &NativeRtpTransceiver,
    kind: MediaStreamType,
) -> (Arc<RegisteredStream>, gstreamer::Element) {
    let mut receivers = receivers.lock().unwrap();
    let (track, socket) = receivers.entry(transceiver.clone()).or_insert_with(|| {
        let (track, socket) = GStreamerMediaStream::create_proxy(kind);
        (Arc::new(RegisteredStream::new(track)), socket)
    });
    (track.clone(), socket.proxy_sink().clone())
}

impl WebRtcControllerBackend for GStreamerWebRtcController {
    fn add_ice_candidate(&mut self, candidate: IceCandidate) -> WebRtcResult {
        self.webrtc.emit_by_name::<()>(
            "add-ice-candidate",
            &[&candidate.sdp_mline_index, &candidate.candidate],
        );
        Ok(())
    }

    fn set_remote_description(&mut self, desc: SessionDescription, cb: WebRtcCallback<()>) {
        self.set_description(desc, DescriptionType::Remote, cb);
    }

    fn set_local_description(&mut self, desc: SessionDescription, cb: WebRtcCallback<()>) {
        self.set_description(desc, DescriptionType::Local, cb);
    }

    fn create_offer(&mut self, cb: WebRtcCallback<SessionDescription>) {
        if let Err(error) = self.flush_pending_streams(true) {
            cb.complete(Err(error));
            return;
        }
        if let Err(error) = self.pipeline.set_state(gstreamer::State::Playing) {
            cb.complete(Err(error.into()));
            return;
        }
        let promise = gstreamer::Promise::with_change_func(move |reply| {
            cb.complete(read_created_description(SdpType::Offer, reply));
        });

        self.webrtc
            .emit_by_name::<()>("create-offer", &[&None::<gstreamer::Structure>, &promise]);
    }

    fn create_answer(&mut self, cb: WebRtcCallback<SessionDescription>) {
        let promise = gstreamer::Promise::with_change_func(move |reply| {
            cb.complete(read_created_description(SdpType::Answer, reply));
        });

        self.webrtc
            .emit_by_name::<()>("create-answer", &[&None::<gstreamer::Structure>, &promise]);
    }

    fn add_stream(&mut self, stream_id: &MediaStreamId) -> WebRtcResult {
        let stream =
            get_stream(stream_id).expect("Media streams registry does not contain such ID");
        let mut stream = stream.lock().unwrap();
        let stream = stream
            .as_mut_any()
            .downcast_mut::<GStreamerMediaStream>()
            .ok_or("Does not currently support non-gstreamer streams")?;
        self.link_stream(stream_id, stream, false)?;
        if self.delayed_negotiation && (self.streams.len() > 1 || self.pending_streams.len() > 1) {
            self.delayed_negotiation = false;
            self.signaller.on_negotiation_needed(&self.thread);
        }
        Ok(())
    }

    fn add_transceiver(&mut self, init: TransceiverInit) -> Result<TransceiverState, WebRtcError> {
        let payload = match init.kind {
            MediaStreamType::Audio => 111,
            MediaStreamType::Video => 96,
        };
        let caps = rtp_caps(init.kind, payload);
        let direction = native_direction(init.direction);
        let object = self
            .webrtc
            .emit_by_name::<Option<gstreamer_webrtc::WebRTCRTPTransceiver>>(
                "add-transceiver",
                &[&direction, &caps],
            )
            .ok_or("GStreamer could not create an RTP transceiver")?;
        let id = self.transceivers.len();
        self.transceivers.push(NativeTransceiver {
            object,
            kind: init.kind,
            caps,
            payload,
            sink: None,
            branch: None,
            output: None,
        });
        if let Some(track) = init.track {
            if let Err(error) = self.attach_rtp_branch(id, &track, init.stream_id.as_deref()) {
                let transceiver = self.transceivers.pop().unwrap();
                self.discovered_transceivers
                    .lock()
                    .unwrap()
                    .retain(|object| *object != transceiver.object);
                transceiver
                    .object
                    .set_direction(native_direction(TransceiverDirection::Inactive));
                return Err(error);
            }
        }
        if std::mem::take(&mut self.delayed_negotiation) {
            self.signaller.on_negotiation_needed(&self.thread);
        }
        Ok(self.snapshot_transceiver(id, None))
    }

    fn transceiver_states(&mut self) -> Result<Vec<TransceiverState>, WebRtcError> {
        let remote = self
            .webrtc
            .property::<Option<gstreamer_webrtc::WebRTCSessionDescription>>("remote-description");
        let remote = remote.as_ref().map(|description| description.sdp());
        let native = self.discovered_transceivers.lock().unwrap().clone();
        for object in native {
            if self
                .transceivers
                .iter()
                .any(|transceiver| transceiver.object == object)
            {
                continue;
            }
            let Some(mid) = transceiver_mid(&object) else {
                continue;
            };
            let Some(media) = remote_media(remote.as_deref(), &mid) else {
                continue;
            };
            let kind = match media.media() {
                Some("audio") => MediaStreamType::Audio,
                Some("video") => MediaStreamType::Video,
                _ => continue,
            };
            let encoding = match kind {
                MediaStreamType::Audio => "OPUS",
                MediaStreamType::Video => "VP8",
            };
            let payload = media
                .formats()
                .filter_map(|format| format.parse::<i32>().ok())
                .find(|payload| {
                    media
                        .caps_from_media(*payload)
                        .and_then(|caps| {
                            caps.structure(0)
                                .and_then(|structure| structure.get::<String>("encoding-name").ok())
                        })
                        .is_some_and(|name| name.eq_ignore_ascii_case(encoding))
                });
            let caps = payload.map_or_else(
                || gstreamer::Caps::new_empty(),
                |payload| rtp_caps(kind, payload),
            );
            self.transceivers.push(NativeTransceiver {
                object,
                kind,
                caps,
                payload: payload.unwrap_or_default(),
                sink: None,
                branch: None,
                output: None,
            });
        }
        Ok((0..self.transceivers.len())
            .map(|id| self.snapshot_transceiver(id, remote.as_deref()))
            .collect())
    }

    fn set_transceiver_direction(
        &mut self,
        id: TransceiverId,
        direction: TransceiverDirection,
    ) -> WebRtcResult {
        let transceiver = self.transceivers.get(id).ok_or("Unknown RTP transceiver")?;
        transceiver
            .object
            .set_direction(native_direction(direction));
        Ok(())
    }

    fn set_transceiver_track(
        &mut self,
        id: TransceiverId,
        track: Option<MediaStreamId>,
        stream_id: Option<String>,
        direction: Option<TransceiverDirection>,
    ) -> WebRtcResult {
        self.transceivers.get(id).ok_or("Unknown RTP transceiver")?;
        if let Some(track) = track {
            self.attach_rtp_branch(id, &track, stream_id.as_deref())?;
        } else {
            self.transceivers[id].branch.take();
        }
        if let Some(direction) = direction {
            self.set_transceiver_direction(id, direction)?;
        }
        Ok(())
    }

    fn create_data_channel(&mut self, init: &DataChannelInit) -> WebRtcDataChannelResult {
        let id = self.next_data_channel_id.fetch_add(1, Ordering::Relaxed);
        match GStreamerWebRtcDataChannel::new(&id, &self.webrtc, &self.thread, init) {
            Ok(channel) => register_data_channel(self.data_channels.clone(), id, channel),
            Err(error) => Err(WebRtcError::Backend(error)),
        }
    }

    fn close_data_channel(&mut self, id: &DataChannelId) -> WebRtcResult {
        // There is no need to unregister the channel here. It will be unregistered
        // when the data channel backend triggers the on closed event.
        let mut data_channels = self.data_channels.lock().unwrap();
        match data_channels.get(id) {
            Some(ref channel) => match channel {
                DataChannelEventTarget::Created(channel) => {
                    channel.close();
                    Ok(())
                },
                DataChannelEventTarget::Buffered(_) => data_channels
                    .remove(id)
                    .ok_or(WebRtcError::Backend("Unknown data channel".to_owned()))
                    .map(|_| ()),
            },
            None => Err(WebRtcError::Backend("Unknown data channel".to_owned())),
        }
    }

    fn send_data_channel_message(
        &mut self,
        id: &DataChannelId,
        message: &DataChannelMessage,
    ) -> WebRtcResult {
        match self.data_channels.lock().unwrap().get_mut(id) {
            Some(DataChannelEventTarget::Created(channel)) => {
                channel.send(message);
                if let Some(drained_bytes) = channel.update_drained_bytes() {
                    self.signaller.on_data_channel_event(
                        *id,
                        DataChannelEvent::DrainedBytes(drained_bytes),
                        &self.thread,
                    );
                }
                Ok(())
            },
            Some(DataChannelEventTarget::Buffered(_)) => Ok(()),
            None => Err(WebRtcError::Backend("Unknown data channel".to_owned())),
        }
    }

    fn configure(&mut self, stun_server: &str, policy: BundlePolicy) -> WebRtcResult {
        self.webrtc
            .set_property_from_str("stun-server", stun_server);
        self.webrtc
            .set_property_from_str("bundle-policy", policy.as_str());
        Ok(())
    }

    fn internal_event(&mut self, e: thread::InternalEvent) -> WebRtcResult {
        match e {
            InternalEvent::OnNegotiationNeeded => {
                if self.streams.is_empty() &&
                    self.pending_streams.is_empty() &&
                    self.transceivers.is_empty() &&
                    self.data_channels.lock().unwrap().is_empty()
                {
                    // we have no streams

                    // If the pipeline starts playing and on-negotiation-needed is present before there are any
                    // media streams, an invalid SDP offer will be created. Therefore, delay emitting the signal
                    self.delayed_negotiation = true;
                } else {
                    self.signaller.on_negotiation_needed(&self.thread);
                }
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
                let mut data_channels = self.data_channels.lock().unwrap();
                match data_channels.get_mut(&channel_id) {
                    None => {
                        data_channels
                            .insert(channel_id, DataChannelEventTarget::Buffered(vec![event]));
                    },
                    Some(ref mut channel) => match channel {
                        &mut &mut DataChannelEventTarget::Buffered(ref mut events) => {
                            events.push(event);
                            return Ok(());
                        },
                        DataChannelEventTarget::Created(_) => {
                            if let DataChannelEvent::Close = event {
                                data_channels.remove(&channel_id);
                            }
                            self.signaller
                                .on_data_channel_event(channel_id, event, &self.thread);
                        },
                    },
                }
            },
            InternalEvent::DataChannelBufferChanged(id) => {
                let mut channels = self.data_channels.lock().unwrap();
                if let Some(DataChannelEventTarget::Created(channel)) = channels.get_mut(&id) &&
                    let Some(drained_bytes) = channel.update_drained_bytes()
                {
                    self.signaller.on_data_channel_event(
                        id,
                        DataChannelEvent::DrainedBytes(drained_bytes),
                        &self.thread,
                    );
                }
            },
            InternalEvent::DescriptionAdded(cb, description_type, ty, remote_offer_generation) => {
                if description_type == DescriptionType::Remote &&
                    ty == SdpType::Offer &&
                    remote_offer_generation == self.remote_offer_generation
                {
                    mem::swap(
                        &mut self.pending_remote_mline_info,
                        &mut self.remote_mline_info,
                    );
                    self.pending_remote_mline_info.clear();
                    if let Err(error) = self.flush_pending_streams(false) {
                        cb.complete(Err(error));
                        return Ok(());
                    }
                }
                cb.complete(
                    self.pipeline
                        .set_state(gstreamer::State::Playing)
                        .map(|_| ())
                        .map_err(WebRtcError::from),
                );
            },
            InternalEvent::UpdateSignalingState => {
                use gstreamer_webrtc::WebRTCSignalingState::*;
                let val = self
                    .webrtc
                    .property::<gstreamer_webrtc::WebRTCSignalingState>("signaling-state");
                let state = match val {
                    Stable => SignalingState::Stable,
                    HaveLocalOffer => SignalingState::HaveLocalOffer,
                    HaveRemoteOffer => SignalingState::HaveRemoteOffer,
                    HaveLocalPranswer => SignalingState::HaveLocalPranswer,
                    HaveRemotePranswer => SignalingState::HaveRemotePranswer,
                    Closed => SignalingState::Closed,
                    i => {
                        return Err(WebRtcError::Backend(format!(
                            "unknown signaling state: {:?}",
                            i
                        )));
                    },
                };
                self.signaller.update_signaling_state(state);
            },
            InternalEvent::UpdateGatheringState => {
                use gstreamer_webrtc::WebRTCICEGatheringState::*;
                let val = self
                    .webrtc
                    .property::<gstreamer_webrtc::WebRTCICEGatheringState>("ice-gathering-state");
                let state = match val {
                    New => GatheringState::New,
                    Gathering => GatheringState::Gathering,
                    Complete => GatheringState::Complete,
                    i => {
                        return Err(WebRtcError::Backend(format!(
                            "unknown gathering state: {:?}",
                            i
                        )));
                    },
                };
                self.signaller.update_gathering_state(state);
            },
            InternalEvent::UpdateIceConnectionState => {
                use gstreamer_webrtc::WebRTCICEConnectionState::*;
                let val = self
                    .webrtc
                    .property::<gstreamer_webrtc::WebRTCICEConnectionState>("ice-connection-state");
                let state = match val {
                    New => IceConnectionState::New,
                    Checking => IceConnectionState::Checking,
                    Connected => IceConnectionState::Connected,
                    Completed => IceConnectionState::Completed,
                    Disconnected => IceConnectionState::Disconnected,
                    Failed => IceConnectionState::Failed,
                    Closed => IceConnectionState::Closed,
                    i => {
                        return Err(WebRtcError::Backend(format!(
                            "unknown ICE connection state: {:?}",
                            i
                        )));
                    },
                };
                self.signaller.update_ice_connection_state(state);
            },
        }
        Ok(())
    }

    fn quit(&mut self) {
        self.signaller.close();

        if let Err(error) = self.pipeline.set_state(gstreamer::State::Null) {
            warn!("Failed to stop the WebRTC pipeline: {error}");
        }
    }
}

impl GStreamerWebRtcController {
    fn snapshot_transceiver(
        &self,
        id: TransceiverId,
        remote: Option<&gstreamer_sdp::SDPMessageRef>,
    ) -> TransceiverState {
        let transceiver = &self.transceivers[id];
        let object = &transceiver.object;
        let mid = transceiver_mid(object);
        let media = mid.as_deref().and_then(|mid| remote_media(remote, mid));
        let remote_sending = media.is_some_and(|media| {
            (media.port() != 0 || media.attributes().any(|attr| attr.key() == "bundle-only")) &&
                !media
                    .attributes()
                    .any(|attr| matches!(attr.key(), "inactive" | "recvonly"))
        });
        let mut remote_stream_ids: Option<Vec<String>> = None;
        if let Some(media) = media.filter(|_| remote_sending) {
            // RFC 8830 media-level MSIDs take priority over GStreamer's SSRC attributes.
            let has_msid = media.attributes().any(|attr| attr.key() == "msid");
            for attr in media.attributes() {
                let value = match attr.key() {
                    "msid" => attr.value(),
                    "ssrc" if !has_msid => attr
                        .value()
                        .and_then(|value| value.split_once(' '))
                        .and_then(|(_, value)| value.strip_prefix("msid:")),
                    _ => None,
                };
                if let Some(stream_id) =
                    value.and_then(|value| value.split_ascii_whitespace().next())
                {
                    let ids = remote_stream_ids.get_or_insert_with(Vec::new);
                    if stream_id != "-" && !ids.iter().any(|item| item == stream_id) {
                        ids.push(stream_id.to_owned());
                    }
                }
            }
        }
        TransceiverState {
            id,
            kind: transceiver.kind,
            receiver_track: receiver_stream(&self.receivers, object, transceiver.kind).0,
            mid,
            direction: transceiver_direction(object.direction())
                .unwrap_or(TransceiverDirection::Inactive),
            current_direction: object
                .find_property("current-direction")
                .and_then(|_| transceiver_direction(object.property("current-direction"))),
            remote_sending,
            remote_stream_ids,
        }
    }

    fn create_rtp_branch(
        track: &MediaStreamId,
        kind: MediaStreamType,
        output: &RtpOutput,
    ) -> Result<RtpBranch, WebRtcError> {
        let stream = get_stream(track).ok_or("Unknown media track")?;
        let mut stream = stream
            .lock()
            .map_err(|_| WebRtcError::from("Media track lock failed"))?;
        if stream.ty() != kind {
            return Err(WebRtcError::from("Media track has the wrong kind"));
        }
        stream
            .as_mut_any()
            .downcast_mut::<GStreamerMediaStream>()
            .ok_or_else(|| WebRtcError::from("Cannot send a non-GStreamer media track"))?
            .rtp_branch(output)
    }

    fn attach_rtp_branch(
        &mut self,
        id: TransceiverId,
        track: &MediaStreamId,
        stream_id: Option<&str>,
    ) -> WebRtcResult {
        use gstreamer_webrtc::WebRTCRTPTransceiverDirection as Native;
        let transceiver = &self.transceivers[id];
        if transceiver.caps.is_empty() {
            return Err(WebRtcError::from("No compatible RTP sender codec"));
        }
        if let Some(output) = &transceiver.output {
            let branch = Self::create_rtp_branch(track, transceiver.kind, output)?;
            branch.select();
            if let Some(stream_id) = stream_id &&
                let Some(sink) = &transceiver.sink &&
                sink.find_property("msid").is_some()
            {
                sink.set_property("msid", stream_id);
            }
            self.transceivers[id].branch = Some(branch);
            return Ok(());
        }
        let ssrc = glib::random_int().min(u32::MAX - 1);
        let mut caps = transceiver.caps.clone();
        caps.make_mut().set("ssrc", ssrc);
        let output = RtpOutput::new(
            &self.pipeline,
            transceiver.kind,
            &caps,
            transceiver.payload,
            ssrc,
        )?;
        let sink = {
            let template = self
                .webrtc
                .pad_template("sink_%u")
                .ok_or("No RTP sink template")?;
            let direction = transceiver.object.direction();
            let mline = transceiver.object.mlineindex();
            let name = (mline != u32::MAX).then(|| format!("sink_{mline}"));
            let mut other_directions = Vec::new();
            if name.is_none() {
                // Before SDP assigns a MID, GStreamer matches a free sending
                // transceiver by its kind and caps. Temporarily exclude its siblings.
                for (other_id, other) in self.transceivers.iter().enumerate() {
                    if other_id != id && other.kind == transceiver.kind && other.sink.is_none() {
                        let direction = other.object.direction();
                        if matches!(direction, Native::Sendrecv | Native::Sendonly) {
                            other.object.set_direction(Native::Inactive);
                            other_directions.push((&other.object, direction));
                        }
                    }
                }
            }
            if matches!(direction, Native::Recvonly | Native::Inactive) {
                transceiver.object.set_direction(Native::Sendrecv);
            }
            let sink = self
                .webrtc
                .request_pad(&template, name.as_deref(), Some(&transceiver.caps));
            transceiver.object.set_direction(direction);
            for (object, direction) in other_directions {
                object.set_direction(direction);
            }
            let sink = sink.ok_or("Cannot request the transceiver's RTP sink")?;
            if sink.property::<gstreamer_webrtc::WebRTCRTPTransceiver>("transceiver") !=
                transceiver.object
            {
                self.webrtc.release_request_pad(&sink);
                return Err(WebRtcError::from(
                    "GStreamer selected a different RTP transceiver",
                ));
            }
            sink
        };
        if let Some(stream_id) = stream_id &&
            sink.find_property("msid").is_some()
        {
            sink.set_property("msid", stream_id);
        }
        let branch = (|| {
            output.source_pad().link(&sink)?;
            output.start()?;
            Self::create_rtp_branch(track, transceiver.kind, &output)
        })();
        let branch = match branch {
            Ok(branch) => branch,
            Err(error) => {
                self.webrtc.release_request_pad(&sink);
                return Err(error);
            },
        };
        branch.select();
        self.transceivers[id].sink = Some(sink);
        self.transceivers[id].branch = Some(branch);
        self.transceivers[id].output = Some(output);
        Ok(())
    }

    fn set_description(
        &mut self,
        desc: SessionDescription,
        description_type: DescriptionType,
        cb: WebRtcCallback<()>,
    ) {
        let ty = match desc.type_ {
            SdpType::Answer => gstreamer_webrtc::WebRTCSDPType::Answer,
            SdpType::Offer => gstreamer_webrtc::WebRTCSDPType::Offer,
            SdpType::Pranswer => gstreamer_webrtc::WebRTCSDPType::Pranswer,
            SdpType::Rollback => gstreamer_webrtc::WebRTCSDPType::Rollback,
        };

        let kind = match description_type {
            DescriptionType::Local => "set-local-description",
            DescriptionType::Remote => "set-remote-description",
        };

        let sdp = match gstreamer_sdp::SDPMessage::parse_buffer(desc.sdp.as_bytes()) {
            Ok(sdp) => sdp,
            Err(error) => {
                cb.complete(Err(error.into()));
                return;
            },
        };
        if description_type == DescriptionType::Remote {
            self.remote_offer_generation += 1;
            self.store_remote_mline_info(&sdp);
        }
        let answer = gstreamer_webrtc::WebRTCSessionDescription::new(ty, sdp);
        let thread = self.thread.clone();
        let remote_offer_generation = self.remote_offer_generation;
        let promise = gstreamer::Promise::with_change_func(move |reply| {
            if let Err(error) = check_promise_reply(reply) {
                cb.complete(Err(error));
                return;
            }
            // remote_offer_generation here ensures that DescriptionAdded doesn't
            // flush pending_remote_mline_info for stale remote offer callbacks
            thread.internal_event(InternalEvent::DescriptionAdded(
                cb,
                description_type,
                desc.type_,
                remote_offer_generation,
            ));
        });
        self.webrtc.emit_by_name::<()>(kind, &[&answer, &promise]);
    }

    fn store_remote_mline_info(&mut self, sdp: &gstreamer_sdp::SDPMessage) {
        self.pending_remote_mline_info.clear();
        for media in sdp.medias() {
            let mut caps = gstreamer::Caps::new_empty();
            let caps_mut = caps.get_mut().expect("Fresh caps should be uniquely owned");
            for pt in media
                .formats()
                .filter_map(|format| format.parse::<i32>().ok())
            {
                let Some(format_caps) = media
                    .caps_from_media(pt)
                    .filter(|_| (0..=127).contains(&pt))
                else {
                    continue;
                };
                caps_mut.append(format_caps);
                self.pt_counter = cmp::max(self.pt_counter, pt + 1);
            }
            for s in caps_mut.iter_mut() {
                // the caps are application/x-unknown by default, which will fail
                // to intersect
                //
                // see https://gitlab.freedesktop.org/gstreamer/gst-plugins-bad/blob/ba62917fbfd98ea76d4e066a6f18b4a14b847362/ext/webrtc/gstwebrtcbin.c#L2521
                s.set_name("application/x-rtp")
            }
            // This info is not current until the promise from set-remote-description is resolved,
            // to avoid any races where we attempt to link streams before the promise resolves we
            // queue this up in a pending buffer
            self.pending_remote_mline_info.push(MLineInfo {
                caps,
                // XXXManishearth in the (yet unsupported) case of dynamic stream addition and renegotiation
                // this will need to be checked against the current set of streams
                is_used: false,
            });
        }
    }

    /// Streams need to be linked to the correct pads, so we buffer them up until we know enough
    /// to do this.
    ///
    /// When we get a remote offer, we store the relevant m-line information so that we can
    /// pick the correct sink pad and payload. Shortly after we look for any pending streams
    /// and connect them to available compatible m-lines using link_stream.
    ///
    /// When we create an offer, we're controlling the pad order, so we set request_new_pads
    /// to true and forcefully link all pending streams before generating the offer.
    ///
    /// When request_new_pads is false, we may still request new pads, however we only do this for
    /// streams that have already been negotiated by the remote.
    fn link_stream(
        &mut self,
        stream_id: &MediaStreamId,
        stream: &mut GStreamerMediaStream,
        request_new_pads: bool,
    ) -> WebRtcResult {
        let caps = stream.caps();
        let idx = self
            .remote_mline_info
            .iter()
            .enumerate()
            .filter(|(_, x)| !x.is_used)
            .find_map(|(idx, mline)| {
                mline
                    .caps
                    .intersect(caps)
                    .iter()
                    .find_map(|caps| caps.get::<i32>("payload").ok())
                    .map(|payload| (idx, payload))
            });
        if let Some((idx, payload)) = idx {
            if idx >= self.request_pad_counter {
                for i in self.request_pad_counter..=idx {
                    // webrtcbin needs you to request pads (or use element.link(webrtcbin))
                    // however, it also wants them to be connected in the correct order.
                    //
                    // Here, we make sure all the numbered sink pads have been created beforehand, up to
                    // and including the one we need here.
                    //
                    // An alternate fix is to sort pending_streams according to the m-line index
                    // and just do it in order. This also seems brittle.
                    self.webrtc
                        .request_pad_simple(&format!("sink_{}", i))
                        .ok_or("Cannot request sink pad")?;
                }
                self.request_pad_counter = idx + 1;
            }
            stream.attach_to_pipeline(&self.pipeline);
            let element = stream.encoded().map_err(|_| {
                WebRtcError::Backend(String::from("Failed to attach encoding adapters to stream"))
            })?;
            self.remote_mline_info[idx].is_used = true;
            let caps = stream.caps_with_payload(payload);
            element.set_property("caps", &caps);
            let src = element.static_pad("src").ok_or("Cannot request src pad")?;
            let sink = self
                .webrtc
                .static_pad(&format!("sink_{}", idx))
                .ok_or("Cannot request sink pad")?;
            src.link(&sink)?;
            self.streams.push(*stream_id);
        } else if request_new_pads {
            stream.attach_to_pipeline(&self.pipeline);
            let element = stream.encoded().map_err(|_| {
                WebRtcError::Backend(String::from("Failed to attach encoding adapters to stream"))
            })?;
            let caps = stream.caps_with_payload(self.pt_counter);
            self.pt_counter += 1;
            element.set_property("caps", &caps);
            let src = element.static_pad("src").ok_or("Cannot request src pad")?;
            let sink = self
                .webrtc
                .request_pad_simple(&format!("sink_{}", self.request_pad_counter))
                .ok_or("Cannot request sink pad")?;
            self.request_pad_counter += 1;
            src.link(&sink)?;
            self.streams.push(*stream_id);
        } else {
            self.pending_streams.push(*stream_id);
        }
        Ok(())
    }

    /// link_stream, but for all pending streams
    fn flush_pending_streams(&mut self, request_new_pads: bool) -> WebRtcResult {
        let pending_streams = std::mem::take(&mut self.pending_streams);
        for stream_id in pending_streams {
            let stream =
                get_stream(&stream_id).expect("Media streams registry does not contain such ID");
            let mut stream = stream.lock().unwrap();
            let stream = stream
                .as_mut_any()
                .downcast_mut::<GStreamerMediaStream>()
                .ok_or("Does not currently support non-gstreamer streams")?;
            self.link_stream(&stream_id, stream, request_new_pads)?;
        }
        Ok(())
    }

    fn start_pipeline(&mut self) -> WebRtcResult {
        self.pipeline.add(&self.webrtc)?;

        // gstreamer needs Sync on these callbacks for some reason
        // https://github.com/sdroege/gstreamer-rs/issues/154
        let thread = Mutex::new(self.thread.clone());
        self.webrtc
            .connect("on-ice-candidate", false, move |values| {
                thread
                    .lock()
                    .unwrap()
                    .internal_event(InternalEvent::OnIceCandidate(candidate(values)));
                None
            });

        let thread = Arc::new(Mutex::new(self.thread.clone()));
        self.webrtc.connect_pad_added({
            let pipeline_weak = self.pipeline.downgrade();
            let receivers = self.receivers.clone();
            move |_element, pad| {
                let Some(pipe) = pipeline_weak.upgrade() else {
                    warn!("Pipeline already deallocated");
                    return;
                };
                process_new_stream(pad, &pipe, thread.clone(), &receivers);
            }
        });

        let discovered = self.discovered_transceivers.clone();
        self.webrtc
            .connect("on-new-transceiver", false, move |values| {
                if let Ok(transceiver) = values[1].get::<NativeRtpTransceiver>() {
                    discovered.lock().unwrap().push(transceiver);
                }
                None
            });

        // gstreamer needs Sync on these callbacks for some reason
        // https://github.com/sdroege/gstreamer-rs/issues/154
        let thread = Mutex::new(self.thread.clone());
        self.webrtc
            .connect("on-negotiation-needed", false, move |_values| {
                thread
                    .lock()
                    .unwrap()
                    .internal_event(InternalEvent::OnNegotiationNeeded);
                None
            });

        let thread = Mutex::new(self.thread.clone());
        self.webrtc
            .connect("notify::signaling-state", false, move |_values| {
                thread
                    .lock()
                    .unwrap()
                    .internal_event(InternalEvent::UpdateSignalingState);
                None
            });
        let thread = Mutex::new(self.thread.clone());
        self.webrtc
            .connect("notify::ice-connection-state", false, move |_values| {
                thread
                    .lock()
                    .unwrap()
                    .internal_event(InternalEvent::UpdateIceConnectionState);
                None
            });
        let thread = Mutex::new(self.thread.clone());
        self.webrtc
            .connect("notify::ice-gathering-state", false, move |_values| {
                thread
                    .lock()
                    .unwrap()
                    .internal_event(InternalEvent::UpdateGatheringState);
                None
            });
        let thread = Mutex::new(self.thread.clone());
        let data_channels = self.data_channels.clone();
        let next_data_channel_id = self.next_data_channel_id.clone();
        self.webrtc
            .connect("on-data-channel", false, move |channel| {
                let channel = channel[1]
                    .get::<gstreamer_webrtc::WebRTCDataChannel>()
                    .map_err(|e| e.to_string())
                    .expect("Invalid data channel");
                let id = next_data_channel_id.fetch_add(1, Ordering::Relaxed);
                let thread_ = thread.lock().unwrap().clone();
                match GStreamerWebRtcDataChannel::from(&id, channel, &thread_) {
                    Ok(channel) => {
                        let mut closed_channel = false;
                        {
                            thread_.internal_event(InternalEvent::OnDataChannelEvent(
                                id,
                                DataChannelEvent::NewChannel(channel.configuration()),
                            ));

                            let mut data_channels = data_channels.lock().unwrap();
                            if let Some(ref mut channel) = data_channels.get_mut(&id) {
                                match channel {
                                    &mut &mut DataChannelEventTarget::Buffered(ref mut events) => {
                                        for event in events.drain(0..) {
                                            if let DataChannelEvent::Close = event {
                                                closed_channel = true
                                            }
                                            thread_.internal_event(
                                                InternalEvent::OnDataChannelEvent(id, event),
                                            );
                                        }
                                    },
                                    _ => debug_assert!(
                                        false,
                                        "Trying to register a data channel with an existing ID"
                                    ),
                                }
                            }
                            data_channels.remove(&id);
                        }
                        if !closed_channel &&
                            register_data_channel(data_channels.clone(), id, channel).is_err()
                        {
                            warn!("Could not register data channel {:?}", id);
                            return None;
                        }
                    },
                    Err(error) => {
                        warn!("Could not create data channel {:?}", error);
                    },
                }
                None
            });

        self.pipeline.set_state(gstreamer::State::Ready)?;
        Ok(())
    }
}

pub fn construct(
    signaller: Box<dyn WebRtcSignaller>,
    thread: WebRtcThread,
) -> Result<GStreamerWebRtcController, WebRtcError> {
    let main_loop = glib::MainLoop::new(None, false);
    let pipeline = gstreamer::Pipeline::with_name("webrtc main");
    pipeline.set_start_time(gstreamer::ClockTime::NONE);
    pipeline.set_base_time(*BACKEND_BASE_TIME);
    pipeline.use_clock(Some(&gstreamer::SystemClock::obtain()));
    let webrtc = gstreamer::ElementFactory::make("webrtcbin")
        .name("sendrecv")
        .build()
        .map_err(|error| format!("webrtcbin element not found: {error:?}"))?;
    if let Some(bin) = webrtc.downcast_ref::<gstreamer::Bin>() {
        bin.connect_element_added(|_, element| {
            if element
                .factory()
                .is_none_or(|factory| factory.name() != "sctpenc")
            {
                return;
            }
            element.connect_pad_added(|_, pad| {
                if pad.direction() != gstreamer::PadDirection::Sink {
                    return;
                }
                pad.add_probe(gstreamer::PadProbeType::BUFFER, |_, info| {
                    if let Some(gstreamer::PadProbeData::Buffer(buffer)) = &mut info.data &&
                        buffer.size() == 0
                    {
                        // GStreamer assigns the empty message PPID but emits a zero-length buffer.
                        // Add RFC 8831's wire byte after the channel's bufferedAmount accounting.
                        buffer
                            .make_mut()
                            .append_memory(gstreamer::Memory::from_slice([0u8]));
                    }
                    gstreamer::PadProbeReturn::Ok
                });
            });
        });
    }
    let mut controller = GStreamerWebRtcController {
        webrtc,
        pipeline,
        signaller,
        thread,
        remote_mline_info: vec![],
        pending_remote_mline_info: vec![],
        streams: vec![],
        pending_streams: vec![],
        pt_counter: 96,
        request_pad_counter: 0,
        remote_offer_generation: 0,
        delayed_negotiation: false,
        _main_loop: main_loop,
        data_channels: Arc::new(Mutex::new(HashMap::new())),
        next_data_channel_id: Arc::new(AtomicUsize::new(0)),
        transceivers: Vec::new(),
        discovered_transceivers: Default::default(),
        receivers: Default::default(),
    };
    controller.start_pipeline()?;
    Ok(controller)
}

fn check_promise_reply(
    reply: Result<Option<&gstreamer::StructureRef>, gstreamer::PromiseError>,
) -> Result<Option<&gstreamer::StructureRef>, WebRtcError> {
    let reply =
        reply.map_err(|error| WebRtcError::from(format!("GStreamer promise failed: {error:?}")))?;
    if let Some(reply) = reply &&
        let Ok(error) = reply.get::<glib::Error>("error")
    {
        return Err(error.into());
    }
    Ok(reply)
}

fn read_created_description(
    ty: SdpType,
    reply: Result<Option<&gstreamer::StructureRef>, gstreamer::PromiseError>,
) -> Result<SessionDescription, WebRtcError> {
    let reply = check_promise_reply(reply)?
        .ok_or_else(|| WebRtcError::from("GStreamer returned no session description"))?
        .get::<gstreamer_webrtc::WebRTCSessionDescription>(ty.as_str())?;

    Ok(SessionDescription {
        sdp: reply.sdp().as_text()?,
        type_: ty,
    })
}

fn on_incoming_stream(
    pipe: &gstreamer::Pipeline,
    thread: Arc<Mutex<WebRtcThread>>,
    pad: &gstreamer::Pad,
    receivers: &NativeReceivers,
) -> WebRtcResult {
    let transceiver = pad
        .property::<Option<NativeRtpTransceiver>>("transceiver")
        .ok_or("No transceiver for the incoming RTP pad")?;
    let decodebin = gstreamer::ElementFactory::make("decodebin").build()?;
    decodebin.connect_pad_added({
        let pipeline_weak = pipe.downgrade();
        let receivers = receivers.clone();
        move |_element, pad| {
            let Some(pipe) = pipeline_weak.upgrade() else {
                return;
            };
            let caps = pad.current_caps().unwrap_or_else(|| pad.query_caps(None));
            let kind = match caps.structure(0).map(|structure| structure.name().as_str()) {
                Some("video/x-raw") => MediaStreamType::Video,
                Some("audio/x-raw") => MediaStreamType::Audio,
                _ => return,
            };
            let (track, sink) = receiver_stream(&receivers, &transceiver, kind);
            if sink.parent().is_some() {
                if let Some(input) = sink.static_pad("sink") &&
                    !input.is_linked()
                {
                    if let Err(error) = pad.link(&input) {
                        warn!("Could not reconnect decoded WebRTC media: {error:?}");
                        return;
                    }
                } else {
                    return;
                }
            } else if let Err(error) = connect_incoming_element(pad, &pipe, &sink) {
                warn!("Could not connect decoded WebRTC media: {error:?}");
                return;
            }
            thread
                .lock()
                .unwrap()
                .internal_event(InternalEvent::OnIncomingMedia(track.id()));
        }
    });
    connect_incoming_element(pad, pipe, &decodebin)
}

fn connect_incoming_element(
    source: &gstreamer::Pad,
    pipeline: &gstreamer::Pipeline,
    element: &gstreamer::Element,
) -> WebRtcResult {
    let sink = element
        .static_pad("sink")
        .ok_or("No incoming media sink pad")?;
    pipeline.add(element)?;
    let result = (|| {
        source.link(&sink)?;
        element.sync_state_with_parent()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = element.set_state(gstreamer::State::Null);
        let _ = pipeline.remove(element);
    }
    result
}

fn process_new_stream(
    pad: &gstreamer::Pad,
    pipe: &gstreamer::Pipeline,
    thread: Arc<Mutex<WebRtcThread>>,
    receivers: &NativeReceivers,
) {
    if pad.direction() != gstreamer::PadDirection::Src {
        // Ignore outgoing pad notifications.
        return;
    }
    if let Err(error) = on_incoming_stream(pipe, thread, pad, receivers) {
        warn!("Could not connect incoming WebRTC RTP: {error:?}");
    }
}

fn candidate(values: &[glib::Value]) -> IceCandidate {
    let _webrtc = values[0]
        .get::<gstreamer::Element>()
        .expect("Invalid argument");
    let sdp_mline_index = values[1].get::<u32>().expect("Invalid argument");
    let candidate = values[2].get::<String>().expect("Invalid argument");

    IceCandidate {
        sdp_mline_index,
        candidate,
    }
}

fn register_data_channel(
    registry: Arc<Mutex<HashMap<DataChannelId, DataChannelEventTarget>>>,
    id: DataChannelId,
    channel: GStreamerWebRtcDataChannel,
) -> WebRtcDataChannelResult {
    if registry.lock().unwrap().contains_key(&id) {
        return Err(WebRtcError::Backend(
            "Could not register data channel. ID collision".to_owned(),
        ));
    }
    registry
        .lock()
        .unwrap()
        .insert(id, DataChannelEventTarget::Created(channel));
    Ok(id)
}
