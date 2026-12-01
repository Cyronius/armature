/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::typedarray::{ArrayBufferU8, HeapArrayBuffer};
use script_bindings::buffer_source::HeapBufferSource;
use script_bindings::error::{Error, Fallible};
use script_bindings::reflector::Reflector;
use script_bindings::trace::RootedTraceableBox;

use crate::dom::bindings::codegen::Bindings::AuthenticatorResponseBinding::AuthenticatorResponseMethods;
use crate::dom::bindings::codegen::DomTypeHolder::DomTypeHolder;

#[dom_struct]
pub(crate) struct AuthenticatorResponse {
    reflector_: Reflector,
    #[ignore_malloc_size_of = "Measured by SpiderMonkey"]
    client_data_json: HeapBufferSource<ArrayBufferU8>,
}

pub(super) fn buffer_from_bytes(
    cx: &mut JSContext,
    bytes: &[u8],
) -> Fallible<RootedTraceableBox<HeapBufferSource<ArrayBufferU8>>> {
    let buffer = RootedTraceableBox::new(HeapBufferSource::default());
    buffer.set_data(cx, bytes).map_err(|_| Error::JSFailed)?;
    Ok(buffer)
}

impl AuthenticatorResponse {
    pub(super) fn new_inherited(client_data_json: &HeapBufferSource<ArrayBufferU8>) -> Self {
        Self {
            reflector_: Reflector::new(),
            client_data_json: client_data_json.clone(),
        }
    }
}

impl AuthenticatorResponseMethods<DomTypeHolder> for AuthenticatorResponse {
    /// <https://w3c.github.io/webauthn/#dom-authenticatorresponse-clientdatajson>
    fn ClientDataJSON(&self) -> RootedTraceableBox<HeapArrayBuffer> {
        self.client_data_json
            .get_typed_array()
            .expect("clientDataJSON is an ArrayBuffer")
    }
}
