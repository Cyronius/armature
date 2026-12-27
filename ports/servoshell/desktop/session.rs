/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::rc::Rc;

use serde::Serialize;
use serde_json::Value;
use url::Url;

use super::chrome::web_url;
use crate::running_app_state::RunningAppState;
use crate::window::{PlatformWindow, TopLevelWebViewCreationRequest};

const MAX_HISTORY_EACH_WAY: usize = 50;

#[derive(Clone, PartialEq, Serialize)]
pub(crate) struct SavedTab {
    pub(crate) url: Url,
    pub(crate) past: Vec<Url>,
    pub(crate) future: Vec<Url>,
    /// The last title of the page, which names the tab until it loads again.
    pub(crate) title: Option<String>,
}

fn session_url(input: &str) -> Option<Url> {
    if input.len() > super::chrome::ADDRESS_LIMIT {
        return None;
    }
    match input {
        "servo:newtab" | "servo:newtab#settings" | "about:blank" => Url::parse(input).ok(),
        _ => web_url(input).or_else(|| {
            // Only the person can open a file of this computer, a web page cannot.
            Url::parse(input).ok().filter(|url| url.scheme() == "file")
        }),
    }
}

/// The address of a tab that can be opened again, unless it is an empty one.
pub(super) fn reopenable_url(input: &str) -> Option<Url> {
    session_url(input).filter(|url| matches!(url.scheme(), "http" | "https" | "file"))
}

impl SavedTab {
    pub(crate) fn from_history(entries: &[Url], current: usize) -> Option<Self> {
        let url = session_url(entries.get(current)?.as_str())?;
        let start = current.saturating_sub(MAX_HISTORY_EACH_WAY);
        let past = entries[start..current]
            .iter()
            .filter_map(|url| session_url(url.as_str()))
            .collect();
        let future = entries[current + 1..]
            .iter()
            .take(MAX_HISTORY_EACH_WAY)
            .filter_map(|url| session_url(url.as_str()))
            .collect();
        Some(Self {
            url,
            past,
            future,
            title: None,
        })
    }

    pub(super) fn read(value: &Value) -> Option<Self> {
        // Earlier profiles stored only the current URL of each tab.
        let url = session_url(value.as_str().or_else(|| value["url"].as_str())?)?;
        let urls = |key: &str| {
            let items = value
                .get(key)
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let start = if key == "past" {
                items.len().saturating_sub(MAX_HISTORY_EACH_WAY)
            } else {
                0
            };
            items[start..]
                .iter()
                .take(MAX_HISTORY_EACH_WAY)
                .filter_map(|item| session_url(item.as_str()?))
                .collect()
        };
        Some(Self {
            url,
            past: urls("past"),
            future: urls("future"),
            title: value["title"]
                .as_str()
                .map(|title| title.chars().take(300).collect()),
        })
    }
}

/// The arrangement of a window's tabs without the tabs that are not saved. It counts tabs by
/// their place, and the interface drops one that does not match the tabs that come back.
pub(crate) fn lines_of_kept_tabs(mut lines: Value, kept: &[bool]) -> Value {
    let Some(tabs) = lines["tabs"].as_array().cloned() else {
        return lines;
    };
    if tabs.len() != kept.len() {
        return lines;
    }
    let new_place = |at: usize| kept[..at].iter().filter(|kept| **kept).count();
    // A tab whose opener is gone hangs from the opener's own opener.
    let parent = |tab: &Value| {
        let mut at = tab["p"].as_i64();
        for _ in 0..tabs.len() {
            let place = at.and_then(|at| usize::try_from(at).ok());
            match place.filter(|place| *place < tabs.len()) {
                Some(place) if kept[place] => return new_place(place) as i64,
                Some(place) => at = tabs[place]["p"].as_i64(),
                None => return -1,
            }
        }
        -1
    };
    let left: Vec<_> = tabs
        .iter()
        .zip(kept)
        .filter(|(_, kept)| **kept)
        .map(|(tab, _)| {
            let mut tab = tab.clone();
            tab["p"] = parent(&tab).into();
            tab
        })
        .collect();
    lines["tabs"] = left.into();
    lines
}

#[derive(Clone, PartialEq, Serialize)]
pub(crate) struct SavedWindow {
    pub(crate) tabs: Vec<Rc<SavedTab>>,
    pub(crate) selected: usize,
    /// How the window's interface arranged its tabs into lines, kept as the interface gave it.
    pub(crate) lines: Value,
}

