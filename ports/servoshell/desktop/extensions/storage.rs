/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The data that an extension keeps with `browser.storage`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

const LIMIT: usize = 10 * 1024 * 1024;
const LARGE_LIMIT: usize = 100 * 1024 * 1024;
const SYNC_LIMIT: usize = 100 * 1024;

#[derive(Default)]
struct Area {
    items: Map<String, Value>,
    bytes: usize,
    limit: usize,
}

impl Area {
    fn new(items: Option<&Value>, limit: usize) -> Self {
        let items = items
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let bytes = items.iter().map(|(key, value)| size(key, value)).sum();
        Self {
            items,
            bytes,
            limit,
        }
    }
}

fn size(key: &str, value: &Value) -> usize {
    key.len() + value.to_string().len()
}

pub(super) struct Storage {
    path: Option<PathBuf>,
    local: Area,
    sync: Area,
    session: Area,
    /// The version of the extension at the last start, if there was one.
    pub(super) version: Option<String>,
    /// Whether content scripts may use the session area.
    pub(super) is_session_open: bool,
    is_dirty: bool,
}

impl Storage {
    pub(super) fn open(folder: Option<PathBuf>, is_unlimited: bool) -> Self {
        let path = folder.map(|folder| folder.join("storage.json"));
        let mut saved = Value::Null;
        if let Some(path) = &path &&
            let Ok(text) = fs::read(path)
        {
            match serde_json::from_slice(&text) {
                Ok(value) => saved = value,
                Err(error) => {
                    log::error!("{} is damaged and is kept aside: {error}", path.display());
                    let _ = fs::rename(path, path.with_extension("damaged"));
                },
            }
        }
        let limit = if is_unlimited { LARGE_LIMIT } else { LIMIT };
        Self {
            path,
            local: Area::new(saved.get("local"), limit),
            sync: Area::new(saved.get("sync"), SYNC_LIMIT),
            session: Area::new(None, LIMIT),
            version: saved["version"].as_str().map(str::to_owned),
            is_session_open: false,
            is_dirty: false,
        }
    }

    fn area(&mut self, name: &str) -> Result<&mut Area, String> {
        match name {
            "local" => Ok(&mut self.local),
            "sync" => Ok(&mut self.sync),
            "session" => Ok(&mut self.session),
            _ => Err("This storage area does not exist".into()),
        }
    }

    pub(super) fn set_version(&mut self, version: &str) {
        self.version = Some(version.to_owned());
        self.is_dirty = true;
    }

    /// `wanted` is null for everything, one key, a list of keys, or an object with keys and defaults.
    pub(super) fn get(&mut self, area: &str, wanted: &Value) -> Result<Value, String> {
        let items = &self.area(area)?.items;
        let mut found = Map::new();
        let mut add = |key: &str, default: Option<&Value>| {
            if let Some(value) = items.get(key).or(default) {
                found.insert(key.to_owned(), value.clone());
            }
        };
        match wanted {
            Value::Null => return Ok(Value::Object(items.clone())),
            Value::String(key) => add(key, None),
            Value::Array(keys) => keys
                .iter()
                .filter_map(Value::as_str)
                .for_each(|key| add(key, None)),
            Value::Object(defaults) => defaults
                .iter()
                .for_each(|(key, default)| add(key, Some(default))),
            _ => return Err("The keys are not valid".into()),
        }
        Ok(Value::Object(found))
    }

    pub(super) fn keys(&mut self, area: &str) -> Result<Value, String> {
        Ok(self.area(area)?.items.keys().cloned().collect())
    }

    pub(super) fn bytes(&mut self, area: &str, wanted: &Value) -> Result<Value, String> {
        if wanted.is_null() {
            return Ok(json!(self.area(area)?.bytes));
        }
        let found = self.get(area, wanted)?;
        let items = found.as_object().into_iter().flatten();
        Ok(json!(
            items.map(|(key, value)| size(key, value)).sum::<usize>()
        ))
    }

    /// Store the items and return what changed, or change nothing when there is no room.
    pub(super) fn set(&mut self, area: &str, items: Map<String, Value>) -> Result<Value, String> {
        let target = self.area(area)?;
        let mut bytes = target.bytes;
        for (key, value) in &items {
            bytes += size(key, value);
            bytes -= target.items.get(key).map_or(0, |old| size(key, old));
        }
        if bytes > target.limit {
            return Err("QuotaExceededError: the storage of this extension is full".into());
        }
        target.bytes = bytes;
        let mut changes = Map::new();
        for (key, value) in items {
            let old = target.items.insert(key.clone(), value.clone());
            if old.as_ref() == Some(&value) {
                continue;
            }
            let mut change = json!({ "newValue": value });
            if let Some(old) = old {
                change["oldValue"] = old;
            }
            changes.insert(key, change);
        }
        self.changed(area, &changes);
        Ok(Value::Object(changes))
    }

