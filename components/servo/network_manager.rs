/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use http::HeaderMap;
use http::header::CONTENT_DISPOSITION;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{
    CredentialsMode, Initiator, Referrer, RequestBuilder, RequestId, ServiceWorkersMode,
};
use net_traits::same_site::LoadStarter;
use net_traits::{
    CoreResourceThread, FetchResponseMsg, ReferrerPolicy, ResourceThreads, cancel_async_fetch,
    fetch_async,
};
use percent_encoding::percent_decode_str;
use servo_constellation_traits::EmbedderToConstellationMessage;
use servo_url::ServoUrl;
use url::Url;

use crate::proxies::ConstellationProxy;

#[derive(Clone, Debug, PartialEq)]
pub struct CacheEntry {
    key: String,
}

impl CacheEntry {
    pub fn new(key: String) -> Self {
        Self { key }
    }

    pub fn key(&self) -> &str {
        &self.key
    }
}

/// Events for a download started by the embedder.
pub enum DownloadEvent {
    /// The server answered, with the name it gives the file in `Content-Disposition`.
    Response {
        file_name: Option<String>,
    },
    Data(Vec<u8>),
    Finished(Result<(), String>),
}

/// A file to fetch with [`NetworkManager::download`]: one that the user chose, or one from a link
/// in [`WebViewDelegate::request_download`](crate::WebViewDelegate::request_download).
pub struct DownloadRequest {
    request: Box<RequestBuilder>,
    file_name: Option<String>,
    is_private: bool,
}

impl DownloadRequest {
    /// A request for an address, with the cookies and the logins of the public or of the private
    /// browsing data. `page` is the page that has the link, which the server can get to know.
    pub fn new(url: Url, page: Option<Url>, is_private: bool) -> Self {
        let url = ServoUrl::from(url);
        let origin = url.origin();
        let starter = page.as_ref().map_or(LoadStarter::User, |page| {
            LoadStarter::Origin(ServoUrl::from(page.clone()).origin())
        });
        let referrer = page
            .filter(|page| matches!(page.scheme(), "http" | "https"))
            .map_or(Referrer::NoReferrer, |page| {
                Referrer::ReferrerUrl(page.into())
            });
        let request = RequestBuilder::new(
            None,
            UrlWithBlobClaim::from_url_without_having_claimed_blob(url),
            referrer,
        )
        .origin(origin)
        .load_starter(starter)
        .referrer_policy(ReferrerPolicy::StrictOriginWhenCrossOrigin)
        .credentials_mode(CredentialsMode::Include);
        Self {
            request: Box::new(request),
            file_name: None,
            is_private,
        }
    }

    pub(crate) fn from_page(
        request: Box<RequestBuilder>,
        file_name: Option<String>,
        is_private: bool,
    ) -> Self {
        Self {
            request,
            file_name,
            is_private,
        }
    }

    pub fn url(&self) -> &Url {
        self.request.url.as_url()
    }

    /// The name that the page gives the file. It can hold any characters.
    pub fn file_name(&self) -> Option<&str> {
        self.file_name.as_deref()
    }
}

/// A download that is under way. It goes on when this is dropped.
pub struct Download {
    request_id: RequestId,
    core_thread: CoreResourceThread,
    cancelled: Arc<AtomicBool>,
}

impl Download {
    /// End the transfer, also when the server never answers.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        cancel_async_fetch(vec![self.request_id], &self.core_thread);
    }
}

/// The file name of a `Content-Disposition` header.
/// <https://httpwg.org/specs/rfc6266.html#disposition.parameter.filename>
fn disposition_file_name(headers: &HeaderMap) -> Option<String> {
    let value = String::from_utf8_lossy(headers.get(CONTENT_DISPOSITION)?.as_bytes()).into_owned();
    let mut plain = None;
    let mut rest = value.split_once(';')?.1;
    loop {
        let (name, after) = rest.split_once('=')?;
        let name = name.trim_matches([' ', '\t', ';']).to_ascii_lowercase();
        let after = after.trim_start();
        let mut text = String::new();
        let end = if let Some(quoted) = after.strip_prefix('"') {
            let mut escaped = false;
            let end = quoted.find(|character| {
                let ends = character == '"' && !escaped;
                escaped = character == '\\' && !escaped;
                if !ends && !escaped {
                    text.push(character);
                }
                ends
            });
            end.map_or(after.len(), |end| end + 2)
        } else {
            let end = after.find(';').unwrap_or(after.len());
            text.push_str(after[..end].trim_end());
            end
        };
        if name == "filename*" &&
            let Some((charset, encoded)) = text.split_once('\'') &&
            let Some((_, encoded)) = encoded.split_once('\'')
        {
            let bytes: Vec<u8> = percent_decode_str(encoded).collect();
            return Some(match charset.eq_ignore_ascii_case("iso-8859-1") {
                true => bytes.into_iter().map(char::from).collect(),
                false => String::from_utf8_lossy(&bytes).into_owned(),
            });
        }
        if name == "filename" {
            plain = Some(text).filter(|name| !name.is_empty());
        }
        rest = &after[end..];
        if !rest.contains('=') {
            return plain;
        }
    }
}

