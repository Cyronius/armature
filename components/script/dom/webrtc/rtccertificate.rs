/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use script_bindings::reflector::Reflector;

use crate::dom::bindings::codegen::Bindings::RTCCertificateBinding::{
    RTCCertificateMethods, RTCDtlsFingerprint,
};

/// A certificate that would be used to authenticate a DTLS connection. The
/// GStreamer backend does not expose DTLS certificates, so no `RTCCertificate`
/// can be created and the values reported here are always empty.
#[dom_struct]
pub(crate) struct RTCCertificate {
    reflector_: Reflector,
}

impl RTCCertificateMethods<crate::DomTypeHolder> for RTCCertificate {
    /// <https://w3c.github.io/webrtc-pc/#dom-rtccertificate-expires>
    fn Expires(&self) -> u64 {
        0
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtccertificate-getfingerprints>
    fn GetFingerprints(&self) -> Vec<RTCDtlsFingerprint> {
        vec![]
    }
}
