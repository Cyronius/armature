/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::rc::Rc;

use serde::Serialize;
use serde_json::{Value, json};
use url::Url;

use super::chrome::web_url;
use crate::running_app_state::RunningAppState;
use crate::window::{PlatformWindow, TopLevelWebViewCreationRequest};

const MAX_HISTORY_EACH_WAY: usize = 50;

/// How a tab closed, so that it can go back to its place.
#[derive(Clone, Default, PartialEq, Serialize)]
pub(crate) struct ClosedAs {
    /// Its place in the window.
    pub(crate) at: usize,
    /// The number that the tabs which closed together share, or 0.
    pub(crate) batch: u64,
    /// Whether it was the tab in front.
    pub(crate) front: bool,
    /// The name, the colour and the key of its group.
    pub(crate) group: Option<Value>,
}

impl ClosedAs {
    fn read(value: &Value) -> Option<Self> {
        let at = value["at"].as_u64()?;
        Some(Self {
            at: at.try_into().ok()?,
            batch: value["batch"].as_u64().unwrap_or(0),
            front: value["front"] == true,
            group: value["group"]
                .is_object()
                .then(|| short_group(&value["group"])),
        })
    }
}

fn short_group(group: &Value) -> Value {
    let short = |key: &str| -> String {
        let text = group[key].as_str().unwrap_or_default();
        text.chars().take(60).collect()
    };
    let mut kept = json!({"name": short("name"), "colour": short("colour")});
    if group["key"].is_string() {
        kept["key"] = short("key").into();
    }
    kept
}

/// The group of a tab in an arrangement, unless nobody put the tab in one.
pub(crate) fn group_of(lines: &Value, tab: &str) -> Option<Value> {
    let entry = lines["tabs"]
        .as_array()?
        .iter()
        .find(|entry| entry["id"] == tab)?;
    let group = lines["groups"].get(entry["g"].as_u64()? as usize)?;
    (group["plain"] != true).then(|| short_group(group))
}

#[derive(Clone, PartialEq, Serialize)]
pub(crate) struct SavedTab {
    pub(crate) url: Url,
    pub(crate) past: Vec<Url>,
    pub(crate) future: Vec<Url>,
    /// The last title of the page, which names the tab until it loads again.
    pub(crate) title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) closed: Option<ClosedAs>,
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
            closed: None,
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
            closed: ClosedAs::read(&value["closed"]),
        })
    }
}

/// The arrangement of the tabs that a window has now, which can be other tabs than the ones that
/// the interface arranged last. `kept` says which of them are saved. The result counts by place.
pub(crate) fn lines_of_tabs(lines: Value, ids: &[String], kept: &[bool]) -> Value {
    let Some(entries) = lines["tabs"].as_array() else {
        return lines;
    };
    let places: HashMap<&str, usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(place, entry)| Some((entry["id"].as_str()?, place)))
        .collect();
    // An arrangement that came from the profile has no tab ids until the interface takes it up.
    if places.len() != entries.len() {
        return lines_of_kept_tabs(lines, kept);
    }
    let now: HashMap<&str, usize> = ids
        .iter()
        .zip(kept)
        .filter(|(_, kept)| **kept)
        .enumerate()
        .map(|(place, (id, _))| (id.as_str(), place))
        .collect();
    let parent = |entry: &Value| {
        let mut above = entry["p"].as_i64();
        for _ in 0..entries.len() {
            let Some(entry) = above
                .and_then(|above| usize::try_from(above).ok())
                .and_then(|above| entries.get(above))
            else {
                break;
            };
            if let Some(place) = entry["id"].as_str().and_then(|id| now.get(id)) {
                return *place as i64;
            }
            above = entry["p"].as_i64();
        }
        -1
    };
    let plain = lines["groups"]
        .as_array()
        .and_then(|groups| groups.iter().position(|group| group["plain"] == true));
    let mut last = json!(0);
    let mut tabs = Vec::with_capacity(now.len());
    for (id, _) in ids.iter().zip(kept).filter(|(_, kept)| **kept) {
        let entry = places.get(id.as_str()).map(|place| &entries[*place]);
        let group = match (entry, plain) {
            (Some(entry), _) => entry["g"].clone(),
            (None, Some(plain)) => json!(plain),
            (None, None) => last,
        };
        tabs.push(json!({"g": group, "p": entry.map_or(-1, parent)}));
        last = group;
    }
    let mut lines = lines;
    lines["tabs"] = tabs.into();
    lines
}

fn lines_of_kept_tabs(mut lines: Value, kept: &[bool]) -> Value {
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
    fn read(items: &[Value], selected: usize, lines: Value) -> Option<Self> {
        let mut tabs = Vec::new();
        let mut kept = Vec::new();
        let mut active = 0;
        for (index, item) in items.iter().enumerate() {
            let tab = SavedTab::read(item);
            kept.push(tab.is_some());
            if let Some(tab) = tab {
                if index <= selected {
                    active = tabs.len();
                }
                tabs.push(Rc::new(tab));
            }
        }
        (!tabs.is_empty()).then_some(Self {
            tabs,
            selected: active,
            lines: lines_of_kept_tabs(lines, &kept),
        })
    }

    pub(crate) fn read_session(value: &Value) -> Vec<Self> {
        let Some(items) = value.as_array() else {
            return Vec::new();
        };
        if items.iter().any(Value::is_string) {
            return Self::read(items, 0, Value::Null).into_iter().collect();
        }
        items
            .iter()
            .filter_map(|window| {
                Self::read(
                    window["tabs"].as_array()?,
                    window["selected"].as_u64().unwrap_or(0) as usize,
                    window["lines"].clone(),
                )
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
    fn arrangement_is_right_when_the_tabs_changed_first() {
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        let lines = json!({"groups":[{"name":"","plain":true},{"name":"Trip","colour":"#fff"}],
            "tabs":[{"id":"a","g":0,"p":-1},{"id":"b","g":1,"p":-1},{"id":"c","g":1,"p":1}]});
        // A new tab came in front, and the opener of the last one closed.
        let now = lines_of_tabs(lines.clone(), &ids(&["new", "a", "c"]), &[true; 3]);
        assert_eq!(
            now["tabs"],
            json!([{"g":0,"p":-1},{"g":0,"p":-1},{"g":1,"p":-1}])
        );
        let now = lines_of_tabs(lines.clone(), &ids(&["a", "b", "c"]), &[false, true, true]);
        assert_eq!(now["tabs"], json!([{"g":1,"p":-1},{"g":1,"p":0}]));
        assert_eq!(
            group_of(&lines, "c"),
            Some(json!({"name":"Trip","colour":"#fff"}))
        );
        assert_eq!(group_of(&lines, "a"), None);
    }

    #[test]
    fn a_closed_tab_keeps_its_place_and_group() {
        let saved = json!({"url":"https://example.org/","past":[],"future":[],"title":null,
            "closed":{"at":3,"batch":7,"front":true,"group":{"name":"","colour":"#fff","key":"k1"}}});
        let tab = SavedTab::read(&saved).unwrap();
        assert_eq!(serde_json::to_value(&tab).unwrap(), saved);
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
