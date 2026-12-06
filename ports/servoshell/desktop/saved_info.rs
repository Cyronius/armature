/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use egui::{Context, Modal, ScrollArea, TextEdit, Ui};
use secret_service::EncryptionType;
use secret_service::blocking::{Collection, Item, SecretService};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

pub(super) fn profile_directory() -> Option<PathBuf> {
    let opts = servo::opts::get();
    opts.config_dir.clone().filter(|_| !opts.temporary_storage)
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum RecordKind {
    Login,
    Card,
    Address,
}

#[derive(Clone, Deserialize, Serialize)]
struct Record {
    kind: RecordKind,
    fields: BTreeMap<String, String>,
}

impl Drop for Record {
    fn drop(&mut self) {
        for value in self.fields.values_mut() {
            value.zeroize();
        }
    }
}

impl Record {
    fn new(kind: RecordKind) -> Self {
        Self {
            kind,
            fields: BTreeMap::new(),
        }
    }

    fn field(&self, key: &str) -> &str {
        self.fields.get(key).map(String::as_str).unwrap_or_default()
    }

    fn summary(&self) -> String {
        match self.kind {
            RecordKind::Login => format!("{} · {}", self.field("website"), self.field("username")),
            RecordKind::Card => {
                let number = self.field("number");
                format!(
                    "Card ending in {}",
                    number
                        .get(number.len().saturating_sub(4)..)
                        .unwrap_or_default()
                )
            },
            RecordKind::Address => format!("{} · {}", self.field("name"), self.field("street")),
        }
    }

    fn validate(&mut self) -> Result<(), &'static str> {
        match self.kind {
            RecordKind::Login => {
                let url = Url::parse(self.field("website").trim())
                    .ok()
                    .filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
                    .ok_or("Enter the full website address, including https:// or http://.")?;
                if self.field("password").is_empty() {
                    return Err("Enter a password.");
                }
                self.fields
                    .insert("website".into(), url.origin().ascii_serialization());
            },
            RecordKind::Card => {
                let number = self.fields.entry("number".into()).or_default();
                number.retain(|character| !matches!(character, ' ' | '-'));
                if !(12..=19).contains(&number.len()) ||
                    !number.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return Err("Enter a card number with 12 to 19 digits.");
                }
            },
            RecordKind::Address => {
                if self.field("name").trim().is_empty() || self.field("street").trim().is_empty() {
                    return Err("Enter a name and street address.");
                }
            },
        }
        Ok(())
    }

    fn editor(&mut self, ui: &mut Ui, reveal: bool) {
        match self.kind {
            RecordKind::Login => {
                self.edit_field(ui, "website", "Website", false);
                self.edit_field(ui, "username", "Username", false);
                self.edit_field(ui, "password", "Password", !reveal);
            },
            RecordKind::Card => {
                self.edit_field(ui, "name", "Name on card", false);
                self.edit_field(ui, "number", "Card number", !reveal);
                self.edit_field(ui, "expiry", "Expiration (MM/YY)", false);
            },
            RecordKind::Address => {
                self.edit_field(ui, "name", "Full name", false);
                self.edit_field(ui, "street", "Street address", false);
                self.edit_field(ui, "unit", "Apartment, suite, or unit", false);
                self.edit_field(ui, "city", "City", false);
                self.edit_field(ui, "region", "State or province", false);
                self.edit_field(ui, "postal_code", "Postal code", false);
                self.edit_field(ui, "country", "Country", false);
            },
        }
    }

    fn edit_field(&mut self, ui: &mut Ui, key: &str, label: &str, masked: bool) {
        let label = ui.label(label);
        let mut output = TextEdit::singleline(self.fields.entry(key.into()).or_default())
            .password(masked)
            .show(ui);
        output.response.response.labelled_by(label.id);
        // egui keeps undo history in its widget state, which outlives the record editor.
        output.state.clear_undoer();
    }
}

#[derive(Clone)]
struct Keyring {
    profile: String,
}

