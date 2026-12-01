/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use serde::{Deserialize, Serialize};

/// An operation requested of the embedder's Web Authentication authenticator.
#[derive(Debug, Deserialize, Serialize)]
pub enum WebAuthnRequest {
    /// A site has asked the user to create or use a public-key credential.
    Credential {
        /// The serialized site origin for the browser's trusted prompt.
        origin: String,
        /// The relying party identifier validated against the caller's origin.
        rp_id: String,
        /// SHA-256 of the serialized client data supplied to the relying party.
        client_data_hash: [u8; 32],
        /// The time the user may take to authorize this operation.
        timeout_ms: u32,
        /// Parameters specific to registration or authentication.
        operation: WebAuthnOperation,
    },
    /// The user opened passkey setup from the browser's Security settings.
    Setup,
}

/// Parameters passed to the authenticator after Web Authentication client validation.
#[derive(Debug, Deserialize, Serialize)]
pub enum WebAuthnOperation {
    Create {
        /// The site's opaque identifier for this account.
        user_handle: Vec<u8>,
        /// The account name the site provided for display to the user.
        user_name: String,
        /// The acceptable COSE signing algorithms, in the site's preference order.
        algorithms: Vec<i32>,
        /// Credentials that must prevent a duplicate registration.
        exclude_credentials: Vec<Vec<u8>>,
        /// Whether the new credential should be discoverable without an allow list.
        discoverable: bool,
        /// Whether the credential must be discoverable.
        require_discoverable: bool,
        /// Whether the authenticator must verify the user's identity.
        require_user_verification: bool,
    },
    Get {
        /// Acceptable credential IDs. An empty list allows discoverable credentials.
        allow_credentials: Vec<Vec<u8>>,
        /// Whether the authenticator must verify the user's identity.
        require_user_verification: bool,
    },
}

/// The result of an operation on the embedder's authenticator.
#[derive(Debug, Deserialize, Serialize)]
pub enum WebAuthnResponse {
    Created {
        /// The credential identifier supplied by the authenticator.
        credential_id: Vec<u8>,
        /// The encoded authenticator data from the registration.
        authenticator_data: Vec<u8>,
        /// The encoded attestation object.
        attestation_object: Vec<u8>,
        /// The DER-encoded SubjectPublicKeyInfo, when available.
        public_key: Option<Vec<u8>>,
        /// The COSE algorithm identifier of the credential key.
        public_key_algorithm: i32,
        /// The authenticator transports that can be used with this credential.
        transports: Vec<String>,
        /// Whether this credential is discoverable without an allow list.
        discoverable: bool,
    },
    Assertion {
        /// The credential identifier supplied by the authenticator.
        credential_id: Vec<u8>,
        /// The authenticator data covered by the assertion signature.
        authenticator_data: Vec<u8>,
        /// The signature supplied by the authenticator.
        signature: Vec<u8>,
        /// The site's account identifier, when returned by the authenticator.
        user_handle: Option<Vec<u8>>,
    },
    /// The browser's setup dialog finished successfully.
    SetupComplete,
}

/// Errors that the authenticator may disclose to the requesting document.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum WebAuthnError {
    /// The operation was declined, timed out, or could not be completed.
    NotAllowed,
    /// A matching credential already exists.
    InvalidState,
    /// The selected authenticator cannot satisfy the operation's options.
    NotSupported,
}
