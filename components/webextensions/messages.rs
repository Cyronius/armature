/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::BTreeMap;

use serde_json::Value;

/// The translated texts of an extension, from its `_locales` folder.
///
/// The placeholders with names are already filled in. What remains is `$1` to `$9` for the
/// arguments of a call, and `$$` for a dollar sign.
#[derive(Clone, Debug, Default)]
pub struct Messages {
    texts: BTreeMap<String, String>,
}

impl Messages {
    /// `read` gives the content of a file of the extension.
    pub(crate) fn load(
        locale: &str,
        default_locale: Option<&str>,
        read: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let mut messages = Self::default();
        // The folder names come from the extension only if they are plain names.
        let is_name = |name: &&str| {
            name.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        };
        let locale = locale.replace('-', "_");
        let language = locale.split('_').next().unwrap_or_default();
        // The better the language fits, the later it is read.
        let locales = [default_locale.unwrap_or_default(), language, &locale];
        if default_locale.is_some() {
            for locale in locales
                .iter()
                .filter(|name| !name.is_empty())
                .filter(|name| is_name(name))
            {
                if let Some(text) = read(&format!("_locales/{locale}/messages.json")) &&
                    let Ok(json) = serde_json::from_str(&text)
                {
                    messages.add(&json);
                }
            }
        }
        messages
    }

    fn add(&mut self, json: &Value) {
        for (name, entry) in json.as_object().into_iter().flatten() {
            let Some(message) = entry["message"].as_str() else {
                continue;
            };
            let placeholders = entry["placeholders"].as_object();
            let text = fill_named(message, |name| {
                placeholders?
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(name))?
                    .1["content"]
                    .as_str()
            });
            self.texts.insert(name.to_lowercase(), text);
        }
    }

    /// Add a text that the browser defines, such as `@@extension_id`.
    pub fn add_predefined(&mut self, name: &str, text: &str) {
        self.texts.insert(name.to_owned(), text.replace('$', "$$"));
    }

    /// All texts by their names in lower case, for `i18n.getMessage`.
    pub fn texts(&self) -> &BTreeMap<String, String> {
        &self.texts
    }

    /// A text without arguments.
    pub fn get(&self, name: &str) -> Option<String> {
        let text = self.texts.get(&name.to_lowercase())?;
        let mut result = String::with_capacity(text.len());
        let mut characters = text.chars().peekable();
        while let Some(character) = characters.next() {
            match (character, characters.peek()) {
                ('$', Some('$')) => {
                    characters.next();
                    result.push('$');
                },
                ('$', Some('1'..='9')) => {
                    characters.next();
                },
                _ => result.push(character),
            }
        }
        Some(result)
    }

    /// Replace each `__MSG_name__` in a text. An unknown name stays as it is.
    pub fn localize_text(&self, text: &str) -> String {
        const START: &str = "__MSG_";
        let mut result = String::with_capacity(text.len());
        let mut rest = text;
        while let Some((before, after)) = rest.split_once(START) {
            result.push_str(before);
            let known = after
                .split_once("__")
                .and_then(|(name, after)| Some((self.get(name)?, after)));
            match known {
                Some((message, after)) => {
                    result.push_str(&message);
                    rest = after;
                },
                None => {
                    result.push_str(START);
                    rest = after;
                },
            }
        }
        result.push_str(rest);
        result
    }

    pub(crate) fn localize(&self, value: &mut Value) {
        match value {
            Value::String(text) => *text = self.localize_text(text),
            Value::Array(items) => items.iter_mut().for_each(|item| self.localize(item)),
            Value::Object(items) => items.values_mut().for_each(|item| self.localize(item)),
            _ => {},
        }
    }
}

/// Replace each `$name$` by the content of its placeholder, or by nothing.
fn fill_named<'a>(message: &str, content: impl Fn(&str) -> Option<&'a str>) -> String {
    let mut result = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(start) = rest.find('$') {
        result.push_str(&rest[..start]);
        rest = &rest[start + 1..];
        if let Some(after) = rest.strip_prefix('$') {
            result.push_str("$$");
            rest = after;
            continue;
        }
        let named = rest.split_once('$').filter(|(name, _)| {
            !name.is_empty() &&
                name.bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"_@".contains(&byte))
        });
        match named {
            Some((name, after)) => {
                result.push_str(content(name).unwrap_or_default());
                rest = after;
            },
            None => result.push('$'),
        }
    }
    result.push_str(rest);
    result
}
