/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Serves the files of extensions as `moz-extension://PLACE/path`.

use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, RwLock};

use headers::{ContentType, HeaderMapExt};
use http::header::{ACCESS_CONTROL_ALLOW_ORIGIN, CONTENT_SECURITY_POLICY};
use http::{HeaderValue, StatusCode};
use servo::protocol_handler::{
    DoneChannel, FetchContext, NetworkError, Origin, ProtocolHandler, Request, ResourceFetchTiming,
    Response, ResponseBody,
};
use url::Url;
use webextensions::{Background, Extension};

pub(super) const SCHEME: &str = "moz-extension";
const BACKGROUND_PAGE: &str = "_generated_background_page.html";

/// An extension and the host name of its files, which is new at each start so that no page can
/// find out whether a certain extension is there.
pub(super) struct Installed {
    pub(super) place: String,
    pub(super) extension: Extension,
}

impl Installed {
    pub(super) fn base(&self) -> String {
        format!("{SCHEME}://{}/", self.place)
    }

    pub(super) fn background_url(&self) -> Option<Url> {
        let path = match self.extension.manifest.background.as_ref()? {
            Background::Page(path) => path.trim_start_matches('/'),
            Background::Scripts { .. } => BACKGROUND_PAGE,
        };
        Url::parse(&format!("{}{path}", self.base())).ok()
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let manifest = &self.extension.manifest;
        if path == BACKGROUND_PAGE &&
            let Some(Background::Scripts { files, module }) = &manifest.background
        {
            let kind = if *module { " type=\"module\"" } else { "" };
            let mut page = String::from("<!DOCTYPE html><meta charset=\"utf-8\">");
            for file in files {
                let file = file.replace('&', "&amp;").replace('"', "&quot;");
                page.push_str(&format!("<script{kind} src=\"{file}\"></script>"));
            }
            return Some(page.into_bytes());
        }
        self.extension.read(path).ok()
    }
}

/// The part of the extensions that the network thread uses.
#[derive(Default)]
pub(super) struct Files {
    installed: RwLock<Vec<Arc<Installed>>>,
    /// Pages that the shell itself opens next. Nothing else may open a page of an extension.
    pub(super) opening: Mutex<HashSet<String>>,
}

impl Files {
    pub(super) fn add(&self, installed: Arc<Installed>) {
        self.installed.write().unwrap().push(installed);
    }

    pub(super) fn remove(&self, installed: &Arc<Installed>) {
        self.installed
            .write()
            .unwrap()
            .retain(|other| !Arc::ptr_eq(other, installed));
    }

    fn find(&self, place: &str) -> Option<Arc<Installed>> {
        let installed = self.installed.read().unwrap();
        installed.iter().find(|known| known.place == place).cloned()
    }
}

pub(super) struct ExtensionProtocol(pub(super) Arc<Files>);

impl ExtensionProtocol {
    fn respond(&self, request: &Request) -> Option<Response> {
        let url = request.current_url();
        let url = url.as_url();
        let installed = self.0.find(url.host_str()?)?;
        let path = percent_encoding::percent_decode_str(url.path())
            .decode_utf8()
            .ok()?;
        let path = path.trim_start_matches('/');

        let origin = match &request.origin {
            Origin::Origin(origin) => origin.ascii_serialization(),
            Origin::Client => "null".into(),
        };
        let is_own = format!("{origin}/") == installed.base();
        let is_opened = || self.0.opening.lock().unwrap().remove(url.as_str());
        let is_shared = || {
            Url::parse(&origin).is_ok_and(|page| {
                let mut shared = installed.extension.manifest.web_accessible.iter();
                shared.any(|shared| shared.allows(path, &page))
            })
        };
        if !is_own && !is_opened() && !is_shared() {
            return None;
        }

        let mut response = Response::new(
            request.current_url(),
            ResourceFetchTiming::new(request.timing_type()),
        );
        let Some(body) = installed.read(path) else {
            response.status = StatusCode::NOT_FOUND.into();
            return Some(response);
        };
        let mime = mime_guess::from_path(path).first_or_octet_stream();
        let mime = if mime.type_() == "text" {
            format!("{mime}; charset=utf-8").parse().unwrap_or(mime)
        } else {
            mime
        };
        response.headers.typed_insert(ContentType::from(mime));
        response
            .headers
            .insert(ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
        // A page of an extension runs only its own files, and never a text as code.
        let policy = format!("script-src {0}; object-src {0}", installed.base());
        response
            .headers
            .insert(CONTENT_SECURITY_POLICY, policy.parse().ok()?);
        *response.body.lock() = ResponseBody::Done(body);
        Some(response)
    }
}

impl ProtocolHandler for ExtensionProtocol {
    fn is_fetchable(&self) -> bool {
        true
    }

    fn is_secure(&self) -> bool {
        true
    }

    fn load(
        &self,
        request: &mut Request,
        _done_chan: &mut DoneChannel,
        _context: &FetchContext,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        let response = self.respond(request).unwrap_or_else(|| {
            Response::network_error(NetworkError::ResourceLoadError(
                "This file of an extension is not available".into(),
            ))
        });
        Box::pin(std::future::ready(response))
    }
}