impl SavedWindow {
    fn read(items: &[Value], selected: usize) -> Option<Self> {
        let mut tabs = Vec::new();
        let mut active = 0;
        for (index, item) in items.iter().enumerate() {
            if let Some(tab) = SavedTab::read(item) {
                if index <= selected {
                    active = tabs.len();
                }
                tabs.push(Rc::new(tab));
            }
        }
        (!tabs.is_empty()).then_some(Self {
            tabs,
            selected: active,
            lines: Value::Null,
        })
    }

    pub(crate) fn read_session(value: &Value) -> Vec<Self> {
        let Some(items) = value.as_array() else {
            return Vec::new();
        };
        if items.iter().any(Value::is_string) {
            return Self::read(items, 0).into_iter().collect();
        }
        items
            .iter()
            .filter_map(|window| {
                let mut saved = Self::read(
                    window["tabs"].as_array()?,
                    window["selected"].as_u64().unwrap_or(0) as usize,
                )?;
                saved.lines = window["lines"].clone();
                Some(saved)
            })
            .collect()
    }

    pub(crate) fn open(self, state: &Rc<RunningAppState>, platform: Rc<dyn PlatformWindow>) {
        let lines = self.lines;
        let at = self.selected.min(self.tabs.len().saturating_sub(1));
        let Some(selected) = self.tabs.get(at).cloned() else {
            return;
        };
        // The first tab of a window is shown at once, and only a tab that is shown loads its page.
        let window = state.open_window(
            platform,
            TopLevelWebViewCreationRequest::Restored(selected),
            false,
        );
        let selected = window.active_webview().map(|view| view.id());
        if let Some(headed) = window.platform_window().as_headed_window() &&
            let Some(chrome) = headed.chrome().as_ref()
        {
            chrome.lines.replace(lines);
        }
        for (index, tab) in self.tabs.into_iter().enumerate() {
            if index == at {
                continue;
            }
            let view = window.create_toplevel_webview(
                state.clone(),
                TopLevelWebViewCreationRequest::Restored(tab),
            );
            if index < at {
                window
                    .webview_collection
                    .borrow_mut()
                    .move_before(view.id(), selected);
            }
        }
        window.activate_webview_by_index(at);
        window.webview_collection.borrow_mut().forget_earlier_tabs();
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn arrangement_follows_the_tabs_that_are_kept() {
        let lines = json!({"groups":[{"name":"Work"},{"name":"Trip"}],
            "tabs":[{"g":0,"p":-1},{"g":0,"p":0},{"g":0,"p":1},{"g":1,"p":-1},{"g":1,"p":3}]});
        let kept = lines_of_kept_tabs(lines.clone(), &[true, false, true, true, true]);
        assert_eq!(
            kept["tabs"],
            json!([{"g":0,"p":-1},{"g":0,"p":0},{"g":1,"p":-1},{"g":1,"p":2}])
        );
        assert_eq!(kept["groups"], lines["groups"]);
        assert_eq!(lines_of_kept_tabs(lines.clone(), &[true]), lines);
        assert_eq!(lines_of_kept_tabs(Value::Null, &[]), Value::Null);
    }

    #[test]
    fn an_endless_address_is_not_kept() {
        let long = format!("https://example.org/?{}", "a".repeat(70_000));
        assert!(session_url(&long).is_none());
        let entries = [
            Url::parse(&long).unwrap(),
            Url::parse("https://example.org/").unwrap(),
        ];
        let tab = SavedTab::from_history(&entries, 1).unwrap();
        assert_eq!(
            (tab.url.as_str(), tab.past.len()),
            ("https://example.org/", 0)
        );
    }

    #[test]
    fn reads_legacy_urls_and_preserves_selection_after_filtering() {
        let old = SavedWindow::read_session(&json!([
            "https://user:secret@example.org/a",
            "data:text/plain,private"
        ]));
        assert_eq!(old.len(), 1);
        assert_eq!(old[0].tabs.len(), 1);
        assert_eq!(old[0].tabs[0].url.as_str(), "https://example.org/a");

        let windows = SavedWindow::read_session(&json!([
            {"tabs":[{"url":"javascript:void 0"},{"url":"servo:newtab"},
                {"url":"https://example.org/b","past":["https://example.org/a"],
                 "future":["data:text/plain,private","https://example.org/c"]}], "selected":2},
            {"tabs":[{"url":"file:///C:/notes.html"}],"selected":0}
        ]));
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[1].tabs[0].url.path(), "/C:/notes.html");
        assert_eq!(windows[0].selected, 1);
        let active = &windows[0].tabs[1];
        assert_eq!(active.past[0].path(), "/a");
        assert_eq!(active.future.len(), 1);
        assert_eq!(active.future[0].path(), "/c");
        let round_trip = SavedWindow::read_session(&json!(windows));
        assert!(windows == round_trip);
    }
}
