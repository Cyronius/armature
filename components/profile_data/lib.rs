/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Saved logins, cards, addresses, bookmarks and history, on Firefox's own stores (see
//! `third_party/application-services.md`), run on a thread of their own.

mod key;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::{fmt, thread};

use db_crypto::{ManagedEncryptorDecryptor, StaticKeyManager};
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
pub use key::SecretServiceKey;
pub use key::{FixedKey, KeyStore};
use logins::{LoginEntry, LoginStore};
use places::storage::bookmarks::fetch::fetch_bookmarks_by_url;
use places::storage::bookmarks::{
    BookmarkPosition, BookmarkRootGuid, InsertableBookmark, delete_bookmark, insert_bookmark,
};
use places::{ConnectionType, PlacesApi, PlacesDb, VisitObservation, VisitType};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The store could not be opened, so it is off for this run.
    Unavailable(String),
    /// The key could not be read from or written to the keyring.
    Key(String),
    /// Input the store does not accept; the text can be shown to the user.
    Invalid(String),
    NotFound,
    Store(String),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Unavailable(reason) => {
                write!(formatter, "profile data is unavailable: {reason}")
            },
            Error::Key(reason) => write!(formatter, "the profile key is unavailable: {reason}"),
            Error::Invalid(reason) => write!(formatter, "{reason}"),
            Error::NotFound => write!(formatter, "no such entry"),
            Error::Store(reason) => write!(formatter, "the profile store failed: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

fn store_error(error: impl fmt::Display) -> Error {
    Error::Store(error.to_string())
}

pub type Result<T> = std::result::Result<T, Error>;

/// A saved login without its password, which only [`Stores::reveal_password`] gives.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLogin {
    pub id: String,
    pub origin: String,
    pub form_action_origin: Option<String>,
    pub http_realm: Option<String>,
    pub username: String,
    pub time_created: i64,
    pub time_last_used: i64,
    pub time_password_changed: i64,
    pub times_used: i64,
}

/// A login to save, or the new contents of a saved one.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LoginInput {
    pub origin: String,
    pub form_action_origin: Option<String>,
    pub http_realm: Option<String>,
    pub username: String,
    pub password: String,
    pub username_field: String,
    pub password_field: String,
}

impl LoginInput {
    fn into_entry(self) -> Result<LoginEntry> {
        let origin = Url::parse(self.origin.trim())
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
            .ok_or_else(|| {
                Error::Invalid("Enter the full website address, including https://.".into())
            })?
            .origin()
            .ascii_serialization();
        if self.password.is_empty() {
            return Err(Error::Invalid("Enter a password.".into()));
        }
        // A login belongs to a form or to an HTTP realm; one entered by hand belongs to its site's forms.
        let form_action_origin = match (&self.form_action_origin, &self.http_realm) {
            (None, None) => Some(origin.clone()),
            (form, _) => form.clone(),
        };
        Ok(LoginEntry {
            origin,
            form_action_origin,
            http_realm: self.http_realm,
            username_field: self.username_field,
            password_field: self.password_field,
            username: self.username,
            password: self.password,
        })
    }
}

/// A saved address. The field names follow the HTML `autocomplete` tokens they fill.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Address {
    pub id: String,
    pub name: String,
    pub organization: String,
    pub street_address: String,
    pub address_level3: String,
    pub address_level2: String,
    pub address_level1: String,
    pub postal_code: String,
    pub country: String,
    pub tel: String,
    pub email: String,
}

impl Address {
    fn fields(self) -> autofill::db::models::address::UpdatableAddressFields {
        autofill::db::models::address::UpdatableAddressFields {
            name: self.name,
            organization: self.organization,
            street_address: self.street_address,
            address_level3: self.address_level3,
            address_level2: self.address_level2,
            address_level1: self.address_level1,
            postal_code: self.postal_code,
            country: self.country,
            tel: self.tel,
            email: self.email,
        }
    }
}

