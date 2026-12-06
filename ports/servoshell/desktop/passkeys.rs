/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::elliptic_curve::Generate;
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::pkcs8::EncodePublicKey;
use serde::{Deserialize, Serialize};
use servo::{WebAuthnError, WebAuthnOperation, WebAuthnResponse};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};
use zxcvbn::Score;

const VAULT_MAGIC: &[u8; 8] = b"ARMPASS1";
const MAX_VAULT_BYTES: u64 = 8 * 1024 * 1024;
pub(super) const MIN_PASSPHRASE_SCORE: Score = Score::Two;
pub(super) const ES256: i32 = -7;
const USER_PRESENT: u8 = 0x01;
const USER_VERIFIED: u8 = 0x04;
const ATTESTED_CREDENTIAL_DATA: u8 = 0x40;

#[derive(Clone)]
pub(super) struct PasskeyStore {
    directory: PathBuf,
}

#[derive(Debug)]
pub(super) enum VaultError {
    Unavailable,
    Locked,
    AlreadyInitialized,
    WeakPassphrase,
}

#[derive(Deserialize, Serialize)]
struct StoredPasskey {
    id: [u8; 32],
    rp_id: String,
    user_handle: Vec<u8>,
    user_name: String,
    discoverable: bool,
    private_key: [u8; 32],
}

impl Drop for StoredPasskey {
    fn drop(&mut self) {
        self.private_key.zeroize();
    }
}

pub(super) struct UnlockedPasskeys {
    store: PasskeyStore,
    key: Zeroizing<[u8; 32]>,
    salt: [u8; 16],
    nonce: [u8; 24],
    credentials: Vec<StoredPasskey>,
}

impl PasskeyStore {
    pub(super) fn new(directory: &Path) -> Self {
        Self {
            directory: directory.to_path_buf(),
        }
    }

    fn path(&self) -> PathBuf {
        self.directory.join("passkeys.vault")
    }

    pub(super) fn is_initialized(&self) -> Result<bool, VaultError> {
        self.path()
            .try_exists()
            .map_err(|_| VaultError::Unavailable)
    }

    fn lock(&self) -> Result<File, VaultError> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.directory.join("passkeys.lock"))
            .map_err(|_| VaultError::Unavailable)?;
        lock.try_lock().map_err(|_| VaultError::Unavailable)?;
        Ok(lock)
    }

    pub(super) fn prepare_setup(&self, passphrase: &str) -> Result<UnlockedPasskeys, VaultError> {
        if passphrase_strength(passphrase) < MIN_PASSPHRASE_SCORE {
            return Err(VaultError::WeakPassphrase);
        }
        let salt = rand::random();
        Ok(UnlockedPasskeys {
            store: self.clone(),
            key: derive_key(passphrase, &salt)?,
            salt,
            nonce: [0; 24],
            credentials: Vec::new(),
        })
    }

    pub(super) fn unlock(&self, passphrase: &str) -> Result<UnlockedPasskeys, VaultError> {
        let mut file = File::open(self.path()).map_err(|_| VaultError::Unavailable)?;
        let (salt, nonce) = read_header(&mut file)?;
        let mut ciphertext = Vec::new();
        file.take(MAX_VAULT_BYTES + 1)
            .read_to_end(&mut ciphertext)
            .map_err(|_| VaultError::Unavailable)?;
        if ciphertext.len() as u64 > MAX_VAULT_BYTES {
            return Err(VaultError::Unavailable);
        }
        let key = derive_key(passphrase, &salt)?;
        let cipher =
            XChaCha20Poly1305::new_from_slice(key.as_ref()).map_err(|_| VaultError::Unavailable)?;
        let plaintext = Zeroizing::new(
            cipher
                .decrypt(
                    &XNonce::from(nonce),
                    Payload {
                        msg: &ciphertext,
                        aad: VAULT_MAGIC,
                    },
                )
                .map_err(|_| VaultError::Locked)?,
        );
        let credentials =
            serde_json::from_slice(&plaintext).map_err(|_| VaultError::Unavailable)?;
        Ok(UnlockedPasskeys {
            store: self.clone(),
            key,
            salt,
            nonce,
            credentials,
        })
    }
}

pub(super) fn passphrase_strength(passphrase: &str) -> Score {
    zxcvbn::zxcvbn(passphrase, &[]).score()
}

