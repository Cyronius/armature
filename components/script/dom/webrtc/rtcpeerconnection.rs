/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::ops::DerefMut;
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
    StatsEntry, TransceiverDirection, TransceiverInit, WebRtcCallback, WebRtcController,
    WebRtcError, WebRtcSignaller,
};
use stylo_atoms::Atom;

use crate::conversions::Convert;
use crate::dom::bindings::codegen::Bindings::MediaStreamBinding::MediaStreamMethods;
use crate::dom::bindings::codegen::Bindings::PerformanceBinding::PerformanceMethods;
use crate::dom::bindings::codegen::Bindings::RTCDataChannelBinding::RTCDataChannelInit;
use crate::dom::bindings::codegen::Bindings::RTCDtlsTransportBinding::RTCDtlsTransportState;
use crate::dom::bindings::codegen::Bindings::RTCIceCandidateBinding::RTCIceCandidateInit;
use crate::dom::bindings::codegen::Bindings::RTCIceTransportBinding::RTCIceTransportState;
use crate::dom::bindings::codegen::Bindings::RTCPeerConnectionBinding::{
    RTCAnswerOptions, RTCBundlePolicy, RTCConfiguration, RTCIceConnectionState,
    RTCIceCredentialType, RTCIceGatheringState, RTCIceServer, RTCIceTransportPolicy,
    RTCOfferOptions, RTCPeerConnectionMethods, RTCPeerConnectionState, RTCRtcpMuxPolicy,
    RTCRtpTransceiverInit, RTCSignalingState,
};
use crate::dom::bindings::codegen::Bindings::RTCRtpTransceiverBinding::RTCRtpTransceiverDirection;
use crate::dom::bindings::codegen::Bindings::RTCSctpTransportBinding::RTCSctpTransportState;
use crate::dom::bindings::codegen::Bindings::RTCSessionDescriptionBinding::{
    RTCLocalSessionDescriptionInit, RTCSdpType, RTCSessionDescriptionInit,
    RTCSessionDescriptionMethods,
};
use crate::dom::bindings::codegen::Bindings::RTCTrackEventBinding::RTCTrackEventInit;
use crate::dom::bindings::codegen::UnionTypes::{
    MediaStreamTrackOrString, RTCRtpSenderOrRTCRtpReceiverOrMediaStreamTrack,
    StringOrStringSequence,
};
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::refcounted::{Trusted, TrustedPromise};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot, MutNullableDom};
use crate::dom::bindings::str::{DOMString, USVString};
use crate::dom::event::{Event, EventBubbles, EventCancelable};
use crate::dom::eventtarget::EventTarget;
use crate::dom::media::mediastreamtrackevent::MediaStreamTrackEvent;
use crate::dom::mediastream::MediaStream;
use crate::dom::mediastreamtrack::MediaStreamTrack;
use crate::dom::rtcdatachannel::RTCDataChannel;
use crate::dom::rtcdatachannelevent::RTCDataChannelEvent;
use crate::dom::rtcdtlstransport::RTCDtlsTransport;
use crate::dom::rtcicecandidate::RTCIceCandidate;
use crate::dom::rtcicecandidateerrorevent::RTCIceCandidateErrorEvent;
use crate::dom::rtcicetransport::RTCIceTransport;
use crate::dom::rtcpeerconnectioniceevent::RTCPeerConnectionIceEvent;
use crate::dom::rtcrtpreceiver::RTCRtpReceiver;
use crate::dom::rtcrtpsender::RTCRtpSender;
use crate::dom::rtcrtptransceiver::{RTCRtpTransceiver, backend_direction};
use crate::dom::rtcsctptransport::RTCSctpTransport;
use crate::dom::rtcsessiondescription::RTCSessionDescription;
use crate::dom::rtcstatsreport::RTCStatsReport;
use crate::dom::rtctrackevent::RTCTrackEvent;
use crate::dom::window::Window;
use crate::dom::{Promise, RootedPromise, TracedPromise};
use crate::realms::enter_auto_realm;
use crate::tasks::task_source::SendableTaskSource;

/// An ICE candidate received while a `setRemoteDescription()` call was in
/// flight, applied once the remote description lands.
#[derive(JSTraceable, MallocSizeOf)]
struct PendingIceCandidate {
    candidate: DOMString,
    sdp_mid: Option<DOMString>,
    sdp_mline_index: Option<u16>,
    username_fragment: Option<DOMString>,
}

#[derive(JSTraceable, MallocSizeOf, Clone)]
struct StoredIceServer {
    credential: Option<DOMString>,
    credential_type: RTCIceCredentialType,
    urls: Vec<DOMString>,
    username: Option<DOMString>,
}

/// A traceable, cloneable copy of the parts of `RTCConfiguration` that script
/// needs to keep. The generated dictionary is not `Clone` or `MallocSizeOf`.
#[derive(JSTraceable, MallocSizeOf, Clone)]
struct StoredConfiguration {
    bundle_policy: RTCBundlePolicy,
    ice_candidate_pool_size: u8,
    ice_servers: Vec<StoredIceServer>,
    ice_transport_policy: RTCIceTransportPolicy,
    peer_identity: Option<DOMString>,
    rtcp_mux_policy: RTCRtcpMuxPolicy,
}

