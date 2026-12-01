/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use dom_struct::dom_struct;
use embedder_traits::WebAuthnResponse;
use js::context::JSContext;
use js::realm::CurrentRealm;
use js::typedarray::{ArrayBufferU8, HeapArrayBuffer};
use script_bindings::buffer_source::HeapBufferSource;
use script_bindings::codegen::GenericBindings::PublicKeyCredentialBinding::{
    AuthenticationExtensionsClientOutputs, CredentialPropertiesOutput,
};
use script_bindings::error::{Error, Fallible};
use script_bindings::reflector::reflect_dom_object;
use script_bindings::str::{DOMString, USVString};
use script_bindings::trace::RootedTraceableBox;

use crate::dom::bindings::codegen::Bindings::PublicKeyCredentialBinding::PublicKeyCredentialMethods;
use crate::dom::bindings::codegen::DomTypeHolder::DomTypeHolder;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::credentialmanagement::authenticatorassertionresponse::AuthenticatorAssertionResponse;
use crate::dom::credentialmanagement::authenticatorattestationresponse::AuthenticatorAttestationResponse;
use crate::dom::credentialmanagement::authenticatorresponse::{
    AuthenticatorResponse, buffer_from_bytes,
};
use crate::dom::credentialmanagement::credential::Credential;
use crate::dom::globalscope::GlobalScope;
use crate::dom::promise::{Promise, RootedPromise};
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct PublicKeyCredential {
    credential: Credential,
    #[ignore_malloc_size_of = "Measured by SpiderMonkey"]
    raw_id: HeapBufferSource<ArrayBufferU8>,
    response: Dom<AuthenticatorResponse>,
    resident_key: Option<bool>,
}

impl PublicKeyCredential {
    pub(super) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        client_data_json: &[u8],
        response: WebAuthnResponse,
        cred_props: bool,
    ) -> Fallible<DomRoot<Self>> {
        let (raw_id, response, resident_key) = match response {
            WebAuthnResponse::Created {
                credential_id,
                authenticator_data,
                attestation_object,
                public_key,
                public_key_algorithm,
                transports,
                discoverable,
            } => (
                credential_id,
                DomRoot::upcast(AuthenticatorAttestationResponse::new(
                    cx,
                    global,
                    client_data_json,
                    &attestation_object,
                    authenticator_data,
                    public_key,
                    public_key_algorithm,
                    transports,
                )?),
                cred_props.then_some(discoverable),
            ),
            WebAuthnResponse::Assertion {
                credential_id,
                authenticator_data,
                signature,
                user_handle,
            } => (
                credential_id,
                DomRoot::upcast(AuthenticatorAssertionResponse::new(
                    cx,
                    global,
                    client_data_json,
                    &authenticator_data,
                    &signature,
                    user_handle.as_deref(),
                )?),
                None,
            ),
            WebAuthnResponse::SetupComplete => {
                return Err(Error::NotAllowed(Some(
                    "The authenticator returned no credential.".into(),
                )));
            },
        };
        let id = USVString(URL_SAFE_NO_PAD.encode(&raw_id));
        let raw_id = buffer_from_bytes(cx, &raw_id)?;
        Ok(reflect_dom_object(
            cx,
            Box::new(Self {
                credential: Credential::new_inherited(id, "public-key".into()),
                raw_id: (*raw_id).clone(),
                response: Dom::from_ref(&response),
                resident_key,
            }),
            global,
        ))
    }
}

impl PublicKeyCredentialMethods<DomTypeHolder> for PublicKeyCredential {
    /// <https://w3c.github.io/webauthn/#dom-publickeycredential-rawid>
    fn RawId(&self) -> RootedTraceableBox<HeapArrayBuffer> {
        self.raw_id
            .get_typed_array()
            .expect("rawId is an ArrayBuffer")
    }

    /// <https://w3c.github.io/webauthn/#dom-publickeycredential-response>
    fn Response(&self) -> DomRoot<AuthenticatorResponse> {
        DomRoot::from_ref(&*self.response)
    }

    /// <https://w3c.github.io/webauthn/#dom-publickeycredential-authenticatorattachment>
    fn GetAuthenticatorAttachment(&self) -> Option<DOMString> {
        Some("platform".into())
    }

    /// <https://w3c.github.io/webauthn/#dom-publickeycredential-getclientextensionresults>
    fn GetClientExtensionResults(&self) -> AuthenticationExtensionsClientOutputs {
        AuthenticationExtensionsClientOutputs {
            credProps: self
                .resident_key
                .map(|resident_key| CredentialPropertiesOutput {
                    rk: Some(resident_key),
                }),
        }
    }

    /// <https://w3c.github.io/webauthn/#dom-publickeycredential-isuserverifyingplatformauthenticatoravailable>
    fn IsUserVerifyingPlatformAuthenticatorAvailable(
        cx: &mut CurrentRealm,
        global: &Window,
    ) -> RootedPromise {
        let promise = Promise::new_in_realm(cx);
        promise.resolve_native(cx, &super::webauthn::has_platform_authenticator(global));
        promise
    }
}