struct Summary {
    id: String,
    title: String,
}

type StoreResult<T> = Result<T, ()>;

impl Keyring {
    fn new(directory: &Path) -> StoreResult<Self> {
        let directory = directory.canonicalize().map_err(|_| ())?;
        let profile = Uuid::new_v5(
            &Uuid::NAMESPACE_OID,
            directory.as_os_str().as_encoded_bytes(),
        )
        .to_string();
        Ok(Self { profile })
    }

    fn attributes<'a>(&'a self, id: Option<&'a str>) -> HashMap<&'a str, &'a str> {
        // Keyring search attributes are not secret. Keep all user data in the secret value.
        let mut attributes = HashMap::from([
            ("application", "org.armature.Browser.SavedInfo"),
            ("profile", self.profile.as_str()),
        ]);
        if let Some(id) = id {
            attributes.insert("id", id);
        }
        attributes
    }

    fn run(&self, action: Action) -> StoreResult<Outcome> {
        let service = SecretService::connect(EncryptionType::Dh).map_err(|_| ())?;
        let collection = service.get_default_collection().map_err(|_| ())?;
        collection.ensure_unlocked().map_err(|_| ())?;
        match action {
            Action::List => {},
            Action::Open(id) => {
                let items = collection
                    .search_items(self.attributes(Some(&id)))
                    .map_err(|_| ())?;
                let record = Self::read(items.first().ok_or(())?)?;
                return Ok(Outcome::Opened(id, record));
            },
            Action::Save(id, record) => {
                let secret = Zeroizing::new(serde_json::to_vec(&record).map_err(|_| ())?);
                collection
                    .create_item(
                        "Armature saved information",
                        self.attributes(Some(&id)),
                        &secret,
                        true,
                        "application/json",
                    )
                    .map_err(|_| ())?;
            },
            Action::Delete(id) => {
                for item in collection
                    .search_items(self.attributes(Some(&id)))
                    .map_err(|_| ())?
                {
                    item.ensure_unlocked().map_err(|_| ())?;
                    item.delete().map_err(|_| ())?;
                }
            },
        }
        Ok(Outcome::Listed(self.list(&collection)?))
    }

    fn read(item: &Item) -> StoreResult<Record> {
        item.ensure_unlocked().map_err(|_| ())?;
        let secret = Zeroizing::new(item.get_secret().map_err(|_| ())?);
        serde_json::from_slice(&secret).map_err(|_| ())
    }

    fn list(&self, collection: &Collection) -> StoreResult<Vec<Summary>> {
        let mut summaries = Vec::new();
        for item in collection
            .search_items(self.attributes(None))
            .map_err(|_| ())?
        {
            let Some(id) = item.get_attributes().map_err(|_| ())?.remove("id") else {
                continue;
            };
            let record = Self::read(&item)?;
            summaries.push(Summary {
                id,
                title: record.summary(),
            });
        }
        summaries.sort_unstable_by(|left, right| {
            left.title.cmp(&right.title).then(left.id.cmp(&right.id))
        });
        Ok(summaries)
    }
}

enum Action {
    List,
    Open(String),
    Save(String, Record),
    Delete(String),
}

enum Outcome {
    Listed(Vec<Summary>),
    Opened(String, Record),
}

struct Editor {
    id: String,
    record: Record,
    existing: bool,
    reveal: bool,
    confirm_delete: bool,
}

impl Editor {
    fn new(id: String, record: Record, existing: bool) -> Self {
        Self {
            id,
            record,
            existing,
            reveal: false,
            confirm_delete: false,
        }
    }
}

pub(crate) struct SavedInfoDialog {
    keyring: Option<Keyring>,
    entries: Option<Vec<Summary>>,
    editor: Option<Editor>,
    pending: Option<Receiver<StoreResult<Outcome>>>,
    error: Option<&'static str>,
}