    pub(super) fn remove(&mut self, area: &str, wanted: &Value) -> Result<Value, String> {
        let keys = match wanted {
            Value::String(key) => vec![key.clone()],
            Value::Array(keys) => keys
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            // Everything
            Value::Null => self.area(area)?.items.keys().cloned().collect(),
            _ => return Err("The keys are not valid".into()),
        };
        let target = self.area(area)?;
        let mut changes = Map::new();
        for key in keys {
            if let Some(old) = target.items.remove(&key) {
                target.bytes -= size(&key, &old);
                changes.insert(key, json!({ "oldValue": old }));
            }
        }
        self.changed(area, &changes);
        Ok(Value::Object(changes))
    }

    fn changed(&mut self, area: &str, changes: &Map<String, Value>) {
        self.is_dirty |= area != "session" && !changes.is_empty();
    }

    pub(super) fn is_dirty(&self) -> bool {
        self.is_dirty
    }

    /// Remove the data of an extension that is removed.
    pub(super) fn delete(&mut self) {
        self.is_dirty = false;
        if let Some(folder) = self.path.take().as_deref().and_then(Path::parent) &&
            folder.exists() &&
            let Err(error) = fs::remove_dir_all(folder)
        {
            log::error!("The data of an extension is not removed: {error}");
        }
    }

    pub(super) fn save(&mut self) {
        if !std::mem::take(&mut self.is_dirty) {
            return;
        }
        let Some(path) = &self.path else {
            return;
        };
        let content = json!({
            "version": self.version,
            "local": self.local.items,
            "sync": self.sync.items,
        });
        // The old file stays until the new one is complete.
        let draft = path.with_extension("new");
        let result = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&draft, content.to_string()))
            .and_then(|()| fs::rename(&draft, path));
        if let Err(error) = result {
            log::error!("The storage of an extension is not saved: {error}");
        }
    }
}

impl Drop for Storage {
    fn drop(&mut self) {
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn reads_what_it_wrote() {
        let folder = std::env::temp_dir().join(format!("armature-storage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let mut storage = Storage::open(Some(folder.clone()), false);
        assert_eq!(storage.version, None);
        storage.set_version("1");
        let changes = storage.set("local", object(json!({"a": 1, "b": [2]})));
        assert_eq!(
            changes.unwrap(),
            json!({"a": {"newValue": 1}, "b": {"newValue": [2]}})
        );
        storage.set("session", object(json!({"s": 1}))).unwrap();
        let changes = storage.set("local", object(json!({"a": 1, "b": 3})));
        assert_eq!(
            changes.unwrap(),
            json!({"b": {"newValue": 3, "oldValue": [2]}})
        );
        drop(storage);

        let mut storage = Storage::open(Some(folder.clone()), false);
        assert_eq!(storage.version.as_deref(), Some("1"));
        assert_eq!(
            storage.get("local", &Value::Null).unwrap(),
            json!({"a": 1, "b": 3})
        );
        assert_eq!(storage.get("session", &Value::Null).unwrap(), json!({}));
        assert_eq!(
            storage
                .get("local", &json!({"a": 9, "c": {"d": 1}}))
                .unwrap(),
            json!({"a": 1, "c": {"d": 1}})
        );
        assert_eq!(storage.bytes("local", &json!("a")).unwrap(), json!(2));
        assert_eq!(
            storage.remove("local", &json!(["a", "x"])).unwrap(),
            json!({"a": {"oldValue": 1}})
        );
        storage.remove("local", &Value::Null).unwrap();
        assert_eq!(storage.bytes("local", &Value::Null).unwrap(), json!(0));
        drop(storage);

        fs::write(folder.join("storage.json"), "{damaged").unwrap();
        let mut storage = Storage::open(Some(folder.clone()), false);
        assert_eq!(storage.get("local", &Value::Null).unwrap(), json!({}));
        assert!(folder.join("storage.damaged").exists());
        drop(storage);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_full_area_changes_nothing() {
        let mut storage = Storage::open(None, false);
        storage.set("sync", object(json!({"a": 1}))).unwrap();
        let large = "x".repeat(SYNC_LIMIT);
        assert!(
            storage
                .set("sync", object(json!({"a": 2, "b": large})))
                .is_err()
        );
        assert_eq!(storage.get("sync", &Value::Null).unwrap(), json!({"a": 1}));
        assert!(storage.get("other", &Value::Null).is_err());
    }
}
