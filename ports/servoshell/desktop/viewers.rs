/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The bundled viewer registry and the pure type-resolution table.
//!
//! A viewer is an internal web page that displays a resource the engine does
//! not render itself (a PDF, a Markdown file, a folder, an archive). Dispatch
//! is a browser concern, so it lives here rather than in a shell: shells only
//! draw the chrome around a viewer.
//!
//! This module is deliberately pure: it decides *what* to do with a resource
//! and never fetches it, mints a capability or touches the network. See
//! `docs/armature/viewers.md` for the design.

// This is the pure dispatch skeleton. Dispatch and the shell API consume it in
// later phases, so for now some of it is only exercised by the tests below.
#![allow(dead_code)]

/// What a viewer page is, which tells the shell what toolbar actions make
/// sense for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewerKind {
    /// Renders as a document.
    Html,
    /// Paints its content, like the PDF viewer.
    Canvas,
    /// A plain text reader.
    Text,
}

/// One bundled viewer: a directory of resources plus this manifest entry.
///
/// The manifest also matches on scheme and kind rather than MIME, so a viewer
/// never needs dispatch code of its own.
#[derive(Clone, Copy, Debug)]
pub struct ViewerManifest {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ViewerKind,
    /// MIME types this viewer claims, e.g. `text/markdown`.
    pub mime_types: &'static [&'static str],
    /// File extensions this viewer claims, without the dot.
    pub extensions: &'static [&'static str],
    /// URL schemes this viewer matches for a kind match. Empty matches any.
    pub schemes: &'static [&'static str],
    /// This viewer shows a directory.
    pub directory: bool,
    /// This viewer shows an archive.
    pub archive: bool,
    /// Higher wins when two viewers claim the same type.
    pub priority: i32,
    /// Types this viewer is the default for.
    pub default_for: &'static [&'static str],
    /// The viewer can offer the original bytes.
    pub can_show_source: bool,
    /// Path of the viewer's entry page inside its resource directory.
    pub entry: &'static str,
}

impl ViewerManifest {
    fn claims_mime(&self, mime: &str) -> bool {
        self.mime_types
            .iter()
            .any(|claimed| claimed.eq_ignore_ascii_case(mime))
    }

    fn claims_extension(&self, extension: &str) -> bool {
        self.extensions
            .iter()
            .any(|claimed| claimed.eq_ignore_ascii_case(extension))
    }

    fn matches_scheme(&self, scheme: &str) -> bool {
        self.schemes.is_empty() ||
            self.schemes
                .iter()
                .any(|claimed| claimed.eq_ignore_ascii_case(scheme))
    }
}

/// The bundled registry. Keeping it static means a viewer can be added by
/// editing this table instead of touching dispatch code.
pub const REGISTRY: &[ViewerManifest] = &[
    ViewerManifest {
        id: "markdown",
        name: "Markdown",
        kind: ViewerKind::Html,
        mime_types: &["text/markdown", "text/x-markdown"],
        extensions: &["md", "markdown"],
        schemes: &[],
        directory: false,
        archive: false,
        priority: 0,
        default_for: &["text/markdown"],
        can_show_source: true,
        entry: "markdown/index.html",
    },
    ViewerManifest {
        id: "pdf",
        name: "PDF",
        kind: ViewerKind::Canvas,
        mime_types: &["application/pdf"],
        extensions: &["pdf"],
        schemes: &[],
        directory: false,
        archive: false,
        priority: 0,
        default_for: &["application/pdf"],
        can_show_source: false,
        entry: "pdf/index.html",
    },
    ViewerManifest {
        id: "folder",
        name: "Folder",
        kind: ViewerKind::Html,
        mime_types: &[],
        extensions: &[],
        schemes: &["file"],
        directory: true,
        archive: false,
        priority: 0,
        default_for: &[],
        can_show_source: false,
        entry: "folder/index.html",
    },
    ViewerManifest {
        id: "archive",
        name: "Archive",
        kind: ViewerKind::Html,
        mime_types: &[],
        extensions: &[],
        schemes: &["file"],
        directory: false,
        archive: true,
        priority: 0,
        default_for: &[],
        can_show_source: false,
        entry: "archive/index.html",
    },
];

