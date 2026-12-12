/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// https://w3c.github.io/webrtc-pc/#rtcicecandidateerror-interface

[Exposed=Window, Pref="dom_webrtc_enabled"]
interface RTCIceCandidateErrorEvent : Event {
    [Throws] constructor(DOMString type, optional RTCIceCandidateErrorEventInit eventInitDict = {});
    readonly attribute DOMString?       address;
    readonly attribute unsigned short   port;
    readonly attribute DOMString?       url;
    readonly attribute long             errorCode;
    readonly attribute DOMString?       errorText;
};

dictionary RTCIceCandidateErrorEventInit : EventInit {
    DOMString?       address;
    unsigned short   port = 0;
    DOMString?       url;
    long             errorCode = 0;
    DOMString?       errorText;
};
