/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reads browser extensions from a folder. It contains no engine code and gives no access by itself.
//!
//! See `docs/armature/webextensions.md`.

use std::fmt;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;
use uuid::Uuid;

mod manifest;
mod messages;

pub use manifest::{Background, ContentScript, Manifest, WebAccessible};
pub use messages::Messages;

/// Why an extension cannot be used, in words for the user.
#[derive(Debug)]
pub struct LoadError(pub String);

impl fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

pub struct Extension {
    pub id: String,
    pub manifest: Manifest,
    pub messages: Messages,
    /// Parts of the manifest that are not understood or not supported.
    pub warnings: Vec<String>,
    folder: PathBuf,
}

impl Extension {
    /// `locale` is the language of the browser, such as `en-US`.
    pub fn load_folder(folder: &Path, locale: &str) -> Result<Self, LoadError> {
        let folder = folder
            .canonicalize()
            .map_err(|error| LoadError(format!("The folder does not open: {error}")))?;
        let text = read_text(&folder, "manifest.json")
            .map_err(|error| LoadError(format!("manifest.json does not open: {error}")))?;
        let mut json: Value = serde_json::from_str(&without_comments(&text))
            .map_err(|error| LoadError(format!("manifest.json is not valid JSON: {error}")))?;

        let mut warnings = Vec::new();
        let default_locale = json["default_locale"].as_str().map(str::to_owned);
        let messages = Messages::load(locale, default_locale.as_deref(), |path| {
            read_text(&folder, path)
                .ok()
                .map(|text| without_comments(&text))
        });
        messages.localize(&mut json);

        let manifest = Manifest::parse(json, &mut warnings)?;
        let id = manifest.id.clone().unwrap_or_else(|| {
            let path = folder.to_string_lossy();
            let name = Uuid::new_v5(&Uuid::NAMESPACE_URL, path.as_bytes());
            format!("{name}@temporary-addon")
        });
        Ok(Self {
            id,
            manifest,
            messages,
            warnings,
            folder,
        })
    }

    /// Read a file of the extension. A path never leads out of the folder.
    pub fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        std::fs::read(inner_file(&self.folder, path)?)
    }

    /// Read a script or a style sheet.
    pub fn read_text(&self, path: &str) -> std::io::Result<String> {
        read_text(&self.folder, path)
    }
}

fn read_text(folder: &Path, path: &str) -> std::io::Result<String> {
    let bytes = std::fs::read(inner_file(folder, path)?)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
}

/// The place of a file in a folder, also when links are followed.
fn inner_file(folder: &Path, path: &str) -> std::io::Result<PathBuf> {
    let refused = || std::io::Error::new(std::io::ErrorKind::PermissionDenied, "outside");
    let path = Path::new(path.trim_start_matches('/'));
    // A colon names a drive or a hidden stream on Windows.
    let is_plain = path.components().all(|part| match part {
        Component::Normal(name) => !name.to_string_lossy().contains([':', '\\']),
        Component::CurDir => true,
        _ => false,
    });
    if !is_plain {
        return Err(refused());
    }
    let file = folder.join(path).canonicalize()?;
    if !file.starts_with(folder) || !file.is_file() {
        return Err(refused());
    }
    Ok(file)
}

/// Remove the lines that are only a `//` comment, which browsers accept in these files.
fn without_comments(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.trim_start().starts_with("//") {
                ""
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
