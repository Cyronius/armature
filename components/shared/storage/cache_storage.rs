/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ops::{Deref, DerefMut};

use http::HeaderMap;
use hyper_serde::Serde;
use malloc_size_of_derive::MallocSizeOf;
use net_traits::http_status::HttpStatus;
use net_traits::pub_domains::StoragePartition;
use net_traits::request::Request;
use net_traits::response::ResponseType;
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{GenericCallback, GenericSender};
use servo_url::ServoUrl;

#[derive(Clone, Debug, Deserialize, MallocSizeOf, Serialize)]
pub struct CacheStorageThreadHandle {
    sender: GenericSender<CacheStorageThreadMessage>,
}

impl CacheStorageThreadHandle {
    pub fn new(sender: GenericSender<CacheStorageThreadMessage>) -> Self {
        CacheStorageThreadHandle { sender }
    }
}

impl From<CacheStorageThreadHandle> for GenericSender<CacheStorageThreadMessage> {
    fn from(handle: CacheStorageThreadHandle) -> Self {
        handle.sender
    }
}

impl From<GenericSender<CacheStorageThreadMessage>> for CacheStorageThreadHandle {
    fn from(sender: GenericSender<CacheStorageThreadMessage>) -> Self {
        CacheStorageThreadHandle::new(sender)
    }
}

impl Deref for CacheStorageThreadHandle {
    type Target = GenericSender<CacheStorageThreadMessage>;

    fn deref(&self) -> &Self::Target {
        &self.sender
    }
}

impl DerefMut for CacheStorageThreadHandle {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.sender
    }
}

pub type CacheId = uuid::Uuid;
pub type CacheName = Vec<u16>;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct CacheQuery {
    pub ignore_search: bool,
    pub ignore_method: bool,
    pub ignore_vary: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CachedResponse {
    pub status: HttpStatus,
    pub response_type: ResponseType,
    pub headers: Serde<HeaderMap>,
    pub url: Option<ServoUrl>,
    pub url_list: Vec<ServoUrl>,
    pub redirected: bool,
    pub body: Option<Vec<u8>>,
    pub range_requested: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CacheEntry {
    pub request: Request,
    pub response: CachedResponse,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum CacheOperation {
    Has(CacheName),
    Open(CacheName),
    DeleteCache(CacheName),
    Names,
    MatchStorage {
        name: Option<CacheName>,
        request: Box<Request>,
        options: CacheQuery,
    },
    Match {
        id: CacheId,
        request: Option<Box<Request>>,
        options: CacheQuery,
        first: bool,
    },
    Keys {
        id: CacheId,
        request: Option<Box<Request>>,
        options: CacheQuery,
    },
    Delete {
        id: CacheId,
        request: Box<Request>,
        options: CacheQuery,
    },
    Write {
        id: CacheId,
        entries: Vec<CacheEntry>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum CacheStorageThreadMessage {
    Operation {
        partition: StoragePartition,
        operation: Box<CacheOperation>,
        callback: GenericCallback<CacheStorageThreadResponse>,
    },
    Release(StoragePartition, CacheId),
    /// Delete the caches of every site.
    ClearAll(GenericSender<()>),
    Exit(GenericSender<()>),
}

pub type CacheStorageThreadResponse = Result<CacheResult, CacheError>;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum CacheResult {
    Bool(bool),
    Open(CacheId),
    Names(Vec<CacheName>),
    Responses(Vec<CachedResponse>),
    Requests(Vec<Request>),
    Written,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum CacheError {
    Internal,
    Duplicate,
    QuotaExceeded,
}