/// What the resource being navigated to is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResourceKind {
    #[default]
    Document,
    Directory,
    Archive,
}

/// The user's saved handling choice for a type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentChoice {
    /// Open in a viewer.
    Internal,
    /// Hand to the system's default application.
    External,
    /// Save the file.
    Download,
    /// Prompt the user.
    Ask,
}

/// Everything resolution needs to know about one navigation.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// The URL's scheme, e.g. `file` or `https`.
    pub scheme: &'a str,
    /// The URL's path, used for the extension.
    pub path: &'a str,
    /// The server's Content-Type, if any (parameters are ignored).
    pub mime: Option<&'a str>,
    /// The response has `Content-Disposition: attachment`.
    pub attachment: bool,
    /// Whether the resource is a document, a directory or an archive.
    pub kind: ResourceKind,
    /// The user's saved choice for this type.
    pub choice: Option<ContentChoice>,
    /// Whether the engine can render this resource itself.
    pub can_render_natively: bool,
}

impl Default for Request<'_> {
    fn default() -> Self {
        Request {
            scheme: "https",
            path: "/",
            mime: None,
            attachment: false,
            kind: ResourceKind::Document,
            choice: None,
            can_render_natively: false,
        }
    }
}

/// What the browser should do with a navigation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// Open the named viewer.
    OpenViewer(&'static str),
    /// Hand the resource to the system's default application.
    OpenExternal,
    /// Prompt the user with these viewer candidates (may be empty).
    Ask(Vec<&'static str>),
    /// Save the resource.
    Download,
    /// Let the engine render it.
    RenderNatively,
}

/// Resolve one navigation using the decision order from the design note:
/// attachment, directory/archive, user choice, specific type, extension, then
/// the native-or-download fallback.
pub fn resolve(request: &Request) -> Resolution {
    // 1. An attachment is always a download; a viewer never overrides it.
    if request.attachment {
        return Resolution::Download;
    }

    // 2. A directory or archive matches by scheme and kind first, with no
    //    per-type choice.
    let kind_viewers = viewers_for_kind(request);
    if !kind_viewers.is_empty() {
        return choose(kind_viewers, None);
    }

    // 3. The user's saved choice wins over automatic dispatch.
    match request.choice {
        Some(ContentChoice::Download) => return Resolution::Download,
        Some(ContentChoice::External) => return Resolution::OpenExternal,
        Some(ContentChoice::Internal) => {
            if let Some(resolution) = automatic(request) {
                return resolution;
            }
        },
        Some(ContentChoice::Ask) => {
            let candidates = ask_candidates(request);
            if !candidates.is_empty() {
                return Resolution::Ask(candidates);
            }
        },
        None => {},
    }

    // 4 and 5. A specific server type, or the extension for a generic type
    //    (or a file: URL).
    if let Some(resolution) = automatic(request) {
        return resolution;
    }

    // 6. Nothing matched: render natively when the engine can, else download.
    fallback(request)
}

/// Steps 4 and 5: the specific Content-Type, then the extension.
fn automatic(request: &Request) -> Option<Resolution> {
    let mime = request.mime.map(normalize_mime);

    if let Some(mime) = mime {
        if !is_generic_mime(mime) {
            let candidates = viewers_for_mime(mime);
            if !candidates.is_empty() {
                return Some(choose(candidates, Some(mime)));
            }
        }
    }

    // The extension is a fallback only: it never overrides a specific type,
    // except for file: URLs, which have no server.
    if is_generic(request.mime) || request.scheme.eq_ignore_ascii_case("file") {
        if let Some(extension) = extension(request.path) {
            let candidates = viewers_for_extension(extension);
            if !candidates.is_empty() {
                return Some(choose(candidates, mime));
            }
        }
    }

    None
}

fn fallback(request: &Request) -> Resolution {
    if request.can_render_natively {
        Resolution::RenderNatively
    } else {
        Resolution::Download
    }
}

/// Every viewer that plausibly applies, for the "ask" prompt.
fn ask_candidates(request: &Request) -> Vec<&'static str> {
    let mut candidates: Vec<&'static ViewerManifest> = Vec::new();
    if let Some(mime) = request.mime.map(normalize_mime) {
        candidates.extend(viewers_for_mime(mime));
    }
    if let Some(extension) = extension(request.path) {
        for viewer in viewers_for_extension(extension) {
            if !candidates.iter().any(|candidate| candidate.id == viewer.id) {
                candidates.push(viewer);
            }
        }
    }
    candidates.iter().map(|viewer| viewer.id).collect()
}

