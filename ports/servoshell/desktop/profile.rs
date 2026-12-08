/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The running profile's data store and the `profile.*` requests the web chrome sends for it.
//! See `docs/armature/shell-api.md`.

use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;
use std::thread;

use profile_data::{Address, CardInput, LoginInput, ProfileData, SecretServiceKey, Stores};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

const REVEAL_ACTION: &str = "org.armature.Browser.reveal-secret";

/// The profile directory, if this run keeps data between runs.
fn profile_directory() -> Option<PathBuf> {
    let opts = servo::opts::get();
    opts.config_dir.clone().filter(|_| !opts.temporary_storage)
}

pub(crate) fn available() -> bool {
    profile_directory().is_some()
}

// Opened on first use, so a run that never touches saved data never asks for the keyring.
fn data() -> Option<&'static ProfileData> {
    static DATA: OnceLock<Option<ProfileData>> = OnceLock::new();
    DATA.get_or_init(|| {
        let directory = profile_directory()?;
        let keys = match SecretServiceKey::new(&directory) {
            Ok(keys) => keys,
            Err(error) => {
                log::warn!("Profile data is off: {error}");
                return None;
            },
        };
        Some(ProfileData::open(directory, Box::new(keys)))
    })
    .as_ref()
}

pub(crate) type Reply = Box<dyn FnOnce(Result<Value, String>) + Send>;

/// Starts the request if `op` is one of the `profile.*` operations; `reply` gets its answer on
/// another thread.
pub(crate) fn handle(op: &str, request: &Value, reply: Reply) -> bool {
    let Some(data) = data() else {
        if op.starts_with("profile.") {
            reply(Err(
                "Saved passwords, cards and addresses are not available.".into(),
            ));
            return true;
        }
        return false;
    };
    let id = request["entry"].as_str().unwrap_or_default().to_owned();
    match op {
        "profile.logins.list" => run(data, Stores::list_logins, reply),
        "profile.logins.add" => with(request, "login", reply, move |login: LoginInput, reply| {
            run(data, move |stores| stores.add_login(login), reply)
        }),
        "profile.logins.update" => {
            with(request, "login", reply, move |login: LoginInput, reply| {
                run(data, move |stores| stores.update_login(&id, login), reply)
            })
        },
        "profile.logins.delete" => run(data, move |stores| stores.delete_login(&id), reply),
        "profile.logins.reveal" => reveal(data, move |stores| stores.reveal_password(&id), reply),
        "profile.addresses.list" => run(data, Stores::list_addresses, reply),
        "profile.addresses.add" => {
            with(request, "address", reply, move |address: Address, reply| {
                run(data, move |stores| stores.add_address(address), reply)
            })
        },
        "profile.addresses.update" => {
            with(request, "address", reply, move |address: Address, reply| {
                run(
                    data,
                    move |stores| stores.update_address(&id, address),
                    reply,
                )
            })
        },
        "profile.addresses.delete" => run(data, move |stores| stores.delete_address(&id), reply),
        "profile.cards.list" => run(data, Stores::list_cards, reply),
        "profile.cards.add" => with(request, "card", reply, move |card: CardInput, reply| {
            run(data, move |stores| stores.add_card(card), reply)
        }),
        "profile.cards.update" => with(request, "card", reply, move |card: CardInput, reply| {
            run(data, move |stores| stores.update_card(&id, card), reply)
        }),
        "profile.cards.delete" => run(data, move |stores| stores.delete_card(&id), reply),
        "profile.cards.reveal" => reveal(data, move |stores| stores.reveal_card_number(&id), reply),
        _ => return false,
    }
    true
}

fn with<T: DeserializeOwned>(
    request: &Value,
    field: &str,
    reply: Reply,
    then: impl FnOnce(T, Reply),
) {
    match serde_json::from_value(request[field].clone()) {
        Ok(value) => then(value, reply),
        Err(error) => reply(Err(format!("Malformed `{field}`: {error}"))),
    }
}

fn run<T: Serialize + 'static>(
    data: &ProfileData,
    job: impl FnOnce(&Stores) -> profile_data::Result<T> + Send + 'static,
    reply: Reply,
) {
    data.run(job, move |result| {
        reply(
            result
                .map(|value| serde_json::to_value(value).unwrap_or(Value::Null))
                .map_err(|error| error.to_string()),
        )
    });
}

// Passwords and card numbers are shown only after the user proves who they are to the system.
fn reveal(
    data: &'static ProfileData,
    job: impl FnOnce(&Stores) -> profile_data::Result<String> + Send + 'static,
    reply: Reply,
) {
    let spawned = thread::Builder::new()
        .name("ProfileReveal".into())
        .spawn(move || match confirm_identity() {
            Ok(()) => run(data, job, reply),
            Err(error) => reply(Err(error)),
        });
    if let Err(error) = spawned {
        log::warn!("Could not ask to reveal a secret: {error}");
    }
}

fn confirm_identity() -> Result<(), String> {
    let output = Command::new("pkcheck")
        .args(["--action-id", REVEAL_ACTION, "--process"])
        .arg(std::process::id().to_string())
        .arg("--allow-user-interaction")
        .output()
        .map_err(|_| "Armature could not ask the system to confirm it is you.".to_owned())?;
    if output.status.success() {
        return Ok(());
    }
    if String::from_utf8_lossy(&output.stderr).contains("is not registered") {
        return Err(format!(
            "Showing saved secrets needs Armature's system policy. Install it with: sudo install -m 644 \
             resources/org.armature.Browser.policy /usr/share/polkit-1/actions/ ({REVEAL_ACTION})"
        ));
    }
    Err("The system did not confirm it is you.".into())
}
