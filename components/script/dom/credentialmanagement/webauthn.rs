/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use embedder_traits::{WebAuthnError, WebAuthnOperation, WebAuthnRequest, WebAuthnResponse};
use js::context::JSContext;
use net_traits::pub_domains::is_reg_domain;
use script_bindings::buffer_source::get_buffer_source_copy;
use script_bindings::codegen::GenericBindings::PublicKeyCredentialBinding::{
    PublicKeyCredentialCreationOptions, PublicKeyCredentialDescriptor,
    PublicKeyCredentialRequestOptions,
};
use script_bindings::error::{Error, Fallible};
use script_bindings::str::DOMString;
use script_bindings::trace::RootedTraceableBox;
use serde::Serialize;
use servo_url::Host;
use sha2::{Digest, Sha256};

use crate::dom::credentialmanagement::publickeycredential::PublicKeyCredential;
use crate::dom::document::Document;
use crate::dom::promise::RootedPromise;
use crate::dom::window::Window;

const DEFAULT_TIMEOUT_MS: u32 = 120_000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClientData<'a> {
    #[serde(rename = "type")]
    ceremony: &'static str,
    challenge: String,
    origin: &'a str,
    cross_origin: bool,
}

fn not_allowed(message: &str) -> Error {
    Error::NotAllowed(Some(message.to_owned()))
}

pub(super) fn has_platform_authenticator(_window: &Window) -> bool {
    servo_config::pref!(dom_webauthn_platform_available)
}

fn relying_party_id(document: &Document, requested_id: Option<&DOMString>) -> Fallible<String> {
    let origin = document.origin();
    let Some(Host::Domain(domain)) = origin.effective_domain() else {
        return Err(Error::Security(Some(
            "WebAuthn requires a web origin with a domain name.".into(),
        )));
    };
    let Some(requested_id) = requested_id else {
        return Ok(domain);
    };
    let Ok(Host::Domain(rp_id)) = Host::parse(&requested_id.to_string()) else {
        return Err(Error::Security(Some(
            "The relying party ID is not a domain name.".into(),
        )));
    };
    if rp_id == domain ||
        (is_reg_domain(&rp_id) &&
            domain
                .strip_suffix(&rp_id)
                .is_some_and(|prefix| prefix.ends_with('.')))
    {
        Ok(rp_id)
    } else {
        Err(Error::Security(Some(
            "The relying party ID is outside the document's domain.".into(),
        )))
    }
}

fn credential_ids(
    descriptors: &[RootedTraceableBox<PublicKeyCredentialDescriptor>],
) -> Vec<Vec<u8>> {
    descriptors
        .iter()
        .filter(|descriptor| descriptor.type_.str() == "public-key")
        .map(|descriptor| get_buffer_source_copy((&descriptor.id).into()))
        .collect()
}

pub(crate) fn complete(
    cx: &mut JSContext,
    document: &Document,
    promise: &RootedPromise,
    client_data_json: &[u8],
    cred_props: bool,
    result: Result<WebAuthnResponse, WebAuthnError>,
) {
    let credential = result
        .map_err(|error| match error {
            WebAuthnError::InvalidState => Error::InvalidState(Some(
                "A passkey matching the exclusion list already exists.".into(),
            )),
            WebAuthnError::NotAllowed => {
                not_allowed("The passkey request was declined or expired.")
            },
            WebAuthnError::NotSupported => Error::NotSupported(Some(
                "The authenticator cannot satisfy the requested options.".into(),
            )),
        })
        .and_then(|response| {
            PublicKeyCredential::new(
                cx,
                document.window().as_global_scope(),
                client_data_json,
                response,
                cred_props,
            )
        });
    match credential {
        Ok(credential) => promise.resolve_native(cx, &credential),
        Err(error) => promise.reject_error(cx, error),
    }
}

