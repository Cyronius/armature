/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::cell::DomRefCell;
use script_bindings::reflector::{Reflector, reflect_dom_object};
use servo_media::streams::MediaStreamType;
use servo_media::webrtc::TransceiverId;

use crate::dom::bindings::codegen::Bindings::RTCRtpSenderBinding::{
    RTCRtcpParameters, RTCRtpCapabilities, RTCRtpCodec, RTCRtpHeaderExtensionCapability,
    RTCRtpParameters, RTCRtpSendParameters, RTCRtpSenderMethods,
};
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot, MutNullableDom};
use crate::dom::bindings::str::DOMString;
use crate::dom::mediastream::MediaStream;
use crate::dom::mediastreamtrack::MediaStreamTrack;
use crate::dom::rtcdtlstransport::RTCDtlsTransport;
use crate::dom::rtcpeerconnection::RTCPeerConnection;
use crate::dom::window::Window;
use crate::dom::{Promise, RootedPromise};

#[dom_struct]
pub(crate) struct RTCRtpSender {
    reflector_: Reflector,
    connection: Dom<RTCPeerConnection>,
    track: MutNullableDom<MediaStreamTrack>,
    transport: MutNullableDom<RTCDtlsTransport>,
    streams: DomRefCell<Vec<Dom<MediaStream>>>,
    id: usize,
    #[no_trace]
    kind: MediaStreamType,
}

/// The codecs the backend is known to support. `None` means that the kind
/// is not a valid media kind.
pub(crate) fn rtp_capabilities(kind: &str) -> Option<RTCRtpCapabilities> {
    let codec = |mime_type: &str, clock_rate: u32, channels| RTCRtpCodec {
        mimeType: DOMString::from(mime_type),
        clockRate: clock_rate,
        channels,
        sdpFmtpLine: None,
    };
    let codecs = match kind {
        "audio" => vec![
            codec("audio/opus", 48_000, Some(2)),
            codec("audio/PCMU", 8_000, Some(1)),
            codec("audio/PCMA", 8_000, Some(1)),
        ],
        "video" => vec![
            codec("video/VP8", 90_000, None),
            codec("video/VP9", 90_000, None),
            codec("video/H264", 90_000, None),
            codec("video/AV1", 90_000, None),
        ],
        _ => return None,
    };
    Some(RTCRtpCapabilities {
        codecs,
        headerExtensions: vec![] as Vec<RTCRtpHeaderExtensionCapability>,
    })
}

impl RTCRtpSender {
    pub(crate) fn new(
        cx: &mut JSContext,
        connection: &RTCPeerConnection,
        id: TransceiverId,
        kind: MediaStreamType,
        track: Option<&MediaStreamTrack>,
    ) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector_: Reflector::new(),
                connection: Dom::from_ref(connection),
                track: MutNullableDom::new(track),
                transport: Default::default(),
                streams: DomRefCell::new(vec![]),
                id,
                kind,
            }),
            &*connection.global(),
        )
    }

    pub(crate) fn track(&self) -> Option<DomRoot<MediaStreamTrack>> {
        self.track.get()
    }

    pub(crate) fn set_track(&self, track: Option<&MediaStreamTrack>) {
        self.track.set(track);
    }

    pub(crate) fn set_transport(&self, transport: &RTCDtlsTransport) {
        self.transport.set(Some(transport));
    }

    /// Replace the associated streams; returns whether the stream set
    /// changed (duplicates and order do not by themselves), which is what
    /// the negotiation-needed check compares against the applied SDP.
    pub(crate) fn set_streams(&self, streams: &[&MediaStream]) -> bool {
        let mut deduped: Vec<&MediaStream> = Vec::new();
        for s in streams {
            if !deduped.iter().any(|d| std::ptr::eq(*d, *s)) {
                deduped.push(s);
            }
        }
        let mut current = self.streams.borrow_mut();
        let changed = current.len() != deduped.len() ||
            deduped
                .iter()
                .any(|d| !current.iter().any(|c| std::ptr::eq(&**c, *d)));
        current.clear();
        current.extend(deduped.into_iter().map(Dom::from_ref));
        changed
    }
}

impl RTCRtpSenderMethods<crate::DomTypeHolder> for RTCRtpSender {
    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtpsender-track>
    fn GetTrack(&self) -> Option<DomRoot<MediaStreamTrack>> {
        self.track()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtpsender-transport>
    fn GetTransport(&self) -> Option<DomRoot<RTCDtlsTransport>> {
        self.transport.get()
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtpsender-getcapabilities>
    fn GetCapabilities(_: &Window, kind: DOMString) -> Option<RTCRtpCapabilities> {
        rtp_capabilities(&*kind.str())
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtpsender-setstreams>
    fn SetStreams(&self, streams: &[&MediaStream]) {
        if self.set_streams(streams) {
            self.connection.queue_negotiation_needed();
        }
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtpsender-replacetrack>
    fn ReplaceTrack(&self, cx: &mut JSContext, track: Option<&MediaStreamTrack>) -> RootedPromise {
        let promise = Promise::new(cx, &self.global());
        let result: Fallible<()> = (|| {
            if track.is_some_and(|track| track.ty() != self.kind) {
                return Err(Error::Type(
                    c"Cannot change the sender's media kind".to_owned(),
                ));
            }
            let controller = self.connection.media_controller().ok_or_else(|| {
                Error::InvalidState(Some("Peer connection is closed.".to_owned()))
            })?;
            if self.track().as_deref().map(std::ptr::from_ref) != track.map(std::ptr::from_ref) {
                controller
                    .set_transceiver_track(self.id, track.map(MediaStreamTrack::id), None, None)
                    .map_err(RTCPeerConnection::backend_operation_error)?;
                self.set_track(track);
            }
            Ok(())
        })();
        match result {
            Ok(()) => promise.resolve_native(cx, &()),
            Err(error) => promise.reject_error(cx, error),
        }
        promise
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtpsender-getparameters>
    fn GetParameters(&self) -> RTCRtpSendParameters {
        RTCRtpSendParameters {
            parent: RTCRtpParameters {
                headerExtensions: vec![],
                rtcp: RTCRtcpParameters {
                    cname: None,
                    reducedSize: None,
                },
                codecs: vec![],
            },
            transactionId: DOMString::new(),
            encodings: vec![],
        }
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtcrtpsender-setparameters>
    fn SetParameters(
        &self,
        cx: &mut JSContext,
        _parameters: &RTCRtpSendParameters,
    ) -> RootedPromise {
        Promise::new_resolved(cx, &self.global(), ())
    }
}
