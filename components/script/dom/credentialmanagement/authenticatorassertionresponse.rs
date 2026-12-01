/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::typedarray::{ArrayBufferU8, HeapArrayBuffer};
use script_bindings::buffer_source::HeapBufferSource;
use script_bindings::error::Fallible;
use script_bindings::reflector::reflect_dom_object;
use script_bindings::trace::RootedTraceableBox;

use crate::dom::bindings::codegen::Bindings::AuthenticatorAssertionResponseBinding::AuthenticatorAssertionResponseMethods;
use crate::dom::bindings::codegen::DomTypeHolder::DomTypeHolder;
use crate::dom::bindings::root::DomRoot;
use crate::dom::credentialmanagement::authenticatorresponse::{
    AuthenticatorResponse, buffer_from_bytes,
};
use crate::dom::globalscope::GlobalScope;

#[dom_struct]
pub(crate) struct AuthenticatorAssertionResponse {
    response: AuthenticatorResponse,
    #[ignore_malloc_size_of = "Measured by SpiderMonkey"]
    authenticator_data: HeapBufferSource<ArrayBufferU8>,
    #[ignore_malloc_size_of = "Measured by SpiderMonkey"]
    signature: HeapBufferSource<ArrayBufferU8>,
    #[ignore_malloc_size_of = "Measured by SpiderMonkey"]
    user_handle: Option<HeapBufferSource<ArrayBufferU8>>,
}

impl AuthenticatorAssertionResponse {
    pub(super) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        client_data_json: &[u8],
        authenticator_data: &[u8],
        signature: &[u8],
        user_handle: Option<&[u8]>,
    ) -> Fallible<DomRoot<Self>> {
        let client_data_json = buffer_from_bytes(cx, client_data_json)?;
        let authenticator_data = buffer_from_bytes(cx, authenticator_data)?;
        let signature = buffer_from_bytes(cx, signature)?;
        let user_handle = user_handle
            .map(|id| buffer_from_bytes(cx, id))
            .transpose()?;
        Ok(reflect_dom_object(
            cx,
            Box::new(Self {
                response: AuthenticatorResponse::new_inherited(&client_data_json),
                authenticator_data: (*authenticator_data).clone(),
                signature: (*signature).clone(),
                user_handle: user_handle.as_deref().cloned(),
            }),
            global,
        ))
    }
}

impl AuthenticatorAssertionResponseMethods<DomTypeHolder> for AuthenticatorAssertionResponse {
    /// <https://w3c.github.io/webauthn/#dom-authenticatorassertionresponse-authenticatordata>
    fn AuthenticatorData(&self) -> RootedTraceableBox<HeapArrayBuffer> {
        self.authenticator_data
            .get_typed_array()
            .expect("authenticatorData is an ArrayBuffer")
    }

    /// <https://w3c.github.io/webauthn/#dom-authenticatorassertionresponse-signature>
    fn Signature(&self) -> RootedTraceableBox<HeapArrayBuffer> {
        self.signature
            .get_typed_array()
            .expect("signature is an ArrayBuffer")
    }

    /// <https://w3c.github.io/webauthn/#dom-authenticatorassertionresponse-userhandle>
    fn GetUserHandle(&self) -> Option<RootedTraceableBox<HeapArrayBuffer>> {
        self.user_handle.as_ref().map(|handle| {
            handle
                .get_typed_array()
                .expect("userHandle is an ArrayBuffer")
        })
    }
}