impl From<autofill::db::models::address::Address> for Address {
    fn from(address: autofill::db::models::address::Address) -> Self {
        Self {
            id: address.guid,
            name: address.name,
            organization: address.organization,
            street_address: address.street_address,
            address_level3: address.address_level3,
            address_level2: address.address_level2,
            address_level1: address.address_level1,
            postal_code: address.postal_code,
            country: address.country,
            tel: address.tel,
            email: address.email,
        }
    }
}

/// A saved card without its number, which only [`Stores::reveal_card_number`] gives.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCard {
    pub id: String,
    pub name: String,
    pub last_four: String,
    pub exp_month: i64,
    pub exp_year: i64,
    pub card_type: String,
}

/// A card to save. There is no security code: Armature never stores one.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CardInput {
    pub name: String,
    pub number: String,
    pub exp_month: i64,
    pub exp_year: i64,
}

impl CardInput {
    fn fields(self) -> Result<autofill::db::models::credit_card::UpdatableCreditCardFields> {
        let number: String = self
            .number
            .chars()
            .filter(|character| !matches!(character, ' ' | '-'))
            .collect();
        if !(12..=19).contains(&number.len()) || !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(Error::Invalid(
                "Enter a card number with 12 to 19 digits.".into(),
            ));
        }
        if !(1..=12).contains(&self.exp_month) {
            return Err(Error::Invalid(
                "Enter an expiration month from 1 to 12.".into(),
            ));
        }
        Ok(
            autofill::db::models::credit_card::UpdatableCreditCardFields {
                cc_name: self.name,
                cc_type: card_type(&number).into(),
                cc_number: number,
                cc_cvv: None,
                cc_label: None,
                cc_exp_month: self.exp_month,
                cc_exp_year: self.exp_year,
            },
        )
    }
}

// Based on the network patterns in Firefox's toolkit/modules/CreditCard.sys.mjs.
fn card_type(number: &str) -> &'static str {
    let prefix = |digits: usize| {
        number
            .get(..digits)
            .and_then(|text| text.parse::<u32>().ok())
    };
    match (prefix(1), prefix(2), prefix(3), prefix(4), prefix(6)) {
        (_, Some(34 | 37), ..) => "amex",
        (_, _, _, Some(2200..=2204), _) => "mir",
        (_, Some(51..=55), ..) | (_, _, _, _, Some(222100..=272099)) => "mastercard",
        (Some(4), ..) => "visa",
        (_, _, _, Some(6011), _) | (_, Some(65), ..) | (_, _, Some(644..=649), ..) => "discover",
        (_, _, _, Some(3528..=3589), _) => "jcb",
        (_, Some(36 | 38 | 39), ..) | (_, _, Some(300..=305), ..) => "diners",
        (_, Some(62), ..) => "unionpay",
        _ => "",
    }
}

/// A page the address bar can offer for what was typed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Suggestion {
    pub url: String,
    pub title: String,
}

/// The open stores. Every method runs on the profile data thread, through [`ProfileData::run`].
pub struct Stores {
    logins: LoginStore,
    autofill: autofill::db::store::Store,
    places: Arc<PlacesApi>,
    writer: PlacesDb,
}

impl Stores {
    fn open(directory: &Path, keys: &dyn KeyStore) -> Result<Self> {
        nss::ensure_initialized();
        let key = keys.key()?;
        let encdec = Arc::new(ManagedEncryptorDecryptor::new(Arc::new(
            StaticKeyManager::new(key.to_string()),
        )));
        let logins =
            LoginStore::new(directory.join("logins.db"), encdec.clone()).map_err(store_error)?;
        let autofill = autofill::db::store::Store::new(directory.join("autofill.db"), encdec)
            .map_err(store_error)?;
        let places = PlacesApi::new(directory.join("places.db")).map_err(store_error)?;
        let writer = places
            .open_connection(ConnectionType::ReadWrite)
            .map_err(store_error)?;
        Ok(Self {
            logins,
            autofill,
            places,
            writer,
        })
    }

