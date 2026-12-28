/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use malloc_size_of::MallocSizeOfOps;
use malloc_size_of_derive::MallocSizeOf;
use serde::{Deserialize, Serialize};
use servo_base::id::PipelineId;
use url::Url;

use crate::match_pattern::{MatchPattern, matches_glob};

static USER_CONTENT_MANAGER_ID: AtomicU32 = AtomicU32::new(1);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub struct UserContentManagerId(u32);

impl UserContentManagerId {
    pub fn next() -> Self {
        Self(USER_CONTENT_MANAGER_ID.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Clone, Debug, Default, Deserialize, MallocSizeOf, Serialize)]
pub struct UserContents {
    pub scripts: Vec<UserScript>,
    pub stylesheets: Vec<UserStyleSheet>,
}

impl UserContents {
    pub fn new() -> Self {
        UserContents::default()
    }
}

/// Chooses the documents that a script or style sheet is for.
#[derive(Clone, Debug, Default, Deserialize, MallocSizeOf, Serialize)]
pub struct DocumentFilter {
    pub matches: Vec<MatchPattern>,
    pub exclude_matches: Vec<MatchPattern>,
    /// When not empty, one of these must fit the whole address. `*` stands for any text, `?` for one character.
    pub include_globs: Vec<String>,
    pub exclude_globs: Vec<String>,
    /// Also use frames, not only the document of the tab.
    pub all_frames: bool,
    /// Also use `about:` documents that belong to a site that matches.
    pub match_about_blank: bool,
}

impl DocumentFilter {
    /// `origin` is the serialized origin of the document.
    pub fn applies_to(&self, url: &Url, origin: &str, is_top_level: bool) -> bool {
        if !is_top_level && !self.all_frames {
            return false;
        }
        let creator;
        let url = if url.scheme() == "about" {
            let Some(parsed) = Url::parse(origin).ok().filter(|_| self.match_about_blank) else {
                return false;
            };
            creator = parsed;
            &creator
        } else {
            url
        };
        let any = |patterns: &[MatchPattern]| patterns.iter().any(|pattern| pattern.matches(url));
        let any_glob = |globs: &[String]| {
            globs
                .iter()
                .any(|glob| matches_glob(glob, url.as_str(), true))
        };
        any(&self.matches) &&
            !any(&self.exclude_matches) &&
            (self.include_globs.is_empty() || any_glob(&self.include_globs)) &&
            !any_glob(&self.exclude_globs)
    }
}

/// When a [`UserScript`] runs.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    Deserialize,
    Eq,
    MallocSizeOf,
    Ord,
    PartialEq,
    PartialOrd,
    Serialize,
)]
pub enum RunAt {
    /// Before any script of the page.
    #[default]
    DocumentStart,
    /// When the document is parsed, but its images may still load.
    DocumentEnd,
    /// Soon after that, when the scripts of the page had their turn.
    DocumentIdle,
}

static USER_STYLE_SHEET_ID: AtomicU32 = AtomicU32::new(1);

#[doc(hidden)]
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, MallocSizeOf, PartialEq, Serialize)]
pub struct UserStyleSheetId(u32);

impl UserStyleSheetId {
    fn next() -> Self {
        UserStyleSheetId(USER_STYLE_SHEET_ID.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Clone, Debug, Deserialize, MallocSizeOf, Serialize)]
pub struct UserStyleSheet {
    id: UserStyleSheetId,
    source: String,
    url: Url,
    filter: Option<DocumentFilter>,
    author: bool,
}

impl UserStyleSheet {
    /// Create a new `UserStyleSheet` for the given source and url representing its location. The
    /// `url` can be a local file url.
    pub fn new(source: String, url: Url) -> Self {
        Self {
            id: UserStyleSheetId::next(),
            source,
            url,
            filter: None,
            author: false,
        }
    }

    /// Use this style sheet only in the documents that the filter chooses.
    pub fn for_documents(mut self, filter: DocumentFilter) -> Self {
        self.filter = Some(filter);
        self
    }

    /// Rank this style sheet as the first of the page's own, and not below all of them.
    pub fn as_author(mut self) -> Self {
        self.author = true;
        self
    }

    #[doc(hidden)]
    pub fn is_author(&self) -> bool {
        self.author
    }

    #[doc(hidden)]
    pub fn filter(&self) -> Option<&DocumentFilter> {
        self.filter.as_ref()
    }

    #[doc(hidden)]
    pub fn id(&self) -> UserStyleSheetId {
        self.id
    }

    /// Return a reference to the source string of this `UserStyleSheet`.
    pub fn source(&self) -> &String {
        &self.source
    }

    /// Return the source url of this `UserStyleSheet`.
    pub fn url(&self) -> Url {
        self.url.clone()
    }
}

static USER_SCRIPT_ID: AtomicU32 = AtomicU32::new(1);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, MallocSizeOf, PartialEq, Serialize)]
pub struct UserScriptId(u32);

