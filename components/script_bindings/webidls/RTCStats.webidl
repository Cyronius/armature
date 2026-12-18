/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// https://www.w3.org/TR/webrtc-stats/#rtcstats-interface
// Note: the spec defines RTCStats as a dictionary; it is an interface
// here (only the base members are exposed) because Servo's codegen
// cannot use a dictionary as a maplike value type.

[Exposed=Window, Pref="dom_webrtc_enabled"]
interface RTCStats {
    readonly attribute DOMString             type;
    readonly attribute DOMString             id;
    readonly attribute DOMHighResTimeStamp   timestamp;
};