    pub fn list_logins(&self) -> Result<Vec<SavedLogin>> {
        let mut logins: Vec<SavedLogin> = self
            .logins
            .list()
            .map_err(store_error)?
            .into_iter()
            .map(|login| SavedLogin {
                id: login.id,
                origin: login.origin,
                form_action_origin: login.form_action_origin,
                http_realm: login.http_realm,
                username: login.username,
                time_created: login.time_created,
                time_last_used: login.time_last_used,
                time_password_changed: login.time_password_changed,
                times_used: login.times_used,
            })
            .collect();
        logins.sort_by(|a, b| (&a.origin, &a.username).cmp(&(&b.origin, &b.username)));
        Ok(logins)
    }

    pub fn add_login(&self, login: LoginInput) -> Result<String> {
        let entry = login.into_entry()?;
        Ok(self.logins.add(entry).map_err(invalid_or_store)?.id)
    }

    /// Changes a saved login; an empty password keeps the saved one.
    pub fn update_login(&self, id: &str, mut login: LoginInput) -> Result<()> {
        if login.password.is_empty() {
            login.password = self.reveal_password(id)?;
        }
        let entry = login.into_entry()?;
        self.logins.update(id, entry).map_err(invalid_or_store)?;
        Ok(())
    }

    pub fn delete_login(&self, id: &str) -> Result<()> {
        self.logins
            .delete(id)
            .map_err(store_error)?
            .then_some(())
            .ok_or(Error::NotFound)
    }

    pub fn reveal_password(&self, id: &str) -> Result<String> {
        let login = self
            .logins
            .get(id)
            .map_err(store_error)?
            .ok_or(Error::NotFound)?;
        Ok(login.password)
    }

    pub fn list_addresses(&self) -> Result<Vec<Address>> {
        Ok(self
            .autofill
            .get_all_addresses()
            .map_err(store_error)?
            .into_iter()
            .map(Address::from)
            .collect())
    }

    pub fn add_address(&self, address: Address) -> Result<String> {
        Ok(self
            .autofill
            .add_address(address.fields())
            .map_err(store_error)?
            .guid)
    }

    pub fn update_address(&self, id: &str, address: Address) -> Result<()> {
        self.autofill
            .update_address(id.into(), address.fields())
            .map_err(store_error)
    }

    pub fn delete_address(&self, id: &str) -> Result<()> {
        self.autofill
            .delete_address(id.into())
            .map_err(store_error)?
            .then_some(())
            .ok_or(Error::NotFound)
    }

    /// Lists cards without decrypting their numbers.
    pub fn list_cards(&self) -> Result<Vec<SavedCard>> {
        Ok(self
            .autofill
            .list_credit_card_candidates()
            .map_err(store_error)?
            .into_iter()
            .map(|card| SavedCard {
                id: card.guid,
                name: card.cc_name,
                last_four: card.cc_number_last_4,
                exp_month: card.cc_exp_month,
                exp_year: card.cc_exp_year,
                card_type: card.cc_type,
            })
            .collect())
    }

    pub fn add_card(&self, card: CardInput) -> Result<String> {
        Ok(self
            .autofill
            .add_credit_card(card.fields()?)
            .map_err(store_error)?
            .guid)
    }

    /// Changes a saved card; an empty number keeps the saved one.
    pub fn update_card(&self, id: &str, mut card: CardInput) -> Result<()> {
        if card.number.is_empty() {
            card.number = self.reveal_card_number(id)?;
        }
        self.autofill
            .update_credit_card(id.into(), card.fields()?)
            .map_err(store_error)
    }

    pub fn delete_card(&self, id: &str) -> Result<()> {
        self.autofill
            .delete_credit_card(id.into())
            .map_err(store_error)?
            .then_some(())
            .ok_or(Error::NotFound)
    }

    pub fn reveal_card_number(&self, id: &str) -> Result<String> {
        Ok(self
            .autofill
            .get_credit_card(id.into())
            .map_err(|_| Error::NotFound)?
            .cc_number)
    }