fn viewers_for_mime(mime: &str) -> Vec<&'static ViewerManifest> {
    REGISTRY.iter().filter(|v| v.claims_mime(mime)).collect()
}

fn viewers_for_extension(extension: &str) -> Vec<&'static ViewerManifest> {
    REGISTRY
        .iter()
        .filter(|v| v.claims_extension(extension))
        .collect()
}

fn viewers_for_kind(request: &Request) -> Vec<&'static ViewerManifest> {
    REGISTRY
        .iter()
        .filter(|viewer| {
            let kind_matches = match request.kind {
                ResourceKind::Document => false,
                ResourceKind::Directory => viewer.directory,
                ResourceKind::Archive => viewer.archive,
            };
            kind_matches && viewer.matches_scheme(request.scheme)
        })
        .collect()
}

/// Pick the highest-priority viewer, using `default_for` to break a tie.
/// Equally ranked viewers become an "ask" prompt.
fn choose(candidates: Vec<&'static ViewerManifest>, mime: Option<&str>) -> Resolution {
    let max_priority = candidates
        .iter()
        .map(|candidate| candidate.priority)
        .max()
        .unwrap_or(0);
    let mut top: Vec<&'static ViewerManifest> = candidates
        .into_iter()
        .filter(|candidate| candidate.priority == max_priority)
        .collect();

    if top.len() > 1 {
        if let Some(mime) = mime {
            let defaults: Vec<&'static ViewerManifest> = top
                .iter()
                .copied()
                .filter(|viewer| {
                    viewer
                        .default_for
                        .iter()
                        .any(|t| t.eq_ignore_ascii_case(mime))
                })
                .collect();
            if !defaults.is_empty() {
                top = defaults;
            }
        }
    }

    if top.len() == 1 {
        Resolution::OpenViewer(top[0].id)
    } else {
        Resolution::Ask(top.iter().map(|viewer| viewer.id).collect())
    }
}

fn normalize_mime(mime: &str) -> &str {
    mime.split(';').next().unwrap_or(mime).trim()
}

fn is_generic(mime: Option<&str>) -> bool {
    match mime {
        None => true,
        Some(mime) => is_generic_mime(normalize_mime(mime)),
    }
}

fn is_generic_mime(mime: &str) -> bool {
    mime.eq_ignore_ascii_case("text/plain") || mime.eq_ignore_ascii_case("application/octet-stream")
}

