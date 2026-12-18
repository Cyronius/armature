/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// https://www.w3.org/TR/webrtc/#rtcsctptransport-interface

[Exposed=Window, Pref="dom_webrtc_enabled"]
interface RTCSctpTransport : EventTarget {
    readonly attribute RTCSctpTransportState state;
    readonly attribute unsigned long         maxMessageSize;
    attribute EventHandler onstatechange;
};

enum RTCSctpTransportState {
    "new",
    "connecting",
    "connected",
    "closed"
};