    pub fn record_visit(&self, url: &Url, title: Option<String>) -> Result<()> {
        places::storage::history::apply_observation(
            &self.writer,
            VisitObservation::new(url.clone())
                .with_visit_type(VisitType::Link)
                .with_title(title),
        )
        .map_err(store_error)?;
        Ok(())
    }

    pub fn suggest(&self, query: &str, limit: u32) -> Result<Vec<Suggestion>> {
        let reader = self
            .places
            .open_connection(ConnectionType::ReadOnly)
            .map_err(store_error)?;
        let found = places::api::matcher::search_frecent(
            &reader,
            places::api::matcher::SearchParams {
                search_string: query.into(),
                limit,
            },
        )
        .map_err(store_error)?;
        Ok(found
            .into_iter()
            .map(|result| Suggestion {
                url: result.url.into(),
                title: result.title,
            })
            .collect())
    }

    pub fn is_bookmarked(&self, url: &Url) -> Result<bool> {
        Ok(!fetch_bookmarks_by_url(&self.writer, url)
            .map_err(store_error)?
            .is_empty())
    }

    /// Bookmarks the page in "Other bookmarks" (Firefox's default folder) unless it already is.
    pub fn bookmark(&self, url: &Url, title: Option<String>) -> Result<()> {
        if self.is_bookmarked(url)? {
            return Ok(());
        }
        insert_bookmark(
            &self.writer,
            InsertableBookmark {
                parent_guid: BookmarkRootGuid::Unfiled.as_guid(),
                position: BookmarkPosition::Append,
                date_added: None,
                last_modified: None,
                guid: None,
                url: url.clone(),
                title,
            }
            .into(),
        )
        .map_err(store_error)?;
        Ok(())
    }

    /// Removes every bookmark of the page.
    pub fn unbookmark(&self, url: &Url) -> Result<()> {
        for bookmark in fetch_bookmarks_by_url(&self.writer, url).map_err(store_error)? {
            delete_bookmark(&self.writer, &bookmark.guid).map_err(store_error)?;
        }
        Ok(())
    }
}

fn invalid_or_store(error: logins::LoginsApiError) -> Error {
    match error {
        logins::LoginsApiError::InvalidRecord { reason } => Error::Invalid(reason),
        logins::LoginsApiError::NoSuchRecord { .. } => Error::NotFound,
        error => store_error(error),
    }
}

type Job = Box<dyn FnOnce(Result<&Stores>) + Send>;

/// The profile data thread; it ends after the jobs already sent once this is dropped.
pub struct ProfileData {
    jobs: Sender<Job>,
}

impl ProfileData {
    /// If the stores cannot open, every job gets [`Error::Unavailable`]: nothing is stored unencrypted.
    pub fn open(directory: PathBuf, keys: Box<dyn KeyStore>) -> Self {
        let (jobs, receiver) = mpsc::channel::<Job>();
        let spawned = thread::Builder::new()
            .name("ProfileData".into())
            .spawn(move || {
                let stores = Stores::open(&directory, keys.as_ref()).map_err(|error| {
                    log::warn!("Profile data is off: {error}");
                    Error::Unavailable(error.to_string())
                });
                for job in receiver {
                    job(stores.as_ref().map_err(Clone::clone));
                }
            });
        if let Err(error) = spawned {
            log::warn!("Could not start the profile data thread: {error}");
        }
        Self { jobs }
    }

    /// Runs `job` on the profile data thread and hands its result to `reply` there.
    pub fn run<T: 'static>(
        &self,
        job: impl FnOnce(&Stores) -> Result<T> + Send + 'static,
        reply: impl FnOnce(Result<T>) + Send + 'static,
    ) {
        let _ = self
            .jobs
            .send(Box::new(move |stores| reply(stores.and_then(job))));
    }

    /// Runs `job` and waits for its result.
    pub fn call<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Stores) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (sender, receiver) = mpsc::channel();
        self.run(job, move |result| {
            let _ = sender.send(result);
        });
        receiver
            .recv()
            .unwrap_or_else(|_| Err(Error::Unavailable("the profile data thread stopped".into())))
    }
}

#[cfg(test)]
mod tests;