/// Provides APIs for managing network-related state.
///
/// `NetworkManager` is responsible for data owned by the networking layer,
/// such as the HTTP cache. This data is not considered site data and is
/// therefore intentionally separate from `SiteDataManager`.
pub struct NetworkManager {
    public_resource_threads: ResourceThreads,
    private_resource_threads: ResourceThreads,
    constellation_proxy: ConstellationProxy,
}

impl NetworkManager {
    pub(crate) fn new(
        public_resource_threads: ResourceThreads,
        private_resource_threads: ResourceThreads,
        constellation_proxy: ConstellationProxy,
    ) -> Self {
        Self {
            public_resource_threads,
            private_resource_threads,
            constellation_proxy,
        }
    }

    /// Fetch a file through Servo's network stack.
    /// The callback runs on the fetch thread and should dispatch file I/O elsewhere.
    pub fn download(
        &self,
        request: DownloadRequest,
        mut callback: impl FnMut(DownloadEvent) + Send + 'static,
    ) -> Download {
        let threads = match request.is_private {
            true => &self.private_resource_threads,
            false => &self.public_resource_threads,
        };
        let mut request = request.request.initiator(Initiator::Download);
        request.service_workers_mode = ServiceWorkersMode::None;
        let download = Download {
            request_id: request.id,
            core_thread: threads.core_thread.clone(),
            cancelled: Arc::default(),
        };
        let cancelled = download.cancelled.clone();
        if !matches!(request.url.scheme(), "http" | "https" | "blob" | "data") {
            callback(DownloadEvent::Finished(Err(
                "Expected an HTTP, HTTPS, blob or data URL".into(),
            )));
            return download;
        }
        let mut finished = false;
        fetch_async(
            &threads.core_thread,
            request,
            None,
            Box::new(move |event| {
                if finished {
                    return;
                }
                let result = match event {
                    FetchResponseMsg::ProcessResponse(_, Ok(response)) => {
                        let metadata = response.metadata();
                        if metadata.status.is_success() {
                            callback(DownloadEvent::Response {
                                file_name: metadata
                                    .headers
                                    .as_ref()
                                    .and_then(|headers| disposition_file_name(headers)),
                            });
                            return;
                        }
                        Err(format!("HTTP {}", metadata.status.raw_code()))
                    },
                    FetchResponseMsg::ProcessResponse(_, Err(error)) => Err(format!("{error:?}")),
                    FetchResponseMsg::ProcessResponseChunk(_, bytes) => {
                        callback(DownloadEvent::Data(bytes.to_vec()));
                        return;
                    },
                    FetchResponseMsg::ProcessResponseEOF(_, result, _) => {
                        // The network ends a cancelled transfer like a complete one.
                        if cancelled.load(Ordering::Relaxed) {
                            Err("Cancelled".into())
                        } else {
                            result.map_err(|error| format!("{error:?}"))
                        }
                    },
                    _ => return,
                };
                finished = true;
                callback(DownloadEvent::Finished(result));
            }),
        );
        download
    }

    /// Returns cache entries currently stored in the HTTP cache.
    ///
    /// The returned list contains one [`CacheEntry`] per unique cache key
    /// (URL) for which the networking layer currently maintains cached
    /// responses.
    ///
    /// Both public and private browsing contexts are included in the result.
    ///
    /// Note: The networking layer currently only implements an in-memory HTTP
    /// cache. Support for an on-disk cache is under development.
    pub fn cache_entries(&self) -> Vec<CacheEntry> {
        let public_entries = self.public_resource_threads.cache_entries();
        let private_entries = self.private_resource_threads.cache_entries();

        let unique_keys: HashSet<String> = public_entries
            .into_iter()
            .chain(private_entries)
            .map(|entry| entry.key)
            .collect();

        unique_keys.into_iter().map(CacheEntry::new).collect()
    }

    /// Clears the network (HTTP) cache.
    ///
    /// This removes all cached network responses maintained by the networking
    /// layer for both public and private browsing contexts.
    ///
    /// Note: The networking layer currently only implements an in-memory HTTP
    /// cache. Support for an on-disk cache is under development.
    pub fn clear_cache(&self) {
        self.public_resource_threads.clear_cache();
        self.private_resource_threads.clear_cache();
    }

    /// Set the network online state. This controls the value of [`navigator.onLine`]
    /// and may fire `online` and `offline` events in web content.
    ///
    /// [`navigator.onLine`]: https://html.spec.whatwg.org/multipage/#dom-navigator-online
    pub fn set_online_state(&self, online: bool) {
        self.constellation_proxy
            .send(EmbedderToConstellationMessage::SetNetworkOnlineState(
                online,
            ));
    }
}