fn derive_key(passphrase: &str, salt: &[u8; 16]) -> Result<Zeroizing<[u8; 32]>, VaultError> {
    let params = Params::new(64 * 1024, 3, 1, Some(32)).map_err(|_| VaultError::Unavailable)?;
    let mut key = Zeroizing::new([0; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|_| VaultError::Unavailable)?;
    Ok(key)
}

fn read_header(file: &mut File) -> Result<([u8; 16], [u8; 24]), VaultError> {
    let mut magic = [0; 8];
    let (mut salt, mut nonce) = ([0; 16], [0; 24]);
    file.read_exact(&mut magic)
        .and_then(|_| file.read_exact(&mut salt))
        .and_then(|_| file.read_exact(&mut nonce))
        .map_err(|_| VaultError::Unavailable)?;
    if &magic != VAULT_MAGIC {
        return Err(VaultError::Unavailable);
    }
    Ok((salt, nonce))
}

impl UnlockedPasskeys {
    pub(super) fn finish_setup(&mut self) -> Result<(), VaultError> {
        let _lock = self.store.lock()?;
        if self.store.is_initialized()? {
            return Err(VaultError::AlreadyInitialized);
        }
        self.save(true)
    }

    // The caller must hold the vault lock when saving. A changed revision prevents
    // one browser process from replacing another process's newer credentials.
    fn save(&mut self, initial: bool) -> Result<(), VaultError> {
        let path = self.store.path();
        if !initial {
            let mut current = File::open(&path).map_err(|_| VaultError::Unavailable)?;
            if read_header(&mut current)? != (self.salt, self.nonce) {
                return Err(VaultError::Unavailable);
            }
        }
        let mut plaintext = Zeroizing::new(Vec::new());
        serde_json::to_writer(&mut *plaintext, &self.credentials)
            .map_err(|_| VaultError::Unavailable)?;
        let nonce: [u8; 24] = rand::random();
        let cipher = XChaCha20Poly1305::new_from_slice(self.key.as_ref())
            .map_err(|_| VaultError::Unavailable)?;
        let ciphertext = cipher
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: &plaintext,
                    aad: VAULT_MAGIC,
                },
            )
            .map_err(|_| VaultError::Unavailable)?;
        if ciphertext.len() as u64 > MAX_VAULT_BYTES {
            return Err(VaultError::Unavailable);
        }
        let mut file = tempfile::NamedTempFile::new_in(&self.store.directory)
            .map_err(|_| VaultError::Unavailable)?;
        file.write_all(VAULT_MAGIC)
            .and_then(|_| file.write_all(&self.salt))
            .and_then(|_| file.write_all(&nonce))
            .and_then(|_| file.write_all(&ciphertext))
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| VaultError::Unavailable)?;
        if initial {
            file.persist_noclobber(path)
        } else {
            file.persist(path)
        }
        .map_err(|_| VaultError::Unavailable)?;
        self.nonce = nonce;
        Ok(())
    }

    pub(super) fn create(
        &mut self,
        rp_id: &str,
        operation: &WebAuthnOperation,
    ) -> Result<WebAuthnResponse, WebAuthnError> {
        let WebAuthnOperation::Create {
            user_handle,
            user_name,
            algorithms,
            exclude_credentials,
            discoverable,
            ..
        } = operation
        else {
            return Err(WebAuthnError::NotSupported);
        };
        if !algorithms.contains(&ES256) {
            return Err(WebAuthnError::NotSupported);
        }
        if self.credentials.iter().any(|key| {
            key.rp_id == rp_id && exclude_credentials.iter().any(|id| key.id.as_slice() == id)
        }) {
            return Err(WebAuthnError::InvalidState);
        }
        let private_key = p256::SecretKey::try_generate().map_err(|_| WebAuthnError::NotAllowed)?;
        let public_key = private_key.public_key();
        let coordinates = public_key.to_sec1_point(false);
        let coordinates = coordinates
            .as_bytes()
            .strip_prefix(&[4])
            .filter(|bytes| bytes.len() == 64)
            .ok_or(WebAuthnError::NotAllowed)?;
        let id: [u8; 32] = rand::random();
        let mut authenticator_data = authenticator_data(rp_id, ATTESTED_CREDENTIAL_DATA);
        authenticator_data.extend_from_slice(&[0; 16]); // AAGUID for none attestation.
        authenticator_data.extend_from_slice(&(id.len() as u16).to_be_bytes());
        authenticator_data.extend_from_slice(&id);
        append_es256_cose_key(&mut authenticator_data, coordinates);
        let attestation_object = none_attestation(&authenticator_data);
        let public_key = public_key
            .to_public_key_der()
            .map_err(|_| WebAuthnError::NotAllowed)?
            .as_bytes()
            .to_vec();

        let _lock = self.store.lock().map_err(|_| WebAuthnError::NotAllowed)?;
        self.credentials.push(StoredPasskey {
            id,
            rp_id: rp_id.to_owned(),
            user_handle: user_handle.clone(),
            user_name: user_name.clone(),
            discoverable: *discoverable,
            private_key: private_key.to_bytes().into(),
        });
        if self.save(false).is_err() {
            self.credentials.pop();
            return Err(WebAuthnError::NotAllowed);
        }
        Ok(WebAuthnResponse::Created {
            credential_id: id.to_vec(),
            authenticator_data,
            attestation_object,
            public_key: Some(public_key),
            public_key_algorithm: ES256,
            transports: vec!["internal".to_owned()],
            discoverable: *discoverable,
        })
    }

    pub(super) fn matching_accounts(
        &self,
        rp_id: &str,
        allow_credentials: &[Vec<u8>],
    ) -> Vec<(usize, &str)> {
        self.credentials
            .iter()
            .enumerate()
            .filter(|(_, key)| {
                key.rp_id == rp_id &&
                    if allow_credentials.is_empty() {
                        key.discoverable
                    } else {
                        allow_credentials.iter().any(|id| key.id.as_slice() == id)
                    }
            })
            .map(|(index, key)| (index, key.user_name.as_str()))
            .collect()
    }

    pub(super) fn sign(
        &self,
        rp_id: &str,
        allow_credentials: &[Vec<u8>],
        account: usize,
        client_data_hash: &[u8; 32],
    ) -> Result<WebAuthnResponse, WebAuthnError> {
        if !self
            .matching_accounts(rp_id, allow_credentials)
            .iter()
            .any(|(index, _)| *index == account)
        {
            return Err(WebAuthnError::NotAllowed);
        }
        let key = &self.credentials[account];
        let signing_key =
            SigningKey::from_slice(&key.private_key).map_err(|_| WebAuthnError::NotAllowed)?;
        let authenticator_data = authenticator_data(rp_id, 0);
        let mut signed = authenticator_data.clone();
        signed.extend_from_slice(client_data_hash);
        let signature: Signature = signing_key
            .try_sign(&signed)
            .map_err(|_| WebAuthnError::NotAllowed)?;
        Ok(WebAuthnResponse::Assertion {
            credential_id: key.id.to_vec(),
            authenticator_data,
            signature: signature.to_der().as_bytes().to_vec(),
            user_handle: Some(key.user_handle.clone()),
        })
    }
}