impl SavedInfoDialog {
    pub(super) fn new(directory: PathBuf) -> Self {
        let keyring = Keyring::new(&directory).ok();
        let error = keyring
            .is_none()
            .then_some("Armature could not open this browser profile.");
        Self {
            keyring,
            entries: None,
            editor: None,
            pending: None,
            error,
        }
    }

    fn start(&mut self, ctx: &Context, action: Action) {
        let Some(keyring) = self.keyring.clone() else {
            return;
        };
        self.error = None;
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        if thread::Builder::new()
            .name("Armature keyring".into())
            .spawn(move || {
                let _ = sender.send(keyring.run(action));
                ctx.request_repaint();
            })
            .is_ok()
        {
            self.pending = Some(receiver);
        } else {
            self.error = Some("Armature could not start the keyring operation.");
        }
    }

    fn poll(&mut self) {
        let Some(receiver) = &self.pending else {
            return;
        };
        match receiver.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(Ok(Outcome::Listed(entries))) => {
                self.entries = Some(entries);
                self.editor = None;
            },
            Ok(Ok(Outcome::Opened(id, record))) => {
                self.editor = Some(Editor::new(id, record, true))
            },
            _ => self.error = Some("The system keyring could not complete the request."),
        }
        self.pending = None;
    }

    pub(super) fn update(&mut self, ctx: &Context) -> bool {
        self.poll();
        let mut close = false;
        let modal = Modal::new("Armature saved information".into()).show(ctx, |ui| {
            ui.set_min_width(350.0);
            ui.heading("Passwords, addresses, and cards");
            if let Some(error) = self.error {
                ui.label(error);
            }
            if self.pending.is_some() {
                ui.spinner();
                ui.label("Waiting for the system keyring…");
            } else {
                ScrollArea::vertical()
                    .max_height(380.0)
                    .show(ui, |ui| self.content(ctx, ui));
            }
            close = ui.button("Close").clicked();
        });
        !close && !modal.should_close()
    }

    fn content(&mut self, ctx: &Context, ui: &mut Ui) {
        if let Some(editor) = &mut self.editor {
            ui.push_id(&editor.id, |ui| editor.record.editor(ui, editor.reveal));
            match editor.record.kind {
                RecordKind::Login => {
                    ui.checkbox(&mut editor.reveal, "Show password");
                },
                RecordKind::Card => {
                    ui.checkbox(&mut editor.reveal, "Show card number");
                },
                RecordKind::Address => {},
            }
            if ui.button("Save").clicked() {
                match editor.record.validate() {
                    Ok(()) => {
                        let action = Action::Save(editor.id.clone(), editor.record.clone());
                        self.start(ctx, action);
                    },
                    Err(message) => self.error = Some(message),
                }
            } else if editor.confirm_delete {
                if ui.button("Confirm deletion").clicked() {
                    let action = Action::Delete(editor.id.clone());
                    self.start(ctx, action);
                } else if ui.button("Keep item").clicked() {
                    editor.confirm_delete = false;
                }
            } else if editor.existing && ui.button("Delete").clicked() {
                editor.confirm_delete = true;
            } else if ui.button("Back").clicked() {
                self.error = None;
                self.editor = None;
            }
            return;
        }

        let Some(entries) = &self.entries else {
            if self.keyring.is_some() && ui.button("Open system keyring").clicked() {
                self.start(ctx, Action::List);
            }
            return;
        };

        for entry in entries {
            if ui
                .push_id(&entry.id, |ui| ui.button(&entry.title))
                .inner
                .clicked()
            {
                let action = Action::Open(entry.id.clone());
                self.start(ctx, action);
                return;
            }
        }
        ui.horizontal(|ui| {
            for (label, kind) in [
                ("Add login", RecordKind::Login),
                ("Add card", RecordKind::Card),
                ("Add address", RecordKind::Address),
            ] {
                if ui.button(label).clicked() {
                    self.error = None;
                    self.editor = Some(Editor::new(
                        Uuid::new_v4().to_string(),
                        Record::new(kind),
                        false,
                    ));
                }
            }
        });
    }
}
