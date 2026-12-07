/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Where the key that encrypts a profile's saved logins and cards lives.

use zeroize::Zeroizing;

use crate::Error;

/// Gives the profile's store key (from [`db_crypto::create_key`]), creating it on first use.
pub trait KeyStore: Send {
    fn key(&self) -> Result<Zeroizing<String>, Error>;
}

/// A key held in memory, for tests and for tools that bring their own key.
pub struct FixedKey(pub Zeroizing<String>);

impl FixedKey {
    pub fn generate() -> Result<Self, Error> {
        nss::ensure_initialized();
        Ok(Self(Zeroizing::new(
            db_crypto::create_key().map_err(|error| Error::Key(error.to_string()))?,
        )))
    }
}

impl KeyStore for FixedKey {
    fn key(&self) -> Result<Zeroizing<String>, Error> {
        Ok(self.0.clone())
    }
}

/// The key as one Secret Service keyring item; unlocking the keyring may prompt the user.
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
pub struct SecretServiceKey {
    profile: String,
}

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
impl SecretServiceKey {
    pub fn new(profile_directory: &std::path::Path) -> Result<Self, Error> {
        let directory = profile_directory
            .canonicalize()
            .map_err(|error| Error::Key(error.to_string()))?;
        let profile = uuid::Uuid::new_v5(
            &uuid::Uuid::NAMESPACE_OID,
            directory.as_os_str().as_encoded_bytes(),
        );
        Ok(Self {
            profile: profile.to_string(),
        })
    }
}

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
impl KeyStore for SecretServiceKey {
    fn key(&self) -> Result<Zeroizing<String>, Error> {
        use std::collections::HashMap;

        use secret_service::EncryptionType;
        use secret_service::blocking::SecretService;

        let failed = |error: secret_service::Error| Error::Key(error.to_string());
        let attributes = HashMap::from([
            ("application", "org.armature.Browser"),
            ("kind", "profile-key"),
            ("profile", self.profile.as_str()),
        ]);
        let service = SecretService::connect(EncryptionType::Dh).map_err(failed)?;
        let collection = service.get_default_collection().map_err(failed)?;
        collection.ensure_unlocked().map_err(failed)?;
        if let Some(item) = collection
            .search_items(attributes.clone())
            .map_err(failed)?
            .into_iter()
            .next()
        {
            item.ensure_unlocked().map_err(failed)?;
            let secret = Zeroizing::new(item.get_secret().map_err(failed)?);
            return String::from_utf8(secret.to_vec())
                .map(Zeroizing::new)
                .map_err(|_| Error::Key("the keyring item is not text".into()));
        }
        let key = FixedKey::generate()?.0;
        collection
            .create_item(
                "Armature profile key",
                attributes,
                key.as_bytes(),
                false,
                "text/plain",
            )
            .map_err(failed)?;
        Ok(key)
    }
}