fn authenticator_data(rp_id: &str, flags: u8) -> Vec<u8> {
    let mut data = Sha256::digest(rp_id.as_bytes()).to_vec();
    data.push(flags | USER_PRESENT | USER_VERIFIED);
    // A zero signature counter indicates that this authenticator does not implement a counter.
    data.extend_from_slice(&0u32.to_be_bytes());
    data
}

/// Canonical CBOR for {1: 2, 3: -7, -1: 1, -2: x, -3: y}, the COSE ES256 key.
fn append_es256_cose_key(data: &mut Vec<u8>, coordinates: &[u8]) {
    data.extend_from_slice(&[0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01]);
    data.extend_from_slice(&[0x21, 0x58, 32]);
    data.extend_from_slice(&coordinates[..32]);
    data.extend_from_slice(&[0x22, 0x58, 32]);
    data.extend_from_slice(&coordinates[32..]);
}

/// Canonical CBOR for {"fmt": "none", "attStmt": {}, "authData": data}.
fn none_attestation(data: &[u8]) -> Vec<u8> {
    let mut encoded = b"\xa3\x63fmt\x64none\x67attStmt\xa0\x68authData\x58".to_vec();
    // The registration data for the fixed-size ES256 key and credential ID is under 256 bytes.
    encoded.push(u8::try_from(data.len()).expect("ES256 authenticator data fits in one byte"));
    encoded.extend_from_slice(data);
    encoded
}

#[cfg(test)]
mod tests {
    use p256::ecdsa::VerifyingKey;
    use p256::ecdsa::signature::Verifier;
    use p256::pkcs8::DecodePublicKey;