pub(super) fn create(
    document: &Document,
    options: &PublicKeyCredentialCreationOptions,
) -> Fallible<(WebAuthnRequest, Vec<u8>, bool)> {
    let user_handle = get_buffer_source_copy((&options.user.id).into());
    if !(1..=64).contains(&user_handle.len()) {
        return Err(Error::Type(
            c"A WebAuthn user ID must contain between 1 and 64 bytes.".to_owned(),
        ));
    }
    let selection = options.authenticatorSelection.as_ref();
    if selection
        .and_then(|value| value.authenticatorAttachment.as_ref())
        .is_some_and(|value| value.str() == "cross-platform")
    {
        return Err(not_allowed(
            "No roaming WebAuthn authenticator is available.",
        ));
    }
    let require_discoverable = selection.is_some_and(|selection| {
        match selection
            .residentKey
            .as_ref()
            .map(ToString::to_string)
            .as_deref()
        {
            Some("required") => true,
            Some("preferred" | "discouraged") => false,
            _ => selection.requireResidentKey,
        }
    });
    let discoverable = require_discoverable ||
        selection
            .and_then(|value| value.residentKey.as_ref())
            .is_some_and(|value| value.str() == "preferred");
    let mut algorithms: Vec<_> = options
        .pubKeyCredParams
        .iter()
        .filter(|parameter| parameter.type_.str() == "public-key")
        .map(|parameter| parameter.alg)
        .collect();
    if options.pubKeyCredParams.is_empty() {
        algorithms.extend([-7, -257]);
    }
    if algorithms.is_empty() {
        return Err(Error::NotSupported(Some(
            "No public-key algorithm was requested.".into(),
        )));
    }
    let operation = WebAuthnOperation::Create {
        user_handle,
        user_name: options.user.parent.name.to_string(),
        algorithms,
        exclude_credentials: credential_ids(&options.excludeCredentials),
        discoverable,
        require_discoverable,
        require_user_verification: selection
            .is_some_and(|value| value.userVerification.str() == "required"),
    };
    let request = request(
        document,
        relying_party_id(document, options.rp.id.as_ref())?,
        get_buffer_source_copy((&options.challenge).into()),
        options.timeout,
        operation,
    )?;
    Ok((
        request.0,
        request.1,
        options
            .extensions
            .as_ref()
            .and_then(|extensions| extensions.credProps)
            .unwrap_or_default(),
    ))
}

pub(super) fn get(
    document: &Document,
    options: &PublicKeyCredentialRequestOptions,
) -> Fallible<(WebAuthnRequest, Vec<u8>)> {
    let allow_credentials = credential_ids(&options.allowCredentials);
    if allow_credentials.is_empty() && !options.allowCredentials.is_empty() {
        return Err(not_allowed(
            "The request contains no supported credential IDs.",
        ));
    }
    let operation = WebAuthnOperation::Get {
        allow_credentials,
        require_user_verification: options.userVerification.str() == "required",
    };
    request(
        document,
        relying_party_id(document, options.rpId.as_ref())?,
        get_buffer_source_copy((&options.challenge).into()),
        options.timeout,
        operation,
    )
}

fn request(
    document: &Document,
    rp_id: String,
    challenge: Vec<u8>,
    timeout: Option<u32>,
    operation: WebAuthnOperation,
) -> Fallible<(WebAuthnRequest, Vec<u8>)> {
    let origin = document.origin();
    let origin = origin.immutable();
    let ancestors = document.internal_ancestor_origin_objects_list();
    let cross_origin = ancestors.as_ref().map_or_else(
        || !document.window().is_top_level(),
        |ancestors| ancestors.iter().any(|ancestor| ancestor != origin),
    );
    if cross_origin {
        return Err(not_allowed("This frame has no WebAuthn permission."));
    }
    let ceremony = match operation {
        WebAuthnOperation::Create { .. } => "webauthn.create",
        WebAuthnOperation::Get { .. } => "webauthn.get",
    };
    let origin = origin.ascii_serialization().into_owned();
    let client_data = ClientData {
        ceremony,
        challenge: URL_SAFE_NO_PAD.encode(challenge),
        origin: &origin,
        cross_origin,
    };
    let client_data_json = serde_json::to_vec(&client_data)
        .map_err(|_| not_allowed("Armature could not encode the WebAuthn client data."))?;
    let request = WebAuthnRequest::Credential {
        origin,
        rp_id,
        client_data_hash: Sha256::digest(&client_data_json).into(),
        timeout_ms: timeout.unwrap_or(DEFAULT_TIMEOUT_MS).clamp(30_000, 600_000),
        operation,
    };
    Ok((request, client_data_json))
}