/// The extension of the last path segment, without the dot.
fn extension(path: &str) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    let (_, extension) = name.rsplit_once('.')?;
    if extension.is_empty() {
        None
    } else {
        Some(extension)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request<'a>(mime: Option<&'a str>, path: &'a str) -> Request<'a> {
        Request {
            mime,
            path,
            ..Request::default()
        }
    }

    #[test]
    fn attachment_always_downloads() {
        let request = Request {
            attachment: true,
            mime: Some("application/pdf"),
            choice: Some(ContentChoice::Internal),
            kind: ResourceKind::Directory,
            ..Request::default()
        };
        assert_eq!(resolve(&request), Resolution::Download);
    }

    #[test]
    fn a_directory_opens_the_folder_view() {
        let request = Request {
            scheme: "file",
            kind: ResourceKind::Directory,
            ..Request::default()
        };
        assert_eq!(resolve(&request), Resolution::OpenViewer("folder"));
    }

    #[test]
    fn an_archive_opens_the_archive_view() {
        let request = Request {
            scheme: "file",
            path: "/home/me/files.zip",
            kind: ResourceKind::Archive,
            ..Request::default()
        };
        assert_eq!(resolve(&request), Resolution::OpenViewer("archive"));
    }

    #[test]
    fn a_directory_has_no_per_type_choice() {
        let request = Request {
            scheme: "file",
            kind: ResourceKind::Directory,
            choice: Some(ContentChoice::Download),
            ..Request::default()
        };
        assert_eq!(resolve(&request), Resolution::OpenViewer("folder"));
    }

    #[test]
    fn the_users_choice_wins_over_the_type() {
        let pdf = request(Some("application/pdf"), "/doc.pdf");

        assert_eq!(
            resolve(&Request {
                choice: Some(ContentChoice::Download),
                ..pdf
            }),
            Resolution::Download
        );
        assert_eq!(
            resolve(&Request {
                choice: Some(ContentChoice::External),
                ..pdf
            }),
            Resolution::OpenExternal
        );
        assert_eq!(
            resolve(&Request {
                choice: Some(ContentChoice::Ask),
                ..pdf
            }),
            Resolution::Ask(vec!["pdf"])
        );
        assert_eq!(
            resolve(&Request {
                choice: Some(ContentChoice::Internal),
                ..pdf
            }),
            Resolution::OpenViewer("pdf")
        );
    }

    #[test]
    fn a_specific_type_opens_its_viewer() {
        assert_eq!(
            resolve(&request(Some("application/pdf"), "/doc")),
            Resolution::OpenViewer("pdf")
        );
        assert_eq!(
            resolve(&request(Some("text/markdown; charset=utf-8"), "/doc")),
            Resolution::OpenViewer("markdown")
        );
    }

    #[test]
    fn a_specific_unknown_type_does_not_use_the_extension() {
        assert_eq!(
            resolve(&Request {
                can_render_natively: true,
                ..request(Some("application/x-unknown"), "/notes.md")
            }),
            Resolution::RenderNatively
        );
    }

    #[test]
    fn a_generic_type_falls_back_to_the_extension() {
        assert_eq!(
            resolve(&request(Some("text/plain"), "/notes.md")),
            Resolution::OpenViewer("markdown")
        );
        assert_eq!(
            resolve(&request(Some("application/octet-stream"), "/doc.pdf")),
            Resolution::OpenViewer("pdf")
        );
        assert_eq!(
            resolve(&request(None, "/doc.pdf")),
            Resolution::OpenViewer("pdf")
        );
    }

    #[test]
    fn a_file_url_falls_back_to_the_extension() {
        let request = Request {
            scheme: "file",
            path: "/home/me/doc.pdf",
            mime: Some("application/x-unknown"),
            ..Request::default()
        };
        assert_eq!(resolve(&request), Resolution::OpenViewer("pdf"));
    }

    #[test]
    fn no_match_renders_natively_or_downloads() {
        let unknown = request(Some("application/x-unknown"), "/file.xyz");
        assert_eq!(
            resolve(&Request {
                can_render_natively: true,
                ..unknown
            }),
            Resolution::RenderNatively
        );
        assert_eq!(resolve(&unknown), Resolution::Download);
    }

    #[test]
    fn the_registry_manifest_is_complete() {
        let markdown = REGISTRY.iter().find(|v| v.id == "markdown").unwrap();
        assert_eq!(markdown.name, "Markdown");
        assert_eq!(markdown.kind, ViewerKind::Html);
        assert_eq!(markdown.entry, "markdown/index.html");
        assert!(markdown.can_show_source);
        assert!(markdown.claims_mime("text/markdown"));
        assert!(markdown.claims_extension("MARKDOWN"));
    }
}
