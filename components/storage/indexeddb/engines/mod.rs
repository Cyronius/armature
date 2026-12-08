/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use malloc_size_of::MallocSizeOf;
use malloc_size_of_derive::MallocSizeOf;
use storage_traits::indexeddb::{
    AsyncOperation, IndexedDBIndex, IndexedDBTxnMode, KeyPath,
};
#[cfg(test)]
use storage_traits::indexeddb::CreateObjectResult;

pub use self::sqlite::SqliteEngine;

mod sqlite;

#[derive(MallocSizeOf)]
pub struct KvsOperation {
    pub store_name: String,
    pub operation: AsyncOperation,
}

#[derive(MallocSizeOf)]
pub struct KvsTransaction {
    pub serial: u64,
    #[ignore_malloc_size_of = "Shared cancellation flag"]
    pub cancelled: Arc<AtomicBool>,
    // Mode could be used by a more optimal implementation of transactions
    // that has different allocated threadpools for reading and writing
    pub mode: IndexedDBTxnMode,
    pub requests: VecDeque<KvsOperation>,
}

pub trait KvsEngine: MallocSizeOf {
    type Error: std::error::Error;

    fn begin_write(&self, transaction: u64, new_version: Option<u64>) -> Result<(), Self::Error>;
    fn commit_write(&self, transaction: u64) -> Result<(), Self::Error>;
    fn rollback_write(&self, transaction: u64) -> Result<(), Self::Error>;

    #[cfg(test)]
    fn create_store(
        &self,
        store_name: &str,
        key_path: Option<KeyPath>,
        auto_increment: bool,
    ) -> Result<CreateObjectResult, Self::Error>;

    #[cfg(test)]
    fn delete_store(&self, store_name: &str) -> Result<(), Self::Error>;

    #[expect(dead_code)]
    fn close_store(&self, store_name: &str) -> Result<(), Self::Error>;

    fn process_transaction(
        &self,
        transaction: KvsTransaction,
        on_complete: Box<dyn FnOnce() + Send + 'static>,
    );

    fn key_generator_current_number(&self, store_name: &str) -> Option<i64>;
    fn key_path(&self, store_name: &str) -> Option<KeyPath>;
    fn object_store_names(&self) -> Result<Vec<String>, Self::Error>;
    fn indexes(&self, store_name: &str) -> Result<Vec<IndexedDBIndex>, Self::Error>;

    fn version(&self) -> Result<u64, Self::Error>;
    fn set_version(&self, version: u64) -> Result<(), Self::Error>;
}
