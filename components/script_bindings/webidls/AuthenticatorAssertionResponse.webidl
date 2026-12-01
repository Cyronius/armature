/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// https://w3c.github.io/webauthn/#iface-authenticatorassertionresponse
[SecureContext, Exposed=Window, Pref="dom_credential_management_enabled"]
interface AuthenticatorAssertionResponse : AuthenticatorResponse {
  [SameObject] readonly attribute ArrayBuffer authenticatorData;
  [SameObject] readonly attribute ArrayBuffer signature;
  [SameObject] readonly attribute ArrayBuffer? userHandle;
};
