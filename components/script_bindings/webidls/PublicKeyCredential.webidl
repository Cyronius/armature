/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// https://w3c.github.io/webauthn/#iface-pkcredential
[SecureContext, Exposed=Window, Pref="dom_credential_management_enabled"]
interface PublicKeyCredential : Credential {
  [SameObject] readonly attribute ArrayBuffer rawId;
  [SameObject] readonly attribute AuthenticatorResponse response;
  readonly attribute DOMString? authenticatorAttachment;
  AuthenticationExtensionsClientOutputs getClientExtensionResults();
  static Promise<boolean> isUserVerifyingPlatformAuthenticatorAvailable();
};

// https://w3c.github.io/webauthn/#dictionary-makecredentialoptions
dictionary PublicKeyCredentialCreationOptions {
  required PublicKeyCredentialRpEntity rp;
  required PublicKeyCredentialUserEntity user;
  required BufferSource challenge;
  required sequence<PublicKeyCredentialParameters> pubKeyCredParams;
  unsigned long timeout;
  sequence<PublicKeyCredentialDescriptor> excludeCredentials = [];
  AuthenticatorSelectionCriteria authenticatorSelection;
  DOMString attestation = "none";
  AuthenticationExtensionsClientInputs extensions;
};

// https://w3c.github.io/webauthn/#dictionary-assertion-options
dictionary PublicKeyCredentialRequestOptions {
  required BufferSource challenge;
  unsigned long timeout;
  DOMString rpId;
  sequence<PublicKeyCredentialDescriptor> allowCredentials = [];
  DOMString userVerification = "preferred";
  AuthenticationExtensionsClientInputs extensions;
};

dictionary PublicKeyCredentialEntity {
  required DOMString name;
};

dictionary PublicKeyCredentialRpEntity : PublicKeyCredentialEntity {
  DOMString id;
};

dictionary PublicKeyCredentialUserEntity : PublicKeyCredentialEntity {
  required BufferSource id;
  required DOMString displayName;
};

dictionary PublicKeyCredentialParameters {
  required DOMString type;
  required long alg;
};

dictionary PublicKeyCredentialDescriptor {
  required DOMString type;
  required BufferSource id;
  sequence<DOMString> transports;
};

dictionary AuthenticatorSelectionCriteria {
  DOMString authenticatorAttachment;
  DOMString residentKey;
  boolean requireResidentKey = false;
  DOMString userVerification = "preferred";
};

dictionary AuthenticationExtensionsClientInputs {
  boolean credProps;
};

dictionary CredentialPropertiesOutput {
  boolean rk;
};

dictionary AuthenticationExtensionsClientOutputs {
  CredentialPropertiesOutput credProps;
};