impl UserScriptId {
    fn next() -> Self {
        UserScriptId(USER_SCRIPT_ID.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UserScript {
    id: UserScriptId,
    script: String,
    source_file: Option<PathBuf>,
    world: Option<String>,
    run_at: RunAt,
    filter: Option<DocumentFilter>,
    has_port: bool,
}

/// Names one document with user scripts, until the document is gone.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub struct UserScriptDocument(#[doc(hidden)] pub PipelineId);

/// Where a message of a [`UserScript`] comes from. The engine writes this and not the script.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UserScriptSource {
    pub document: UserScriptDocument,
    /// The isolated world of the script, or `None` for the page's own world.
    pub world: Option<String>,
    pub url: Url,
    /// The serialized origin of the document.
    pub origin: String,
    pub is_top_level: bool,
}

impl UserScript {
    /// Create a new `UserStyleSheet` for the given source string and an optional `PathBuf` representing
    /// the location of the script on disk.
    pub fn new(script: String, source_file: Option<PathBuf>) -> Self {
        Self {
            id: UserScriptId::next(),
            script,
            source_file,
            world: None,
            run_at: RunAt::default(),
            filter: None,
            has_port: false,
        }
    }

    /// Run this script only in the documents that the filter chooses.
    pub fn for_documents(mut self, filter: DocumentFilter) -> Self {
        self.filter = Some(filter);
        self
    }

    /// Run this script at another time than the start of the document.
    pub fn at(mut self, run_at: RunAt) -> Self {
        self.run_at = run_at;
        self
    }

    #[doc(hidden)]
    pub fn filter(&self) -> Option<&DocumentFilter> {
        self.filter.as_ref()
    }

    /// Give this script a way to reach the embedder. While it runs, the global variable
    /// `armaturePort` holds an object with `postMessage(text)` and `onmessage`.
    pub fn with_port(mut self) -> Self {
        self.has_port = true;
        self
    }

    #[doc(hidden)]
    pub fn has_port(&self) -> bool {
        self.has_port
    }

    /// Returns when this `UserScript` runs.
    pub fn run_at(&self) -> RunAt {
        self.run_at
    }

    /// Run this script apart from the scripts of the page, in the isolated world with this name.
    /// It shares the elements of the page, but neither side reaches a JavaScript object of the other.
    pub fn in_isolated_world(mut self, name: String) -> Self {
        self.world = Some(name);
        self
    }

    /// Returns the name of the isolated world this `UserScript` runs in, if any.
    pub fn world(&self) -> Option<&str> {
        self.world.as_deref()
    }

    #[doc(hidden)]
    pub fn id(&self) -> UserScriptId {
        self.id
    }

    /// Returns the optional path that represents the location of this `UserScript`.
    pub fn source_file(&self) -> Option<PathBuf> {
        self.source_file.clone()
    }

    // Returns a reference to the source string of this `UserScript`.
    pub fn script(&self) -> &String {
        &self.script
    }
}

// Maybe we should implement `MallocSizeOf` for `PathBuf` in `malloc_size_of` crate?
impl malloc_size_of::MallocSizeOf for UserScript {
    fn size_of(&self, ops: &mut MallocSizeOfOps) -> usize {
        let mut sum = 0;
        sum += self.id.0.size_of(ops);
        sum += self.script.size_of(ops);
        sum += self.world.size_of(ops);
        sum += self.filter.size_of(ops);
        if let Some(path) = &self.source_file {
            sum += unsafe { ops.malloc_size_of(path.as_path()) };
        }
        sum
    }
}

impl<T: Into<String>> From<T> for UserScript {
    fn from(script: T) -> Self {
        UserScript::new(script.into(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter() {
        let applies = |filter: &DocumentFilter, url: &str, top| {
            filter.applies_to(&Url::parse(url).unwrap(), "https://a.test", top)
        };
        let mut filter = DocumentFilter {
            matches: vec!["https://a.test/*".parse().unwrap()],
            exclude_matches: vec!["*://*/private/*".parse().unwrap()],
            ..Default::default()
        };
        assert!(applies(&filter, "https://a.test/x", true));
        assert!(!applies(&filter, "https://a.test/private/x", true));
        assert!(!applies(&filter, "https://b.test/x", true));
        assert!(!applies(&filter, "https://a.test/x", false));
        assert!(!applies(&filter, "about:blank", true));

        filter.all_frames = true;
        filter.match_about_blank = true;
        assert!(applies(&filter, "https://a.test/x", false));
        assert!(applies(&filter, "about:srcdoc", false));
        assert!(!filter.applies_to(&Url::parse("about:blank").unwrap(), "null", true));

        filter.include_globs = vec!["*x?z*".into()];
        filter.exclude_globs = vec!["*q=1".into()];
        assert!(applies(&filter, "https://a.test/xyz", true));
        assert!(!applies(&filter, "https://a.test/xz", true));
        assert!(!applies(&filter, "https://a.test/xyz?q=1", true));
        assert!(!DocumentFilter::default().applies_to(
            &Url::parse("https://a.test/").unwrap(),
            "https://a.test",
            true
        ));
    }
}
