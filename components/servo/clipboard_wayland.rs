/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::sync::OnceLock;

use embedder_traits::ClipboardData;
use image::{ImageFormat, ImageReader};
use wl_clipboard_rs::copy::{self, MimeSource, Options, Source};
use wl_clipboard_rs::paste::{self, ClipboardType, MimeType, Seat};

// <https://w3c.github.io/clipboard-apis/#os-specific-custom-map-name>
const CUSTOM_MAP_TYPE: &str = r#"application/web;type="custom/formatmap""#;
const CUSTOM_TYPE_PREFIX: &str = r#"application/web;type="custom/format"#;
const CUSTOM_FORMAT_LIMIT: usize = 100;
const STANDARD_TYPES: &[&str] = &[
    "text/plain",
    "text/html",
    "image/png",
    "image/svg+xml",
    "text/uri-list",
];

pub(super) fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| wl_clipboard_rs::utils::is_primary_selection_supported().is_ok())
}

fn try_read(mime_type: &str, limit: u64) -> Result<Option<Vec<u8>>, String> {
    let (pipe, _) = match paste::get_contents(
        ClipboardType::Regular,
        Seat::Unspecified,
        MimeType::Specific(mime_type),
    ) {
        Ok(result) => result,
        Err(paste::Error::ClipboardEmpty | paste::Error::NoMimeType | paste::Error::NoSeats) => {
            return Ok(None);
        },
        Err(error) => return Err(error.to_string()),
    };
    let mut data = Vec::new();
    pipe.take(limit)
        .read_to_end(&mut data)
        .map_err(|error| error.to_string())?;
    Ok(Some(data))
}

fn offered_types() -> Result<Vec<String>, String> {
    match paste::get_mime_types_ordered(ClipboardType::Regular, Seat::Unspecified) {
        Ok(types) => Ok(types),
        Err(paste::Error::ClipboardEmpty | paste::Error::NoSeats) => Ok(Vec::new()),
        Err(error) => Err(error.to_string()),
    }
}

fn get_plain_text(mime_types: &[String]) -> Result<Option<Vec<u8>>, String> {
    // The generic Wayland text selector accepts HTML, SVG, and other text-based
    // representations. Only request native formats that actually carry plain text.
    let priorities = [
        "text/plain;charset=utf-8",
        "UTF8_STRING",
        "text/plain",
        "TEXT",
        "STRING",
    ];
    let native_type = priorities.iter().find_map(|preferred| {
        mime_types
            .iter()
            .find(|offered| offered.eq_ignore_ascii_case(preferred))
    });
    let Some(native_type) = native_type else {
        return Ok(None);
    };
    Ok(try_read(native_type, u64::MAX)?.map(|bytes| {
        if native_type == "STRING" {
            bytes
                .into_iter()
                .map(char::from)
                .collect::<String>()
                .into_bytes()
        } else {
            bytes
        }
    }))
}

pub(super) fn get_text() -> Result<String, String> {
    Ok(get_plain_text(&offered_types()?)?
        .map(|text| String::from_utf8_lossy(&text).into_owned())
        .unwrap_or_default())
}

pub(super) fn get_data() -> Result<ClipboardData, String> {
    let mime_types = offered_types()?;
    let mut data = Vec::new();
    if let Some(bytes) = get_plain_text(&mime_types)? {
        data.push(("text/plain".to_owned(), bytes));
    }
    for native_type in &mime_types {
        let base_type = native_type.split(';').next().unwrap_or(native_type);
        let Some(format) = STANDARD_TYPES
            .iter()
            .copied()
            .find(|format| *format != "text/plain" && format.eq_ignore_ascii_case(base_type))
        else {
            continue;
        };
        if !data.iter().any(|(existing, _)| existing == format) &&
            let Some(bytes) = try_read(native_type, u64::MAX)?
        {
            data.push((format.to_owned(), bytes));
        }
    }

    if mime_types
        .iter()
        .any(|mime_type| mime_type == CUSTOM_MAP_TYPE) &&
        let Some(map) = try_read(CUSTOM_MAP_TYPE, 1024 * 1024 + 1)? &&
        map.len() <= 1024 * 1024 &&
        let Ok(custom) = serde_json::from_slice::<BTreeMap<String, String>>(&map)
    {
        for (format, native_type) in custom.into_iter().take(CUSTOM_FORMAT_LIMIT) {
            let Some(slot) = native_type
                .strip_prefix(CUSTOM_TYPE_PREFIX)
                .and_then(|suffix| suffix.strip_suffix('"'))
            else {
                continue;
            };
            if !slot
                .parse::<usize>()
                .is_ok_and(|value| value < CUSTOM_FORMAT_LIMIT) ||
                !mime_types.contains(&native_type)
            {
                continue;
            }
            if let Some(bytes) = try_read(&native_type, u64::MAX)? {
                data.push((format!("web {format}"), bytes));
            }
        }
    }
    Ok(data)
}

pub(super) fn set_data(data: ClipboardData, validate_png: bool) -> Result<(), String> {
    let mut sources = Vec::new();
    let mut plain_text = None;
    let mut custom = BTreeMap::new();
    for (format, mut bytes) in data {
        let mime_type = if let Some(mime) = format.strip_prefix("web ") {
            if custom.len() == CUSTOM_FORMAT_LIMIT {
                return Err("Too many custom clipboard formats.".to_owned());
            }
            let native_type = format!(r#"{CUSTOM_TYPE_PREFIX}{}""#, custom.len());
            custom.insert(mime.to_owned(), native_type.clone());
            copy::MimeType::Specific(native_type)
        } else {
            if !STANDARD_TYPES.contains(&format.as_str()) {
                if validate_png {
                    return Err(format!("Unsupported clipboard format {format}."));
                }
                // A DOM copy event can supply representations that have no
                // native clipboard format. Keep the other representations.
                continue;
            }
            if format == "image/png" && validate_png {
                // Validate and re-encode script-supplied native image data.
                let image = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png)
                    .decode()
                    .map_err(|error| error.to_string())?;
                let mut encoded = Cursor::new(Vec::new());
                image
                    .write_to(&mut encoded, ImageFormat::Png)
                    .map_err(|error| error.to_string())?;
                bytes = encoded.into_inner();
            }
            if format == "text/plain" {
                plain_text = Some(MimeSource {
                    mime_type: copy::MimeType::Text,
                    source: Source::Bytes(bytes.into_boxed_slice()),
                });
                continue;
            }
            copy::MimeType::Specific(format)
        };
        sources.push(MimeSource {
            mime_type,
            source: Source::Bytes(bytes.into_boxed_slice()),
        });
    }
    if !custom.is_empty() {
        let map = serde_json::to_vec(&custom).map_err(|error| error.to_string())?;
        sources.push(MimeSource {
            mime_type: copy::MimeType::Specific(CUSTOM_MAP_TYPE.to_owned()),
            source: Source::Bytes(map.into_boxed_slice()),
        });
    }
    if sources.is_empty() && plain_text.is_none() {
        return copy::clear(copy::ClipboardType::Regular, copy::Seat::All)
            .map_err(|error| error.to_string());
    }
    let mut options = Options::new();
    if let Some(plain_text) = plain_text {
        // Use the plain-text payload for aliases when HTML is present too.
        sources.insert(0, plain_text);
    } else {
        options.omit_additional_text_mime_types(true);
    }
    options
        .copy_multi(sources)
        .map_err(|error| error.to_string())
}
