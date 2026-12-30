/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::path::PathBuf;

use profile_traits::mem::ProfilerChan as MemProfilerChan;
use servo_base::generic_channel::GenericSender;
use storage_traits::StorageThreads;
use storage_traits::cache_storage::CacheStorageThreadHandle;
use storage_traits::client_storage::ClientStorageThreadHandle;
use storage_traits::indexeddb::IndexedDBThreadMsg;
use storage_traits::webstorage_thread::WebStorageThreadMsg;

use crate::{
    CacheStorageThreadFactory, ClientStorageThreadFactory, IndexedDBThreadFactory,
    WebStorageThreadFactory,
};

struct StorageThreadGroup {
    /// Where the files of databases and caches are, or a directory of the system when `None`.
    files: Option<PathBuf>,
    /// Where web storage is, or in memory only when `None`.
    web_storage: Option<PathBuf>,
    temporary: bool,
    persist_cache: bool,
}

impl StorageThreadGroup {
    fn start(self, mem_profiler_chan: MemProfilerChan, label: &str) -> StorageThreads {
        let client_storage: ClientStorageThreadHandle =
            ClientStorageThreadFactory::new(self.files, self.temporary);
        let idb: GenericSender<IndexedDBThreadMsg> = IndexedDBThreadFactory::new(
            mem_profiler_chan.clone(),
            format!("indexedDB-reporter-{label}"),
        );
        let web_storage: GenericSender<WebStorageThreadMsg> = WebStorageThreadFactory::new(
            self.web_storage,
            mem_profiler_chan,
            format!("storage-reporter-{label}"),
        );
        let cache_storage: CacheStorageThreadHandle =
            CacheStorageThreadFactory::new(self.persist_cache.then(|| client_storage.clone()));

        StorageThreads::new(
            client_storage.into(),
            idb,
            web_storage,
            cache_storage.into(),
        )
    }
}

pub fn new_storage_threads(
    mem_profiler_chan: MemProfilerChan,
    config_dir: Option<PathBuf>,
    temporary_storage: bool,
) -> (StorageThreads, StorageThreads) {
    // Privacy windows share no site data with ordinary windows. Web storage and the caches
    // stay in memory, and the files of the databases are in a directory of their own, which
    // is removed at exit and at the next start after a crash.
    let private_dir = config_dir.as_ref().map(|dir| dir.join("private"));
    if let Some(private_dir) = &private_dir {
        let _ = std::fs::remove_dir_all(private_dir);
    }
    let private_storage_threads = StorageThreadGroup {
        files: private_dir,
        web_storage: None,
        temporary: true,
        persist_cache: false,
    }
    .start(mem_profiler_chan.clone(), "private");
    let persist_cache = config_dir.is_some() && !temporary_storage;
    let public_storage_threads = StorageThreadGroup {
        files: config_dir.clone(),
        web_storage: config_dir,
        temporary: temporary_storage,
        persist_cache,
    }
    .start(mem_profiler_chan, "public");

    (private_storage_threads, public_storage_threads)
}
