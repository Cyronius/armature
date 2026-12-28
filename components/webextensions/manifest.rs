/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::BTreeSet;

use embedder_traits::match_pattern::{MatchPattern, matches_glob};
use embedder_traits::user_contents::{DocumentFilter, RunAt};
use serde_json::{Map, Value};
use url::Url;

use crate::LoadError;

/// Keys that need no warning. The ones that only describe the extension are not kept.
const KNOWN_KEYS: [&str; 24] = [
    "manifest_version",
    "name",
    "short_name",
    "version",
    "version_name",
    "description",
    "author",
    "developer",
    "homepage_url",
    "default_locale",
    "icons",
    "background",
    "content_scripts",
    "permissions",
    "optional_permissions",
    "host_permissions",
    "optional_host_permissions",
    "web_accessible_resources",
    "browser_specific_settings",
    "applications",
    "minimum_chrome_version",
    "key",
    "update_url",
    "$schema",
];

/// The permissions of functions that exist.
const KNOWN_PERMISSIONS: [&str; 3] = ["alarms", "storage", "unlimitedStorage"];

#[derive(Clone, Debug)]
pub struct Manifest {
    /// The manifest after its messages are filled in, for `runtime.getManifest`.
    pub json: Value,
    pub version: u8,
    pub name: String,
    pub extension_version: String,
    pub description: String,
    pub id: Option<String>,
    pub background: Option<Background>,
    /// Whether the background page must stay open, also when it has nothing to do.
    pub is_persistent: bool,
    pub content_scripts: Vec<ContentScript>,
    pub permissions: BTreeSet<String>,
    pub hosts: Vec<MatchPattern>,
    pub web_accessible: Vec<WebAccessible>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Background {
    Page(String),
    Scripts { files: Vec<String>, module: bool },
}

#[derive(Clone, Debug)]
pub struct ContentScript {
    pub js: Vec<String>,
    pub css: Vec<String>,
    pub run_at: RunAt,
    pub filter: DocumentFilter,
}

/// Files that pages of the web may load.
#[derive(Clone, Debug)]
pub struct WebAccessible {
    resources: Vec<String>,
    matches: Vec<MatchPattern>,
}

impl WebAccessible {
    pub fn allows(&self, path: &str, page: &Url) -> bool {
        let path = path.trim_start_matches('/');
        self.matches.iter().any(|pattern| pattern.matches(page)) &&
            self.resources
                .iter()
                .any(|glob| matches_glob(glob.trim_start_matches('/'), path, false))
    }
}

impl Manifest {
    pub(crate) fn parse(json: Value, warnings: &mut Vec<String>) -> Result<Self, LoadError> {
        let error = |text: &str| Err(LoadError(text.to_owned()));
        let Some(root) = json.as_object() else {
            return error("manifest.json must contain an object");
        };
        let version = match root.get("manifest_version").and_then(Value::as_u64) {
            Some(version @ (2 | 3)) => version as u8,
            Some(_) => return error("Only manifest versions 2 and 3 are supported"),
            None => return error("manifest_version is missing"),
        };
        let text = |key: &str| root.get(key).and_then(Value::as_str).unwrap_or_default();
        if text("name").trim().is_empty() {
            return error("name is missing");
        }
        if !is_version(text("version")) {
            return error("version must consist of 1 to 4 numbers with dots between them");
        }

        let mut reader = Reader { warnings };
        for key in root.keys() {
            if !KNOWN_KEYS.contains(&key.as_str()) {
                reader.warn(format!("{key} is not supported"));
            }
        }

        let mut permissions = BTreeSet::new();
        let mut hosts = Vec::new();
        for permission in reader.strings(root, "permissions") {
            if KNOWN_PERMISSIONS.contains(&permission.as_str()) {
                permissions.insert(permission);
            } else if let Ok(pattern) = permission.parse() &&
                version == 2 &&
                is_for_extensions(&permission)
            {
                hosts.push(pattern);
            } else {
                reader.warn(format!("The permission {permission} is not supported"));
            }
        }
        if version == 3 {
            hosts.extend(reader.patterns(root, "host_permissions"));
        }

        Ok(Self {
            version,
            name: text("name").to_owned(),
            extension_version: text("version").to_owned(),
            description: text("description").to_owned(),
            id: reader.id(root),
            background: reader.background(root),
            is_persistent: version == 2 &&
                root.get("background")
                    .is_some_and(|background| background["persistent"] != false),
            content_scripts: reader.content_scripts(root),
            permissions,
            hosts,
            web_accessible: reader.web_accessible(root, version),
            json,
        })
    }
}

fn is_for_extensions(pattern: &str) -> bool {
    pattern == "<all_urls>" ||
        pattern.split_once("://").is_some_and(|(scheme, _)| {
            ["*", "http", "https", "ws", "wss", "ftp", "file"].contains(&scheme)
        })
}

fn is_version(version: &str) -> bool {
    let parts: Vec<_> = version.split('.').collect();
    parts.len() <= 4 &&
        parts.iter().all(|part| {
            (1..=9).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// The two forms that Firefox accepts: `name@place`, or a UUID in braces.
fn is_id(id: &str) -> bool {
    let plain = |text: &str| {
        text.bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._".contains(&byte))
    };
    let is_uuid = id
        .strip_prefix('{')
        .and_then(|id| id.strip_suffix('}'))
        .is_some_and(|id| id.len() == 36 && uuid::Uuid::parse_str(id).is_ok());
    let is_name = id
        .split_once('@')
        .is_some_and(|(name, place)| plain(name) && plain(place) && !place.is_empty());
    id.len() <= 80 && (is_uuid || is_name)
}

/// Reads optional parts. A part with a mistake is left out with a warning, as in other browsers.
struct Reader<'a> {
    warnings: &'a mut Vec<String>,
}

impl Reader<'_> {
    fn warn(&mut self, warning: String) {
        self.warnings.push(warning);
    }

    fn strings(&mut self, object: &Map<String, Value>, key: &str) -> Vec<String> {
        let Some(value) = object.get(key) else {
            return Vec::new();
        };
        let Some(items) = value.as_array() else {
            self.warn(format!("{key} must be a list"));
            return Vec::new();
        };
        let mut strings = Vec::new();
        for item in items {
            match item.as_str() {
                Some(item) => strings.push(item.to_owned()),
                None => self.warn(format!("{key} contains {item}, which is not a text")),
            }
        }
        strings
    }

    fn patterns(&mut self, object: &Map<String, Value>, key: &str) -> Vec<MatchPattern> {
        let mut patterns = Vec::new();
        for pattern in self.strings(object, key) {
            match pattern.parse() {
                // The pages of the browser and of other extensions are not for extensions.
                Ok(parsed) if is_for_extensions(&pattern) => patterns.push(parsed),
                _ => self.warn(format!("{key}: {pattern} is not a valid match pattern")),
            }
        }
        patterns
    }

    fn id(&mut self, root: &Map<String, Value>) -> Option<String> {
        let id = ["browser_specific_settings", "applications"]
            .iter()
            .find_map(|key| root.get(*key)?.get("gecko")?.get("id")?.as_str())?;
        if !is_id(id) {
            self.warn(format!("{id} is not a valid id"));
            return None;
        }
        Some(id.to_owned())
    }

    fn background(&mut self, root: &Map<String, Value>) -> Option<Background> {
        let background = root.get("background")?;
        let Some(background) = background.as_object() else {
            self.warn("background must be an object".into());
            return None;
        };
        if let Some(page) = background.get("page").and_then(Value::as_str) {
            return Some(Background::Page(page.to_owned()));
        }
        let mut files = self.strings(background, "scripts");
        if files.is_empty() {
            // A service worker script works as an ordinary script of the background page.
            files.extend(
                background
                    .get("service_worker")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            );
        }
        if files.is_empty() {
            self.warn("background names no page and no script".into());
            return None;
        }
        Some(Background::Scripts {
            files,
            module: background.get("type").and_then(Value::as_str) == Some("module"),
        })
    }

    fn content_scripts(&mut self, root: &Map<String, Value>) -> Vec<ContentScript> {
        let Some(entries) = root.get("content_scripts") else {
            return Vec::new();
        };
        let Some(entries) = entries.as_array() else {
            self.warn("content_scripts must be a list".into());
            return Vec::new();
        };
        entries
            .iter()
            .filter_map(|entry| self.content_script(entry))
            .collect()
    }

    fn content_script(&mut self, entry: &Value) -> Option<ContentScript> {
        let Some(entry) = entry.as_object() else {
            self.warn("content_scripts contains an entry that is not an object".into());
            return None;
        };
        // Such a script would run without the protection of its own world.
        if entry.get("world").is_some_and(|world| world != "ISOLATED") {
            self.warn("content_scripts: only the world ISOLATED is supported".into());
            return None;
        }
        let run_at = match entry.get("run_at").map(|run_at| run_at.as_str()) {
            None | Some(Some("document_idle")) => RunAt::DocumentIdle,
            Some(Some("document_start")) => RunAt::DocumentStart,
            Some(Some("document_end")) => RunAt::DocumentEnd,
            _ => {
                self.warn("content_scripts: run_at is not valid".into());
                RunAt::DocumentIdle
            },
        };
        let flag = |key: &str| entry.get(key) == Some(&Value::Bool(true));
        let excluded = entry
            .get("exclude_matches")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let filter = DocumentFilter {
            matches: self.patterns(entry, "matches"),
            exclude_matches: self.patterns(entry, "exclude_matches"),
            include_globs: self.strings(entry, "include_globs"),
            exclude_globs: self.strings(entry, "exclude_globs"),
            all_frames: flag("all_frames"),
            match_about_blank: flag("match_about_blank"),
        };
        if filter.matches.is_empty() {
            self.warn("content_scripts: an entry has no valid match pattern".into());
            return None;
        }
        // Without all exceptions, the script would run on a site that it must leave alone.
        if filter.exclude_matches.len() != excluded {
            self.warn("content_scripts: an entry with an invalid exception is left out".into());
            return None;
        }
        Some(ContentScript {
            js: self.strings(entry, "js"),
            css: self.strings(entry, "css"),
            run_at,
            filter,
        })
    }

    fn web_accessible(&mut self, root: &Map<String, Value>, version: u8) -> Vec<WebAccessible> {
        if version == 2 {
            let resources = self.strings(root, "web_accessible_resources");
            return vec![WebAccessible {
                resources,
                matches: vec![MatchPattern::All],
            }];
        }
        let entries = root
            .get("web_accessible_resources")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut accessible = Vec::new();
        for entry in &entries {
            let Some(entry) = entry.as_object() else {
                self.warn("web_accessible_resources must contain objects".into());
                continue;
            };
            accessible.push(WebAccessible {
                resources: self.strings(entry, "resources"),
                matches: self.patterns(entry, "matches"),
            });
        }
        accessible
    }
}
