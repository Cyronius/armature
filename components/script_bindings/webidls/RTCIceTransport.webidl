/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// https://www.w3.org/TR/webrtc/#rtcicetransport-interface

[Exposed=Window, Pref="dom_webrtc_enabled"]
interface RTCIceTransport : EventTarget {
    readonly attribute RTCIceTransportState state;
    readonly attribute RTCIceGatheringState gatheringState;
    attribute EventHandler onstatechange;
    attribute EventHandler ongatheringstatechange;
};

enum RTCIceTransportState {
    "new",
    "checking",
    "connected",
    "completed",
    "disconnected",
    "failed",
    "closed"
};