    use super::*;

    #[test]
    fn setup_checks_guessability_without_length_or_composition_rules() {
        let directory = tempfile::tempdir().unwrap();
        let store = PasskeyStore::new(directory.path());
        for weak in ["", "5738", "abcabcabcabcabcabcabcabc"] {
            assert!(matches!(
                store.prepare_setup(weak),
                Err(VaultError::WeakPassphrase)
            ));
        }
        assert!(!store.is_initialized().unwrap());
        for accepted in [
            "5738264",
            "xvbtjfqsnu",
            "7483409125861539",
            "pumice daffodil falcon abacus",
        ] {
            assert!(store.prepare_setup(accepted).is_ok());
        }
    }

    #[test]
    fn existing_vault_unlocks_with_a_passphrase_that_fails_new_setup() {
        let directory = tempfile::tempdir().unwrap();
        let store = PasskeyStore::new(directory.path());
        let passphrase = "password1234";
        // Write a vault in the existing format without running the new setup policy.
        let salt = rand::random();
        UnlockedPasskeys {
            store: store.clone(),
            key: derive_key(passphrase, &salt).unwrap(),
            salt,
            nonce: [0; 24],
            credentials: Vec::new(),
        }
        .finish_setup()
        .unwrap();
        assert!(matches!(
            store.prepare_setup(passphrase),
            Err(VaultError::WeakPassphrase)
        ));
        assert!(store.unlock(passphrase).is_ok());
    }

    #[test]
    fn encrypted_passkeys_survive_restart_and_sign_only_for_their_rp() {
        let directory = tempfile::tempdir().unwrap();
        let store = PasskeyStore::new(directory.path());
        assert!(!store.is_initialized().unwrap());
        let passphrase = "a distinct test passphrase";
        let mut vault = store.prepare_setup(passphrase).unwrap();
        assert!(!store.is_initialized().unwrap());
        vault.finish_setup().unwrap();
        let operation = WebAuthnOperation::Create {
            user_handle: vec![42],
            user_name: "Credential account".to_owned(),
            algorithms: vec![-7],
            exclude_credentials: vec![],
            discoverable: true,
            require_discoverable: true,
            require_user_verification: true,
        };
        let WebAuthnResponse::Created {
            credential_id,
            authenticator_data,
            public_key: Some(public_key),
            ..
        } = vault.create("example.com", &operation).unwrap()
        else {
            panic!("expected registration data");
        };
        assert_eq!(
            &authenticator_data[..32],
            Sha256::digest(b"example.com").as_slice()
        );
        assert_eq!(
            authenticator_data[32],
            USER_PRESENT | USER_VERIFIED | ATTESTED_CREDENTIAL_DATA
        );
        let file_bytes = std::fs::read(store.path()).unwrap();
        assert!(
            !file_bytes
                .windows(b"Credential account".len())
                .any(|data| data == b"Credential account")
        );
        drop(vault);
        assert!(matches!(
            store.unlock("a different test passphrase"),
            Err(VaultError::Locked)
        ));

        let vault = PasskeyStore::new(directory.path())
            .unlock(passphrase)
            .unwrap();
        let challenge_hash = Sha256::digest(b"client data").into();
        assert!(matches!(
            vault.sign(
                "elsewhere.example",
                std::slice::from_ref(&credential_id),
                0,
                &challenge_hash
            ),
            Err(WebAuthnError::NotAllowed),
        ));
        let [(account, "Credential account")] = vault.matching_accounts("example.com", &[])[..]
        else {
            panic!("expected one discoverable credential");
        };
        let WebAuthnResponse::Assertion {
            credential_id: asserted_id,
            authenticator_data,
            signature,
            user_handle,
        } = vault
            .sign("example.com", &[], account, &challenge_hash)
            .unwrap()
        else {
            panic!("expected assertion data");
        };
        assert_eq!(asserted_id, credential_id);
        assert_eq!(user_handle, Some(vec![42]));
        assert_eq!(authenticator_data[32], USER_PRESENT | USER_VERIFIED);
        let mut signed = authenticator_data;
        signed.extend_from_slice(&challenge_hash);
        VerifyingKey::from_public_key_der(&public_key)
            .unwrap()
            .verify(&signed, &Signature::from_der(&signature).unwrap())
            .unwrap();
    }
}
