/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::typedarray::{ArrayBufferU8, HeapArrayBuffer};
use script_bindings::buffer_source::HeapBufferSource;
use script_bindings::error::Fallible;
use script_bindings::reflector::reflect_dom_object;
use script_bindings::str::DOMString;
use script_bindings::trace::RootedTraceableBox;

use crate::dom::bindings::codegen::Bindings::AuthenticatorAttestationResponseBinding::AuthenticatorAttestationResponseMethods;
use crate::dom::bindings::codegen::DomTypeHolder::DomTypeHolder;
use crate::dom::bindings::root::DomRoot;
use crate::dom::credentialmanagement::authenticatorresponse::{
    AuthenticatorResponse, buffer_from_bytes,
};
use crate::dom::globalscope::GlobalScope;

#[dom_struct]
pub(crate) struct AuthenticatorAttestationResponse {
    response: AuthenticatorResponse,
    #[ignore_malloc_size_of = "Measured by SpiderMonkey"]
    attestation_object: HeapBufferSource<ArrayBufferU8>,
    authenticator_data: Vec<u8>,
    public_key: Option<Vec<u8>>,
    public_key_algorithm: i32,
    transports: Vec<String>,
}

impl AuthenticatorAttestationResponse {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        client_data_json: &[u8],
        attestation_object: &[u8],
        authenticator_data: Vec<u8>,
        public_key: Option<Vec<u8>>,
        public_key_algorithm: i32,
        transports: Vec<String>,
    ) -> Fallible<DomRoot<Self>> {
        let client_data_json = buffer_from_bytes(cx, client_data_json)?;
        let attestation_object = buffer_from_bytes(cx, attestation_object)?;
        Ok(reflect_dom_object(
            cx,
            Box::new(Self {
                response: AuthenticatorResponse::new_inherited(&client_data_json),
                attestation_object: (*attestation_object).clone(),
                authenticator_data,
                public_key,
                public_key_algorithm,
                transports,
            }),
            global,
        ))
    }
}

impl AuthenticatorAttestationResponseMethods<DomTypeHolder> for AuthenticatorAttestationResponse {
    /// <https://w3c.github.io/webauthn/#dom-authenticatorattestationresponse-attestationobject>
    fn AttestationObject(&self) -> RootedTraceableBox<HeapArrayBuffer> {
        self.attestation_object
            .get_typed_array()
            .expect("attestationObject is an ArrayBuffer")
    }

    /// <https://w3c.github.io/webauthn/#dom-authenticatorattestationresponse-getauthenticatordata>
    fn GetAuthenticatorData(
        &self,
        cx: &mut JSContext,
    ) -> Fallible<RootedTraceableBox<HeapArrayBuffer>> {
        Ok(buffer_from_bytes(cx, &self.authenticator_data)?
            .get_typed_array()
            .expect("authenticator data is an ArrayBuffer"))
    }

    /// <https://w3c.github.io/webauthn/#dom-authenticatorattestationresponse-getpublickey>
    fn GetPublicKey(
        &self,
        cx: &mut JSContext,
    ) -> Fallible<Option<RootedTraceableBox<HeapArrayBuffer>>> {
        self.public_key
            .as_ref()
            .map(|key| {
                Ok(buffer_from_bytes(cx, key)?
                    .get_typed_array()
                    .expect("public key is an ArrayBuffer"))
            })
            .transpose()
    }

    /// <https://w3c.github.io/webauthn/#dom-authenticatorattestationresponse-getpublickeyalgorithm>
    fn GetPublicKeyAlgorithm(&self) -> i32 {
        self.public_key_algorithm
    }

    /// <https://w3c.github.io/webauthn/#dom-authenticatorattestationresponse-gettransports>
    fn GetTransports(&self) -> Vec<DOMString> {
        self.transports
            .iter()
            .map(|name| name.as_str().into())
            .collect()
    }
}