impl StoredConfiguration {
    fn from_webidl(configuration: &RTCConfiguration) -> Self {
        let ice_servers = configuration
            .iceServers
            .as_ref()
            .map(|servers| {
                servers
                    .iter()
                    .map(|server| StoredIceServer {
                        credential: server.credential.clone(),
                        credential_type: server.credentialType,
                        urls: match server.urls {
                            StringOrStringSequence::String(ref url) => vec![url.clone()],
                            StringOrStringSequence::StringSequence(ref urls) => urls.clone(),
                        },
                        username: server.username.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            bundle_policy: configuration.bundlePolicy,
            ice_candidate_pool_size: configuration.iceCandidatePoolSize,
            ice_servers,
            ice_transport_policy: configuration.iceTransportPolicy,
            peer_identity: configuration.peerIdentity.clone(),
            rtcp_mux_policy: configuration.rtcpMuxPolicy,
        }
    }

    fn to_webidl(&self) -> RTCConfiguration {
        RTCConfiguration {
            bundlePolicy: self.bundle_policy,
            certificates: vec![],
            iceCandidatePoolSize: self.ice_candidate_pool_size,
            iceServers: Some(
                self.ice_servers
                    .iter()
                    .map(|server| RTCIceServer {
                        credential: server.credential.clone(),
                        credentialType: server.credential_type,
                        urls: StringOrStringSequence::StringSequence(server.urls.clone()),
                        username: server.username.clone(),
                    })
                    .collect(),
            ),
            iceTransportPolicy: self.ice_transport_policy,
            peerIdentity: self.peer_identity.clone(),
            rtcpMuxPolicy: self.rtcp_mux_policy,
        }
    }
}

/// Validate a STUN or TURN URI according to RFC 7064 and RFC 7065. Returns
/// whether the URI uses the TURN scheme.
fn validate_ice_server_uri(uri: &str) -> Fallible<bool> {
    let syntax_error = || Error::Syntax(Some(format!("{uri:?} is not a valid STUN or TURN URI")));
    let Some((scheme, rest)) = uri.split_once(':') else {
        return Err(syntax_error());
    };
    let scheme = scheme.to_ascii_lowercase();
    let is_turn = match scheme.as_str() {
        "stun" | "stuns" => false,
        "turn" | "turns" => true,
        _ => return Err(syntax_error()),
    };

    if rest.is_empty() || rest.starts_with("//") {
        return Err(syntax_error());
    }
    // No userinfo, path or fragment is allowed by either grammar.
    if rest.contains(['/', '\\', '#', '@']) {
        return Err(syntax_error());
    }

    let (authority, query) = match rest.split_once('?') {
        Some((authority, query)) => (authority, Some(query)),
        None => (rest, None),
    };

    match (is_turn, query) {
        (false, Some(_)) => return Err(syntax_error()),
        (true, Some(query)) => {
            let query = query.to_ascii_lowercase();
            if query != "transport=udp" && query != "transport=tcp" {
                return Err(syntax_error());
            }
        },
        (true, None) | (false, None) => {},
    }

    let port = if let Some(rest) = authority.strip_prefix('[') {
        let Some((host, rest)) = rest.split_once(']') else {
            return Err(syntax_error());
        };
        if host.is_empty() {
            return Err(syntax_error());
        }
        match rest {
            "" => None,
            rest => match rest.strip_prefix(':') {
                Some(port) => Some(port),
                None => return Err(syntax_error()),
            },
        }
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        // An unbracketed IPv6 address is not a valid URI host here.
        if host.is_empty() || host.contains(':') {
            return Err(syntax_error());
        }
        Some(port)
    } else {
        if authority.is_empty() {
            return Err(syntax_error());
        }
        None
    };

    if let Some(port) = port {
        if port.is_empty() ||
            !port.bytes().all(|byte| byte.is_ascii_digit()) ||
            !matches!(port.parse::<u16>(), Ok(port) if port > 0)
        {
            return Err(syntax_error());
        }
    }

    let host = match authority.rsplit_once(':') {
        Some((host, _)) if !authority.starts_with('[') => host,
        _ => authority,
    };
    if host
        .chars()
        .any(|character| character.is_ascii_whitespace() || character.is_control())
    {
        return Err(syntax_error());
    }

    Ok(is_turn)
}

/// Validate the parts of `RTCConfiguration` that the specification says should
/// throw when a configuration is set.
fn validate_configuration(configuration: &RTCConfiguration) -> Fallible<()> {
    let Some(ice_servers) = configuration.iceServers.as_ref() else {
        return Ok(());
    };

    for server in ice_servers {
        let urls: Vec<String> = match &server.urls {
            StringOrStringSequence::String(url) => vec![url.to_string()],
            StringOrStringSequence::StringSequence(urls) => {
                urls.iter().map(|url| url.to_string()).collect()
            },
        };
        if urls.is_empty() {
            return Err(Error::Syntax(Some(String::from(
                "an ICE server must have at least one URL",
            ))));
        }

        let mut uses_turn = false;
        for url in urls {
            uses_turn |= validate_ice_server_uri(&url)?;
        }

        if uses_turn {
            let username = server.username.as_ref();
            let credential = server.credential.as_ref();
            let (Some(username), Some(credential)) = (username, credential) else {
                return Err(Error::InvalidAccess(Some(String::from(
                    "TURN servers require both a username and a credential",
                ))));
            };
            if credential.is_empty() {
                return Err(Error::InvalidAccess(Some(String::from(
                    "TURN servers require a non-empty credential",
                ))));
            }
            if username.to_string().len() > 509 {
                return Err(Error::InvalidAccess(Some(String::from(
                    "the TURN username is longer than 509 characters",
                ))));
            }
        }
    }

    Ok(())
}

/// Return the number of media descriptions (`m=` lines) in `sdp`.
fn sdp_m_line_count(sdp: &str) -> u32 {
    sdp.lines().filter(|line| line.starts_with("m=")).count() as u32
}

/// The `a=ice-ufrag` value of the media section at `index`, if present.
fn sdp_ice_ufrag(sdp: &str, index: usize) -> Option<String> {
    let mut current: Option<usize> = None;
    for line in sdp.lines() {
        if line.starts_with("m=") {
            match current {
                None => current = Some(0),
                Some(i) => current = Some(i + 1),
            }
            if current == Some(index) {
                continue;
            }
        }
        if current == Some(index) {
            if let Some(ufrag) = line.trim().strip_prefix("a=ice-ufrag:") {
                return Some(ufrag.trim().to_owned());
            }
        }
    }
    None
}

/// Insert `line` at the end of each media section in `sections`.
fn insert_sdp_line(sdp: &str, line: &str, sections: &[u32]) -> String {
    let separator = if sdp.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = Vec::new();
    let mut current: Option<u32> = None;
    let mut pending: Option<String> = None;
    for raw in sdp.lines() {
        if raw.starts_with("m=") {
            if let Some(section) = current {
                if sections.contains(&section) {
                    if let Some(l) = pending.take() {
                        out.push(l);
                    }
                }
            }
            current = Some(current.map_or(0, |i| i + 1));
            pending = Some(line.to_owned());
        }
        out.push(raw.to_owned());
    }
    if let Some(section) = current {
        if sections.contains(&section) {
            if let Some(l) = pending.take() {
                out.push(l);
            }
        }
    }
    let mut joined = out.join(separator);
    if sdp.ends_with('\n') {
        joined.push_str(separator);
    }
    joined
}

/// Return the `a=mid` value of every media section, skipping data-channel
/// sections because they do not correspond to transceivers.
fn sdp_media_mids(sdp: &str) -> Vec<Option<String>> {
    let mut mids = Vec::new();
    let mut current = None;
    for line in sdp.lines() {
        if let Some(section) = line.strip_prefix("m=") {
            if let Some(mid) = current.take() {
                mids.push(mid);
            }
            current = (!section.starts_with("application")).then_some(None);
        } else if let Some(mid) = current.as_mut() {
            if let Some(value) = line.strip_prefix("a=mid:") {
                *mid = Some(value.trim().to_owned());
            }
        }
    }
    if let Some(mid) = current {
        mids.push(mid);
    }
    mids
}

/// Return the `a=sendrecv`/`a=sendonly`/`a=recvonly`/`a=inactive` direction of
/// every media section, skipping data-channel sections. A rejected media
/// section (port 0) is inactive and a section without a direction attribute
/// defaults to sendrecv.
fn sdp_media_directions(sdp: &str) -> Vec<Option<RTCRtpTransceiverDirection>> {
    let mut directions = Vec::new();
    let mut current: Option<(bool, Option<RTCRtpTransceiverDirection>)> = None;
    for line in sdp.lines() {
        if let Some(section) = line.strip_prefix("m=") {
            if let Some((rejected, direction)) = current.take() {
                directions.push(finish_media_direction(rejected, direction));
            }
            if section.starts_with("application") {
                continue;
            }
            let rejected = section.split_whitespace().nth(1) == Some("0");
            current = Some((rejected, None));
            continue;
        }
        let Some((_, direction)) = current.as_mut() else {
            continue;
        };
        let parsed = match line.trim() {
            "a=sendrecv" => Some(RTCRtpTransceiverDirection::Sendrecv),
            "a=sendonly" => Some(RTCRtpTransceiverDirection::Sendonly),
            "a=recvonly" => Some(RTCRtpTransceiverDirection::Recvonly),
            "a=inactive" => Some(RTCRtpTransceiverDirection::Inactive),
            _ => None,
        };
        if let Some(parsed) = parsed {
            *direction = Some(parsed);
        }
    }
    if let Some((rejected, direction)) = current {
        directions.push(finish_media_direction(rejected, direction));
    }
    directions
}

fn finish_media_direction(
    rejected: bool,
    direction: Option<RTCRtpTransceiverDirection>,
) -> Option<RTCRtpTransceiverDirection> {
    if rejected {
        Some(RTCRtpTransceiverDirection::Inactive)
    } else {
        Some(direction.unwrap_or(RTCRtpTransceiverDirection::Sendrecv))
    }
}

/// Reverse a direction to represent the other peer's point of view.
fn reverse_direction(direction: RTCRtpTransceiverDirection) -> RTCRtpTransceiverDirection {
    match direction {
        RTCRtpTransceiverDirection::Sendrecv => RTCRtpTransceiverDirection::Sendrecv,
        RTCRtpTransceiverDirection::Sendonly => RTCRtpTransceiverDirection::Recvonly,
        RTCRtpTransceiverDirection::Recvonly => RTCRtpTransceiverDirection::Sendonly,
        RTCRtpTransceiverDirection::Inactive => RTCRtpTransceiverDirection::Inactive,
        RTCRtpTransceiverDirection::Stopped => RTCRtpTransceiverDirection::Stopped,
    }
}

/// Resolve an `sdpMid` to the m-line index the backend expects. Browsers
/// usually signal both values, but `sdpMid`-only candidates are valid too.
fn sdp_m_line_index_for_mid(sdp: &str, mid: &str) -> Option<u32> {
    let mid_line = format!("a=mid:{mid}");
    let mut current_m_line = None;
    let mut next_m_line_index = 0;
    for line in sdp.lines() {
        if line.starts_with("m=") {
            current_m_line = Some(next_m_line_index);
            next_m_line_index += 1;
        } else if line == mid_line {
            return current_m_line;
        }
    }
    None
}

/// Derive `connectionState` from the states the backend reports, as required by
/// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-connectionstate>.
fn derive_connection_state(
    signaling_state: RTCSignalingState,
    ice_connection_state: RTCIceConnectionState,
) -> RTCPeerConnectionState {
    if signaling_state == RTCSignalingState::Closed ||
        ice_connection_state == RTCIceConnectionState::Closed
    {
        return RTCPeerConnectionState::Closed;
    }
    match ice_connection_state {
        RTCIceConnectionState::New => RTCPeerConnectionState::New,
        RTCIceConnectionState::Checking => RTCPeerConnectionState::Connecting,
        RTCIceConnectionState::Connected | RTCIceConnectionState::Completed => {
            RTCPeerConnectionState::Connected
        },
        RTCIceConnectionState::Disconnected => RTCPeerConnectionState::Disconnected,
        RTCIceConnectionState::Failed => RTCPeerConnectionState::Failed,
        RTCIceConnectionState::Closed => RTCPeerConnectionState::Closed,
    }
}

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
    configuration: DomRefCell<StoredConfiguration>,
    can_trickle_ice_candidates: Cell<Option<bool>>,
    pending_restart: Cell<bool>,
    restart_staged: Cell<bool>,
    remote_description_pending: Cell<bool>,
    pending_ice_candidates: DomRefCell<Vec<PendingIceCandidate>>,
    ice_transport: MutNullableDom<RTCIceTransport>,
    dtls_transport: MutNullableDom<RTCDtlsTransport>,
    sctp_transport: MutNullableDom<RTCSctpTransport>,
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

    fn on_ice_candidate_error(
        &self,
        _: &WebRtcController,
        address: String,
        port: u16,
        url: String,
        error_code: u16,
        error_text: String,
    ) {
        let this = self.trusted.clone();
        self.task_source
            .queue(task!(on_ice_candidate_error: move |cx| {
                let this = this.root();
                if this.closed.get() {
                    return;
                }
                let event = RTCIceCandidateErrorEvent::new(
                    cx,
                    this.global().as_window(),
                    Atom::from("icecandidateerror"),
                    Some(address.into()),
                    port,
                    Some(url.into()),
                    error_code as i32,
                    Some(error_text.into()),
                );
                event.upcast::<Event>().fire(cx, this.upcast());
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
            configuration: DomRefCell::new(StoredConfiguration::from_webidl(
                &RTCConfiguration::empty(),
            )),
            can_trickle_ice_candidates: Cell::new(None),
            pending_restart: Cell::new(false),
            restart_staged: Cell::new(false),
            remote_description_pending: Cell::new(false),
            pending_ice_candidates: DomRefCell::new(vec![]),
            ice_transport: Default::default(),
            dtls_transport: Default::default(),
            sctp_transport: Default::default(),
        }
    }

    fn new(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        config: &RTCConfiguration,
    ) -> Fallible<DomRoot<RTCPeerConnection>> {
        validate_configuration(config)?;

        let this = reflect_weak_referenceable_dom_object_with_proto(
            cx,
            Rc::new(RTCPeerConnection::new_inherited()),
            window,
            proto,
        );
        let ice_transport = RTCIceTransport::new(cx, window, None);
        let dtls_transport = RTCDtlsTransport::new(cx, window, None, &ice_transport);
        let sctp_transport = RTCSctpTransport::new(cx, window, None);
        this.ice_transport.set(Some(&ice_transport));
        this.dtls_transport.set(Some(&dtls_transport));
        this.sctp_transport.set(Some(&sctp_transport));
        *this.configuration.borrow_mut() = StoredConfiguration::from_webidl(config);
        let signaller = this.make_signaller();
        *this.controller.safe_borrow_mut(cx) = Some(ServoMedia::get().create_webrtc(signaller));
        this.configure_backend(config);
        Ok(this)
    }

    /// Apply the parts of a configuration that the backend supports.
    fn configure_backend(&self, configuration: &RTCConfiguration) {
        let Some(server) = configuration
            .iceServers
            .as_ref()
            .and_then(|servers| servers.first())
        else {
            return;
        };
        let server = match server.urls {
            StringOrStringSequence::String(ref url) => Some(url.clone()),
            StringOrStringSequence::StringSequence(ref urls) => urls.first().cloned(),
        };
        let Some(server) = server else {
            return;
        };
        let policy = match configuration.bundlePolicy {
            RTCBundlePolicy::Balanced => BundlePolicy::Balanced,
            RTCBundlePolicy::Max_compat => BundlePolicy::MaxCompat,
            RTCBundlePolicy::Max_bundle => BundlePolicy::MaxBundle,
        };
        if let Some(controller) = self.controller.borrow().as_ref() {
            controller.configure(String::from(server), policy);
        }
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-connectionstate>
    fn connection_state(&self) -> RTCPeerConnectionState {
        derive_connection_state(self.signaling_state.get(), self.ice_connection_state.get())
    }

    /// Keep the transport objects' states in step with the connection,
    /// ICE and gathering states.
    fn sync_transport_states(&self, cx: &mut JSContext) {
        if let Some(ice) = self.ice_transport.get() {
            ice.set_state(
                cx,
                match self.ice_connection_state.get() {
                    RTCIceConnectionState::New => RTCIceTransportState::New,
                    RTCIceConnectionState::Checking => RTCIceTransportState::Checking,
                    RTCIceConnectionState::Connected => RTCIceTransportState::Connected,
                    RTCIceConnectionState::Completed => RTCIceTransportState::Completed,
                    RTCIceConnectionState::Disconnected => RTCIceTransportState::Disconnected,
                    RTCIceConnectionState::Failed => RTCIceTransportState::Failed,
                    RTCIceConnectionState::Closed => RTCIceTransportState::Closed,
                },
            );
            ice.set_gathering_state(cx, self.gathering_state.get());
        }
        let derived = self.connection_state();
        if let Some(dtls) = self.dtls_transport.get() {
            dtls.set_state(
                cx,
                match derived {
                    RTCPeerConnectionState::New => RTCDtlsTransportState::New,
                    RTCPeerConnectionState::Connecting => RTCDtlsTransportState::Connecting,
                    RTCPeerConnectionState::Connected => RTCDtlsTransportState::Connected,
                    RTCPeerConnectionState::Disconnected => RTCDtlsTransportState::Connecting,
                    RTCPeerConnectionState::Failed => RTCDtlsTransportState::Failed,
                    RTCPeerConnectionState::Closed => RTCDtlsTransportState::Closed,
                },
            );
        }
        if let Some(sctp) = self.sctp_transport.get() {
            sctp.set_state(
                cx,
                match derived {
                    RTCPeerConnectionState::New => RTCSctpTransportState::New,
                    RTCPeerConnectionState::Connecting => RTCSctpTransportState::Connecting,
                    RTCPeerConnectionState::Connected => RTCSctpTransportState::Connected,
                    RTCPeerConnectionState::Disconnected => RTCSctpTransportState::Connecting,
                    RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed => {
                        RTCSctpTransportState::Closed
                    },
                },
            );
        }
    }

    /// Fire a `connectionstatechange` event if the derived state changed.
    fn update_connection_state(&self, cx: &mut JSContext, previous: RTCPeerConnectionState) {
        self.sync_transport_states(cx);
        if self.connection_state() == previous {
            return;
        }
        let event = Event::new(
            cx,
            &self.global(),
            Atom::from("connectionstatechange"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
    }

    /// Queue a `negotiationneeded` event, for script-side changes the
    /// backend does not observe (e.g. sender.setStreams()).
    pub(crate) fn queue_negotiation_needed(&self) {
        if self.closed.get() || self.signaling_state.get() != RTCSignalingState::Stable {
            return;
        }
        let this = Trusted::new(self);
        let task_source = self
            .global()
            .task_manager()
            .networking_task_source()
            .to_sendable();
        task_source.queue(task!(negotiation_needed_script: move |cx| {
            let this = this.root();
            this.on_negotiation_needed(cx);
        }));
    }

    pub(crate) fn dtls_transport(&self) -> Option<DomRoot<RTCDtlsTransport>> {
        self.dtls_transport.get()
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
            let receives = state.remote_sending &&
                (side == DescriptionType::Remote ||
                    matches!(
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
        if let Some(ice) = self.ice_transport.get() {
            ice.set_gathering_state(cx, state);
        }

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
        let previous_connection_state = self.connection_state();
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
        self.update_connection_state(cx, previous_connection_state);
    }

    fn update_signaling_state(&self, cx: &mut JSContext, state: SignalingState) {
        if self.closed.get() {
            return;
        }

        let state: RTCSignalingState = state.convert();

        if state == self.signaling_state.get() {
            return;
        }

        let previous_connection_state = self.connection_state();
        self.signaling_state.set(state);

        let event = Event::new(
            cx,
            &self.global(),
            atom!("signalingstatechange"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
        self.update_connection_state(cx, previous_connection_state);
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
        if side == DescriptionType::Remote ||
            matches!(description.type_, SdpType::Answer | SdpType::Rollback)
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
            // A rollback restores a staged restart to pending.
            if self.restart_staged.get() {
                self.restart_staged.set(false);
                self.pending_restart.set(true);
            }
            self.update_transceivers(cx, side, description.type_);
            self.update_signaling_state(cx, SignalingState::Stable);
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
            // A completed negotiation resolves a staged restart,
            // whichever side applied the answer (perfect negotiation
            // applies answers locally).
            self.restart_staged.set(false);
        } else {
            pending.set(Some(&desc));
            if side == DescriptionType::Local &&
                kind == SdpType::Offer &&
                self.pending_restart.get()
            {
                self.restart_staged.set(true);
                self.pending_restart.set(false);
            }
        }
        self.update_transceivers(cx, side, kind);
        // Update the signaling state synchronously with the applied
        // description; the backend's async update will then be a no-op.
        self.update_signaling_state(
            cx,
            match (side, kind) {
                (DescriptionType::Local, SdpType::Offer) => SignalingState::HaveLocalOffer,
                (DescriptionType::Local, SdpType::Pranswer) => SignalingState::HaveLocalPranswer,
                (DescriptionType::Remote, SdpType::Offer) => SignalingState::HaveRemoteOffer,
                (DescriptionType::Remote, SdpType::Pranswer) => SignalingState::HaveRemotePranswer,
                _ => SignalingState::Stable,
            },
        );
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
        RTCPeerConnection::new(cx, window, proto, config)
    }

    // https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-icecandidate
    event_handler!(icecandidate, GetOnicecandidate, SetOnicecandidate);

    event_handler!(
        icecandidateerror,
        GetOnicecandidateerror,
        SetOnicecandidateerror
    );

    event_handler!(
        connectionstatechange,
        GetOnconnectionstatechange,
        SetOnconnectionstatechange
    );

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

        // Candidates can be trickled by the peer before our
        // `setRemoteDescription()` task runs, even though the call was
        // already made. Queue those and apply them once the remote
        // description lands (in the SRD task) instead of rejecting.
        if self.remote_description_pending.get() &&
            !self.closed.get() &&
            self.pending_remote_description.get().is_none() &&
            self.current_remote_description.get().is_none()
        {
            self.pending_ice_candidates
                .borrow_mut()
                .push(PendingIceCandidate {
                    candidate: candidate.candidate.clone(),
                    sdp_mid: candidate.sdpMid.clone(),
                    sdp_mline_index: candidate.sdpMLineIndex,
                    username_fragment: candidate.usernameFragment.clone(),
                });
            p.resolve_native(current_realm, &());
            return p;
        }

        // A remote description is required to interpret a candidate, and a
        // closed connection cannot accept more candidates.
        let remote_description = self
            .pending_remote_description
            .get()
            .or_else(|| self.current_remote_description.get())
            .filter(|_| !self.closed.get());
        let Some(remote_description) = remote_description else {
            p.reject_error(
                current_realm,
                Error::InvalidState(Some(String::from(
                    "a remote description is required to add an ICE candidate",
                ))),
            );
            return p;
        };

        // An empty candidate string signals end-of-candidates and may omit
        // both `sdpMid` and `sdpMLineIndex`.
        let has_candidate = !candidate.candidate.is_empty();
        if has_candidate && candidate.sdpMid.is_none() && candidate.sdpMLineIndex.is_none() {
            p.reject_error(
                current_realm,
                Error::Type(c"one of sdpMid and sdpMLineIndex must be set".to_owned()),
            );
            return p;
        }

        // GStreamer's add-ice-candidate takes an m-line index, so map `sdpMid`
        // to one using the SDP of the remote description.
        let sdp = remote_description.Sdp().to_string();

        if has_candidate && !candidate.candidate.to_string().starts_with("candidate:") {
            p.reject_error(
                current_realm,
                Error::Operation(Some(String::from("candidate string could not be parsed"))),
            );
            return p;
        }

        let section_count = sdp_m_line_count(&sdp);
        let specific_index = match (candidate.sdpMid.as_ref(), candidate.sdpMLineIndex) {
            (Some(mid), _) => match sdp_m_line_index_for_mid(&sdp, &mid.to_string()) {
                Some(mid_index) => Some(mid_index),
                None => {
                    p.reject_error(
                        current_realm,
                        Error::Operation(Some(String::from(
                            "sdpMid does not match any media description",
                        ))),
                    );
                    return p;
                },
            },
            (None, Some(index)) => Some(index as u32),
            (None, None) => None,
        };

        if let Some(index) = specific_index {
            if index >= section_count {
                p.reject_error(
                    current_realm,
                    Error::Operation(Some(String::from(
                        "sdpMLineIndex is out of range for the remote description",
                    ))),
                );
                return p;
            }
        }

        let ufrag = candidate
            .usernameFragment
            .as_ref()
            .map(|u| u.to_string())
            // Null/absent values surface as "" or "null" through the
            // non-nullable DOMString conversion.
            .filter(|u| !u.is_empty() && u != "null");
        let targets: Vec<u32> = match specific_index {
            Some(index) => {
                if let Some(ufrag) = &ufrag {
                    if sdp_ice_ufrag(&sdp, index as usize).as_deref() != Some(ufrag.as_str()) {
                        p.reject_error(
                            current_realm,
                            Error::Operation(Some(String::from(
                                "usernameFragment does not match the media description",
                            ))),
                        );
                        return p;
                    }
                }
                vec![index]
            },
            None => match &ufrag {
                Some(ufrag) => {
                    let matching: Vec<u32> = (0..section_count)
                        .filter(|&i| {
                            sdp_ice_ufrag(&sdp, i as usize).as_deref() == Some(ufrag.as_str())
                        })
                        .collect();
                    if matching.is_empty() {
                        p.reject_error(
                            current_realm,
                            Error::Operation(Some(String::from(
                                "usernameFragment does not match any media description",
                            ))),
                        );
                        return p;
                    }
                    matching
                },
                None => (0..section_count).collect(),
            },
        };

        // Reflect the candidate in the stored remote description, as
        // observable through `remoteDescription.sdp`.
        let candidate_line = if has_candidate {
            format!("a={}", candidate.candidate)
        } else {
            "a=end-of-candidates".to_owned()
        };
        let new_sdp = insert_sdp_line(&sdp, &candidate_line, &targets);
        let new_desc = RTCSessionDescription::new(
            current_realm,
            self.global().as_window(),
            None,
            remote_description.Type(),
            DOMString::from(new_sdp),
        );
        if self
            .pending_remote_description
            .get()
            .is_some_and(|d| d.Sdp().to_string() == sdp)
        {
            self.pending_remote_description.set(Some(&new_desc));
        }
        if self
            .current_remote_description
            .get()
            .is_some_and(|d| d.Sdp().to_string() == sdp)
        {
            self.current_remote_description.set(Some(&new_desc));
        }

        // XXXManishearth this should be enqueued
        // https://w3c.github.io/webrtc-pc/#enqueue-an-operation

        let controller = self.controller.borrow().clone();
        if let Some(controller) = controller {
            for index in &targets {
                controller.add_ice_candidate(IceCandidate {
                    sdp_mline_index: *index,
                    candidate: candidate.candidate.to_string(),
                });
            }
        }

        // XXXManishearth add_ice_candidate should have a callback
        p.resolve_native(current_realm, &());
        p
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-createoffer>
    fn CreateOffer(
        &self,
        current_realm: &mut CurrentRealm,
        options: &RTCOfferOptions,
    ) -> RootedPromise {
        let p = Promise::new_in_realm(current_realm);
        if self.closed.get() {
            p.reject_error(current_realm, Error::InvalidState(None));
            return p;
        }
        if options.iceRestart {
            self.pending_restart.set(true);
            if let Some(controller) = self.controller.borrow().as_ref() {
                controller.restart_ice();
            }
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
                RTCSignalingState::Stable |
                RTCSignalingState::Have_local_offer |
                RTCSignalingState::Have_remote_pranswer => RTCSdpType::Offer,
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
            // A reused offer predates any pending ICE restart, so it
            // must not be applied as-is; create a fresh one instead.
            if let Some(sdp) = previously_generated &&
                !(desc.type_ == SdpType::Offer &&
                    (self.pending_restart.get() || self.restart_staged.get()))
            {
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
        self.remote_description_pending.set(true);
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
                        this.can_trickle_ice_candidates.set(Some(desc.sdp.lines().any(|line| {
                            line.starts_with("a=ice-options:") && line.contains("trickle")
                        })));
                        this.update_description(current_realm, DescriptionType::Remote, desc);
                        this.remote_description_pending.set(false);
                        // Apply ICE candidates that arrived while this SRD
                        // was in flight.
                        let queued: Vec<PendingIceCandidate> =
                            this.pending_ice_candidates.borrow_mut().drain(..).collect();
                        for queued_candidate in queued {
                            let init = RTCIceCandidateInit {
                                candidate: queued_candidate.candidate,
                                sdpMid: queued_candidate.sdp_mid,
                                sdpMLineIndex: queued_candidate.sdp_mline_index,
                                usernameFragment: queued_candidate.username_fragment,
                            };
                            let mut realm = CurrentRealm::assert(current_realm);
                            let _ = RTCPeerConnectionMethods::AddIceCandidate(
                                &*this,
                                &mut realm,
                                &init,
                            );
                        }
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

    /// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-connectionstate>
    fn ConnectionState(&self) -> RTCPeerConnectionState {
        self.connection_state()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-cantrickleicecandidates>
    fn GetCanTrickleIceCandidates(&self) -> Option<bool> {
        self.can_trickle_ice_candidates.get()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-getdefaulticeservers>
    fn GetDefaultIceServers(_: &Window) -> Vec<RTCIceServer> {
        // Servo does not configure any default ICE servers.
        vec![]
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-getconfiguration>
    fn GetConfiguration(&self) -> Fallible<RTCConfiguration> {
        if self.closed.get() {
            return Err(Error::InvalidState(Some(String::from(
                "cannot get the configuration of a closed RTCPeerConnection",
            ))));
        }
        Ok(self.configuration.borrow().to_webidl())
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcpeerconnection-setconfiguration>
    fn SetConfiguration(&self, configuration: &RTCConfiguration) -> Fallible<()> {
        if self.closed.get() {
            return Err(Error::InvalidState(Some(String::from(
                "cannot configure a closed RTCPeerConnection",
            ))));
        }
        validate_configuration(configuration)?;

        let previous = self.configuration.borrow();
        if configuration.bundlePolicy != previous.bundle_policy {
            return Err(Error::InvalidModification(Some(String::from(
                "bundlePolicy cannot be changed after the RTCPeerConnection is created",
            ))));
        }
        if configuration.iceCandidatePoolSize != previous.ice_candidate_pool_size &&
            self.gathering_state.get() != RTCIceGatheringState::New
        {
            return Err(Error::InvalidModification(Some(String::from(
                "iceCandidatePoolSize cannot change after ICE gathering has started",
            ))));
        }
        drop(previous);

        *self.configuration.borrow_mut() = StoredConfiguration::from_webidl(configuration);
        self.configure_backend(configuration);
        Ok(())
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-getstats>
    fn GetStats(
        &self,
        current_realm: &mut CurrentRealm,
        selector: Option<RTCRtpSenderOrRTCRtpReceiverOrMediaStreamTrack>,
    ) -> RootedPromise {
        let p = Promise::new_in_realm(current_realm);
        // A MediaStreamTrack selector must belong to exactly one sender or
        // receiver of this connection; sender/receiver selectors gather
        // connection-wide stats (the backend does not filter by sender).
        if let Some(RTCRtpSenderOrRTCRtpReceiverOrMediaStreamTrack::MediaStreamTrack(ref track)) =
            selector
        {
            let mut matches = 0usize;
            for t in self.transceivers.borrow().iter() {
                let sender_match = t
                    .sender()
                    .track()
                    .is_some_and(|sender_track| std::ptr::eq(&*sender_track, &**track));
                let receiver_match = std::ptr::eq(&*t.receiver().track(), &**track);
                matches += sender_match as usize + receiver_match as usize;
            }
            if matches != 1 {
                p.reject_error(
                    current_realm,
                    Error::InvalidAccess(Some(String::from(
                        "the given track is not associated with exactly one sender or receiver of this RTCPeerConnection",
                    ))),
                );
                return p;
            }
        }
        let mut entries: Vec<StatsEntry> = self
            .controller
            .borrow()
            .as_ref()
            .map(|c| c.get_stats())
            .unwrap_or_default();
        // RTCStats.timestamp is a DOMHighResTimeStamp. The backend reports
        // epoch milliseconds, which cannot be mapped onto Servo's
        // performance timeline, so stamp entries with
        // `performance.timeOrigin + performance.now()` instead (stats are
        // gathered synchronously just above).
        let perf = self.global().performance(current_realm.deref_mut());
        let now = *perf.TimeOrigin() + *perf.Now();
        for entry in &mut entries {
            entry.timestamp = now;
        }
        let report = RTCStatsReport::new(current_realm.deref_mut(), &*self.global(), entries);
        p.resolve_native(current_realm, &report);
        p
    }

    /// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-restartice>
    fn RestartIce(&self) {
        if self.closed.get() {
            return;
        }
        self.pending_restart.set(true);
        if let Some(controller) = self.controller.borrow().as_ref() {
            controller.restart_ice();
        }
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
                if rid.is_empty() ||
                    rid.len() > 16 ||
                    !rid.bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')) ||
                    !rids.insert(rid.to_string())
                {
                    return Err(Error::Type(
                        c"Invalid or duplicate RTP stream identifier".to_owned(),
                    ));
                }
            }
            if kind == MediaStreamType::Video &&
                encoding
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

    /// <https://www.w3.org/TR/webrtc/#dom-rtcpeerconnection-sctp>
    fn GetSctp(&self) -> Option<DomRoot<RTCSctpTransport>> {
        self.sctp_transport.get()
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
