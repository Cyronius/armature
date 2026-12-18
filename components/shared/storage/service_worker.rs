/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::time::SystemTime;

use bytes::Bytes;
use http::HeaderMap;
use hyper_serde::Serde;
use malloc_size_of_derive::MallocSizeOf;
use net_traits::Metadata;
use net_traits::fetch::headers::extract_mime_type_as_mime;
use net_traits::response::CacheState;
use serde::{Deserialize, Serialize};
use servo_url::ServoUrl;

#[derive(Clone, Copy, Debug, Deserialize, Eq, MallocSizeOf, PartialEq, Serialize)]
pub enum ServiceWorkerScriptType {
    Classic,
    Module,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, MallocSizeOf, PartialEq, Serialize)]
pub enum ServiceWorkerUpdateCache {
    #[default]
    Imports,
    All,
    None,
}

#[derive(Clone, Debug, Deserialize, MallocSizeOf, Serialize)]
pub struct StoredServiceWorkerScript {
    pub final_url: ServoUrl,
    #[ignore_malloc_size_of = "Native HTTP header map"]
    pub headers: Option<Serde<HeaderMap>>,
    pub bytes: Bytes,
    pub muted_errors: bool,
}

impl StoredServiceWorkerScript {
    pub fn response_metadata(&self) -> Metadata {
        let mut metadata = Metadata::default(self.final_url.clone());
        metadata.cache_state = CacheState::Local;
        if let Some(headers) = &self.headers {
            metadata.set_content_type(extract_mime_type_as_mime(headers).as_ref());
            metadata.headers = Some(headers.clone());
        }
        metadata
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StoredServiceWorker {
    pub script_url: ServoUrl,
    pub script_type: ServiceWorkerScriptType,
    pub digest: [u8; 32],
    pub resources: Vec<(ServoUrl, StoredServiceWorkerScript)>,
}

/// The durable portion of a registration. Threads, observers and client IDs are recreated on load.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StoredServiceWorkerRegistration {
    pub scope_url: ServoUrl,
    pub update_via_cache: ServiceWorkerUpdateCache,
    pub last_update_check: Option<SystemTime>,
    pub waiting: Option<StoredServiceWorker>,
    pub active: Option<StoredServiceWorker>,
}
