/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod engines;

use std::borrow::ToOwned;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;

use log::{debug, error, warn};
use malloc_size_of::MallocSizeOf;
use malloc_size_of_derive::MallocSizeOf;
use profile_traits::generic_callback::GenericCallback;
use profile_traits::mem::{
    ProcessReports, ProfilerChan as MemProfilerChan, Report, ReportKind, perform_memory_report,
};
use profile_traits::path;
use rusqlite::Error as RusqliteError;
use rustc_hash::{FxHashMap, FxHashSet};
use servo_base::generic_channel::{self, GenericReceiver, GenericSender, ReceiveError};
use servo_base::threadpool::ThreadPool;
use servo_url::origin::ImmutableOrigin;
use storage_traits::client_storage::StorageProxyMap;
use storage_traits::indexeddb::{
    AsyncOperation, BackendError, BackendResult, ConnectionMsg, DatabaseInfo, DbResult,
    IndexedDBIndex, IndexedDBObjectStore, IndexedDBThreadMsg, IndexedDBTxnMode, KeyPath,
    SyncOperation, TxnCompleteMsg,
};
use uuid::Uuid;

use crate::indexeddb::engines::{KvsEngine, KvsOperation, KvsTransaction, SqliteEngine};
use crate::shared::is_sqlite_disk_full_error;

pub trait IndexedDBThreadFactory {
    fn new(mem_profiler_chan: MemProfilerChan, reporter_name: String) -> Self;
}

impl IndexedDBThreadFactory for GenericSender<IndexedDBThreadMsg> {
    fn new(
        mem_profiler_chan: MemProfilerChan,
        reporter_name: String,
    ) -> GenericSender<IndexedDBThreadMsg> {
        let (chan, port) = generic_channel::channel().unwrap();
        let chan2 = chan.clone();

        let manager_sender = chan.clone();

        thread::Builder::new()
            .name("IndexedDBManager".to_owned())
            .spawn(move || {
                mem_profiler_chan.run_with_memory_reporting(
                    || IndexedDBManager::new(port, manager_sender).start(),
                    reporter_name,
                    chan2,
                    IndexedDBThreadMsg::CollectMemoryReport,
                );
            })
            .expect("Thread spawning failed");

        chan
    }
}

/// A key used to track databases.
#[derive(Clone, Debug, Eq, Hash, MallocSizeOf, PartialEq)]
pub struct IndexedDBDescription {
    pub origin: ImmutableOrigin,
    pub name: String,
}

#[derive(MallocSizeOf)]
struct TxnInfo {
    connection: Uuid,
    created_seq: u64,
    mode: IndexedDBTxnMode,
    scope: HashSet<String>,
    live: bool,
    abandoned: bool,
    write_error: Option<BackendError>,
}

#[derive(MallocSizeOf)]
struct IndexedDBEnvironment<E: KvsEngine> {
    engine: E,
    manager_sender: GenericSender<IndexedDBThreadMsg>,
    transactions: FxHashMap<u64, KvsTransaction>,
    next_created_seq: u64,
    txn_info: FxHashMap<u64, TxnInfo>,
    queued_readwrite: VecDeque<u64>,
    queued_readonly: VecDeque<u64>,
    // Fast membership checks + de-dup for queued_*.
    queued_readwrite_set: FxHashSet<u64>,
    queued_readonly_set: FxHashSet<u64>,
    active_writer: Option<u64>,
    running_readwrite: Option<u64>,
    running_readonly: HashSet<u64>,
    handled_next_unhandled_request_id: FxHashMap<u64, u64>,
    handled_pending: FxHashMap<u64, HashSet<u64>>,
    pending_commit_callbacks: FxHashMap<u64, Vec<GenericCallback<TxnCompleteMsg>>>,
    pending_abort_callbacks: FxHashMap<u64, Vec<GenericCallback<TxnCompleteMsg>>>,
}

impl<E: KvsEngine> IndexedDBEnvironment<E> {
    fn new(
        engine: E,
        manager_sender: GenericSender<IndexedDBThreadMsg>,
    ) -> IndexedDBEnvironment<E> {
        IndexedDBEnvironment {
            engine,
            manager_sender,
            transactions: FxHashMap::default(),
            next_created_seq: 0,
            txn_info: FxHashMap::default(),
            queued_readwrite: VecDeque::new(),
            queued_readonly: VecDeque::new(),
            queued_readwrite_set: FxHashSet::default(),
            queued_readonly_set: FxHashSet::default(),
            active_writer: None,
            running_readwrite: None,
            running_readonly: HashSet::new(),
            handled_next_unhandled_request_id: FxHashMap::default(),
            handled_pending: FxHashMap::default(),
            pending_commit_callbacks: FxHashMap::default(),
            pending_abort_callbacks: FxHashMap::default(),
        }
    }

    fn register_transaction(
        &mut self,
        txn: u64,
        connection: Uuid,
        mode: IndexedDBTxnMode,
        scope: Vec<String>,
    ) {
        if self.txn_info.contains_key(&txn) {
            return;
        }
        let created_seq = self.next_created_seq;
        self.next_created_seq += 1;
        self.txn_info.insert(
            txn,
            TxnInfo {
                connection,
                created_seq,
                mode: mode.clone(),
                scope: scope.into_iter().collect(),
                live: true,
                abandoned: false,
                write_error: None,
            },
        );
        self.transactions
            .entry(txn)
            .or_insert_with(|| KvsTransaction {
                serial: txn,
                cancelled: Default::default(),
                requests: VecDeque::new(),
                mode,
            });
    }

    fn scopes_overlap(a: &TxnInfo, b: &TxnInfo) -> bool {
        // From <https://w3c.github.io/IndexedDB/#upgrade-transaction-construct>
        // > An upgrade transaction is exclusive. The steps to open a database connection
        // > ensure that only one connection to the database is open when an upgrade
        // > transaction is live.
        //
        // This mean that versionupgrade transactions are always overlapping with others.
        // They are defined to contain all of the object stores in the database.
        if a.mode == IndexedDBTxnMode::Versionchange || b.mode == IndexedDBTxnMode::Versionchange {
            return true;
        }

        !a.scope.is_disjoint(&b.scope)
    }

    fn earlier_overlapping_live_exists<F>(&self, transaction: u64, predicate: F) -> bool
    where
        F: Fn(&TxnInfo) -> bool,
    {
        let Some(current) = self.txn_info.get(&transaction) else {
            return false;
        };

        let comes_before = |other_transaction: &TxnInfo| {
            other_transaction.live && other_transaction.created_seq < current.created_seq
        };

        self.txn_info.iter().any(|(other_transaction, other)| {
            *other_transaction != transaction &&
                comes_before(other) &&
                Self::scopes_overlap(current, other) &&
                predicate(other)
        })
    }

    fn can_start_by_spec(&self, txn: u64) -> bool {
        let Some(info) = self.txn_info.get(&txn) else {
            return false;
        };
        if info.abandoned {
            return false;
        }
        match info.mode {
            IndexedDBTxnMode::Readonly => !self.earlier_overlapping_live_exists(txn, |other| {
                other.mode != IndexedDBTxnMode::Readonly
            }),
            IndexedDBTxnMode::Readwrite | IndexedDBTxnMode::Versionchange => {
                !self.earlier_overlapping_live_exists(txn, |_other| true)
            },
        }
    }

    fn enqueue_txn(&mut self, txn: u64, mode: &IndexedDBTxnMode) {
        match mode {
            IndexedDBTxnMode::Readonly => {
                if self.queued_readonly_set.insert(txn) {
                    self.queued_readonly.push_back(txn);
                }
            },
            _ => {
                if self.queued_readwrite_set.insert(txn) {
                    self.queued_readwrite.push_back(txn);
                }
            },
        }
    }

    fn queue_operation(&mut self, store_name: String, txn: u64, operation: AsyncOperation) {
        if self.txn_info.get(&txn).is_some_and(|info| info.abandoned) {
            operation.notify_error(BackendError::Abort);
            return;
        }
        let Some(transaction) = self.transactions.get_mut(&txn) else {
            operation.notify_error(BackendError::Abort);
            return;
        };
        let was_empty = transaction.requests.is_empty();
        transaction.requests.push_back(KvsOperation {
            operation,
            store_name,
        });
        if was_empty {
            let mode = transaction.mode.clone();
            self.enqueue_txn(txn, &mode);
        }
    }

    /// <https://w3c.github.io/IndexedDB/#transaction-scheduling>
    fn schedule_transactions(&mut self, origin: ImmutableOrigin, db_name: &str) {
        let readonly_len = self.queued_readonly.len();
        for _ in 0..readonly_len {
            let Some(txn) = self.queued_readonly.pop_front() else {
                break;
            };

            self.queued_readonly_set.remove(&txn);

            let Some(transaction) = self.transactions.get(&txn) else {
                continue;
            };
            if self.running_readonly.contains(&txn) {
                if !transaction.requests.is_empty() && self.queued_readonly_set.insert(txn) {
                    self.queued_readonly.push_back(txn);
                }
                continue;
            }
            if transaction.requests.is_empty() {
                continue;
            }
            if !self.can_start_by_spec(txn) {
                if self.queued_readonly_set.insert(txn) {
                    self.queued_readonly.push_back(txn);
                }
                continue;
            }

            // Mark running and start async.
            // DO NOT clear here; clear on EngineTxnBatchComplete.
            self.running_readonly.insert(txn);
            self.start_transaction(origin.clone(), db_name.to_string(), txn, None);
        }

        // Start at most one readwrite txn.
        if self.running_readwrite.is_some() {
            return;
        }
        let readwrite_len = self.queued_readwrite.len();
        for _ in 0..readwrite_len {
            let Some(txn) = self.queued_readwrite.pop_front() else {
                break;
            };

            self.queued_readwrite_set.remove(&txn);

            let Some(transaction) = self.transactions.get(&txn) else {
                continue;
            };

            if transaction.requests.is_empty() {
                continue;
            }
            if self.active_writer.is_some_and(|writer| writer != txn) ||
                !self.can_start_by_spec(txn)
            {
                if self.queued_readwrite_set.insert(txn) {
                    self.queued_readwrite.push_back(txn);
                }
                continue;
            }

            // A SQLite database has a single writer. Keep this transaction's
            // connection until commit or abort, even between request batches.
            if let Some(error) = self
                .txn_info
                .get(&txn)
                .and_then(|info| info.write_error.clone())
            {
                for request in self.transactions.get_mut(&txn).unwrap().requests.drain(..) {
                    request.operation.notify_error(error.clone());
                }
                continue;
            }
            if self.active_writer.is_none() {
                if let Err(error) = self.engine.begin_write(txn, None) {
                    let error = BackendError::DbErr(error.to_string());
                    self.txn_info.get_mut(&txn).unwrap().write_error = Some(error.clone());
                    for request in self.transactions.get_mut(&txn).unwrap().requests.drain(..) {
                        request.operation.notify_error(error.clone());
                    }
                    continue;
                }
                self.active_writer = Some(txn);
            }

            // Mark running and start async.
            // DO NOT clear here; clear on EngineTxnBatchComplete.
            self.running_readwrite = Some(txn);
            self.start_transaction(origin, db_name.to_string(), txn, None);
            return;
        }
    }

    // Executes all requests for a transaction (without committing)
    fn start_transaction(
        &mut self,
        origin: ImmutableOrigin,
        db_name: String,
        txn: u64,
        sender: Option<GenericSender<BackendResult<()>>>,
    ) {
        // https://w3c.github.io/IndexedDB/#transaction-lifetime
        // Take the current queued batch of requests for this txn.
        // If more requests arrive while the engine is running, they’ll be queued into
        // transaction.requests and scheduled in a later batch once we receive EngineTxnBatchComplete.
        let (mode, requests, cancelled) = match self.transactions.get_mut(&txn) {
            Some(transaction) => {
                let mode = transaction.mode.clone();
                let requests = std::mem::take(&mut transaction.requests);
                (mode, requests, transaction.cancelled.clone())
            },
            None => {
                // If a manual starter is waiting, treat as "nothing to do".
                if let Some(sender) = sender {
                    let _ = sender.send(Ok(()));
                }
                return;
            },
        };

        if requests.is_empty() {
            if let Some(sender) = sender {
                let _ = sender.send(Ok(()));
            }
            // Important: if there was no work, do NOT send EngineTxnBatchComplete,
            // otherwise we can create a pointless reschedule loop.
            return;
        }

        let manager_sender = self.manager_sender.clone();
        self.engine.process_transaction(
            KvsTransaction {
                serial: txn,
                cancelled,
                mode,
                requests,
            },
            Box::new(move || {
                // Notify the manager thread when the engine finishes so it can:
                // - clear running_readonly / running_readwrite
                // - re-run scheduling (maybe start next queued txn or next batch)
                if let Err(err) = manager_sender.send(IndexedDBThreadMsg::EngineTxnBatchComplete {
                    origin,
                    db_name,
                    txn,
                }) {
                    error!(
                        "Failed to send IndexedDBThreadMsg::EngineTxnBatchComplete: {:?}",
                        err
                    );
                    // TODO: Prevent backend/manager shutdown while a transaction batch is
                    // running so completion notification cannot be dropped in normal flow.
                }

                // We have a sender if the transaction is started manually, and they
                // probably want to know when it is finished.
                if let Some(sender) = sender {
                    let _ = sender.send(Ok(()));
                }
            }),
        );
    }

    fn mark_request_handled(&mut self, txn: u64, request_id: u64) {
        let current = self
            .handled_next_unhandled_request_id
            .get(&txn)
            .copied()
            .unwrap_or(0);
        if request_id == current {
            let mut next = current + 1;
            if let Some(pending) = self.handled_pending.get_mut(&txn) {
                while pending.remove(&next) {
                    next += 1;
                }
                if pending.is_empty() {
                    self.handled_pending.remove(&txn);
                }
            }
            self.handled_next_unhandled_request_id.insert(txn, next);
        } else if request_id > current {
            self.handled_pending
                .entry(txn)
                .or_default()
                .insert(request_id);
        }
    }

    fn can_notify_txn_maybe_commit(&self, txn: u64) -> bool {
        if self.running_readwrite == Some(txn) || self.running_readonly.contains(&txn) {
            return false;
        }
        // Avoid if the txn is still queued or has queued operations.
        if self.queued_readonly_set.contains(&txn) || self.queued_readwrite_set.contains(&txn) {
            return false;
        }
        match self.transactions.get(&txn) {
            Some(t) => t.requests.is_empty(),
            None => true,
        }
    }

    fn can_commit_now(&self, txn: u64) -> bool {
        self.can_start_by_spec(txn) && self.can_notify_txn_maybe_commit(txn)
    }

    fn queue_pending_commit_callback(
        &mut self,
        txn: u64,
        callback: GenericCallback<TxnCompleteMsg>,
    ) {
        self.pending_commit_callbacks
            .entry(txn)
            .or_default()
            .push(callback);
    }

    fn take_pending_commit_callbacks(&mut self, txn: u64) -> Vec<GenericCallback<TxnCompleteMsg>> {
        self.pending_commit_callbacks
            .remove(&txn)
            .unwrap_or_default()
    }

    fn maybe_commit_candidates(&self) -> Vec<u64> {
        let mut candidates: Vec<(u64, u64)> = self
            .txn_info
            .iter()
            .filter_map(|(txn, info)| {
                if !info.live || !self.can_commit_now(*txn) {
                    return None;
                }
                Some((*txn, info.created_seq))
            })
            .collect();
        candidates.sort_by_key(|(_, created_seq)| *created_seq);
        candidates.into_iter().map(|(txn, _)| txn).collect()
    }

    fn commit_transaction(&mut self, txn: u64) -> BackendResult<()> {
        if let Some(error) = self
            .txn_info
            .get(&txn)
            .and_then(|info| info.write_error.clone())
        {
            return Err(error);
        }
        if self.active_writer == Some(txn) {
            self.active_writer = None;
            self.engine
                .commit_write(txn)
                .map_err(|error| BackendError::DbErr(error.to_string()))?;
        }
        Ok(())
    }

    fn rollback_write(&mut self, txn: u64) {
        if self.active_writer == Some(txn) {
            self.active_writer = None;
            if let Err(error) = self.engine.rollback_write(txn) {
                error!("Failed to roll back IndexedDB transaction: {error}");
            }
        }
    }

    fn finish_transaction(&mut self, txn: u64) {
        self.rollback_write(txn);
        if let Some(info) = self.txn_info.get_mut(&txn) {
            info.live = false;
        }
        self.txn_info.remove(&txn);
        self.transactions.remove(&txn);
        self.queued_readonly.retain(|queued| *queued != txn);
        self.queued_readwrite.retain(|queued| *queued != txn);
        self.queued_readonly_set.remove(&txn);
        self.queued_readwrite_set.remove(&txn);
        if self.running_readwrite == Some(txn) {
            self.running_readwrite = None;
        }
        self.running_readonly.remove(&txn);
        self.handled_next_unhandled_request_id.remove(&txn);
        self.handled_pending.remove(&txn);
        self.pending_commit_callbacks.remove(&txn);
        self.pending_abort_callbacks.remove(&txn);
    }

    fn abort_transaction(&mut self, txn: u64) {
        self.rollback_write(txn);

        // Keep scheduling metadata until script reports TransactionFinished.
        // https://w3c.github.io/IndexedDB/#transaction-lifetime
        self.transactions.remove(&txn);
        self.queued_readonly.retain(|queued| *queued != txn);
        self.queued_readwrite.retain(|queued| *queued != txn);
        self.queued_readonly_set.remove(&txn);
        self.queued_readwrite_set.remove(&txn);
        if self.running_readwrite == Some(txn) {
            self.running_readwrite = None;
        }
        self.running_readonly.remove(&txn);
        self.handled_next_unhandled_request_id.remove(&txn);
        self.handled_pending.remove(&txn);
        self.pending_commit_callbacks.remove(&txn);
    }

    fn key_generator_current_number(&self, store_name: &str) -> Option<i64> {
        self.engine.key_generator_current_number(store_name)
    }

    fn key_path(&self, store_name: &str) -> Option<KeyPath> {
        self.engine.key_path(store_name)
    }

    fn object_store_names(&self) -> DbResult<Vec<String>> {
        self.engine
            .object_store_names()
            .map_err(|err| format!("{err:?}"))
    }

    fn indexes(&self, store_name: &str) -> DbResult<Vec<IndexedDBIndex>> {
        self.engine
            .indexes(store_name)
            .map_err(|err| format!("{err:?}"))
    }

    fn version(&self) -> Result<u64, E::Error> {
        self.engine.version()
    }

    fn set_version(&mut self, version: u64) -> DbResult<()> {
        self.engine
            .set_version(version)
            .map_err(|err| format!("{err:?}"))
    }

    /// <https://w3c.github.io/IndexedDB/#abort-a-transaction>
    ///
    /// > When a transaction is aborted the implementation must undo (roll back) any changes that
    /// > were made to the database during that transaction.
    ///
    /// This only aborts the transaction if one was previously queued by adding an abort
    /// callback to [`Self::pending_abort_callbacks`].
    ///
    fn abort(&mut self, origin: &ImmutableOrigin, database_name: &str, transaction: u64) -> bool {
        let message = || TxnCompleteMsg {
            origin: origin.clone(),
            db_name: database_name.into(),
            txn: transaction,
            result: Err(BackendError::Abort),
        };

        let Some(abort_callbacks) = self.pending_abort_callbacks.remove(&transaction) else {
            return false;
        };
        if abort_callbacks.is_empty() {
            return false;
        }

        let commit_callbacks = self.take_pending_commit_callbacks(transaction);
        self.abort_transaction(transaction);
        for callback in commit_callbacks.into_iter().chain(abort_callbacks) {
            if callback.send(message()).is_err() {
                error!(
                    "Failed to send deferred abort completion for \
                    database '{database_name}' transaction {transaction}.",
                );
            }
        }

        self.schedule_transactions(origin.clone(), database_name);
        true
    }
}

fn backend_error_from_sqlite_error(err: RusqliteError) -> BackendError {
    if is_sqlite_disk_full_error(&err) {
        BackendError::QuotaExceeded
    } else {
        BackendError::DbErr(format!("{err:?}"))
    }
}

/// <https://w3c.github.io/IndexedDB/#request-open-request>
/// Used here to implement the
/// <https://w3c.github.io/IndexedDB/#connection-queue>
#[derive(MallocSizeOf)]
enum OpenRequest {
    Open {
        /// The callback used to send a result to script.
        sender: GenericCallback<ConnectionMsg>,

        /// The name of the database.
        db_name: String,

        /// Optionnaly, a requested db version.
        /// Note: when the open algorithm starts, this will be mutated and set to something as per the algo.
        version: Option<u64>,

        /// <https://w3c.github.io/IndexedDB/#request-processed-flag>
        processed: bool,

        /// Optionally, a version pending upgrade.
        pending_upgrade: Option<VersionUpgrade>,

        waiting: Option<ConnectionWait>,

        id: Uuid,

        /// <https://storage.spec.whatwg.org/#storage-proxy-map>
        proxy_map: StorageProxyMap,
    },
    Delete {
        sender: GenericCallback<ConnectionMsg>,
        db_name: String,
        processed: bool,
        waiting: Option<ConnectionWait>,
        id: Uuid,
        proxy_map: StorageProxyMap,
    },
}

#[derive(MallocSizeOf)]
struct ConnectionWait {
    old_version: u64,
    new_version: Option<u64>,
    pending_close: HashSet<Uuid>,
    pending_versionchange: HashSet<Uuid>,
    blocked_sent: bool,
}

impl ConnectionWait {
    fn notify(
        connections: Option<&HashMap<Uuid, Connection>>,
        request_id: Uuid,
        name: &str,
        old_version: u64,
        new_version: Option<u64>,
    ) -> Self {
        let mut wait = Self {
            old_version,
            new_version,
            pending_close: HashSet::new(),
            pending_versionchange: HashSet::new(),
            blocked_sent: false,
        };
        for (&id, connection) in connections.into_iter().flatten() {
            if id == request_id {
                continue;
            }
            wait.pending_close.insert(id);
            if !connection.close_pending &&
                connection
                    .sender
                    .send(ConnectionMsg::VersionChange {
                        id,
                        request_id,
                        name: name.into(),
                        version: new_version,
                        old_version,
                    })
                    .is_ok()
            {
                wait.pending_versionchange.insert(id);
            }
        }
        wait
    }
}

impl OpenRequest {
    fn get_id(&self) -> Uuid {
        match self {
            Self::Open { id, .. } | Self::Delete { id, .. } => *id,
        }
    }

    fn is_open(&self) -> bool {
        matches!(self, Self::Open { .. })
    }

    fn is_pending(&self) -> bool {
        match self {
            Self::Open {
                processed,
                pending_upgrade,
                ..
            } => !processed || pending_upgrade.is_some(),
            Self::Delete { processed, .. } => !processed,
        }
    }

    fn waiting_mut(&mut self) -> &mut Option<ConnectionWait> {
        match self {
            Self::Open { waiting, .. } | Self::Delete { waiting, .. } => waiting,
        }
    }

    /// Once all versionchange events have fired, notify a blocked request or
    /// allow it to proceed if no connections remain.
    fn ready_after_notifications(&mut self) -> bool {
        let (Some(wait), sender, name, id) = (match self {
            Self::Open {
                waiting,
                sender,
                db_name,
                id,
                ..
            } |
            Self::Delete {
                waiting,
                sender,
                db_name,
                id,
                ..
            } => (waiting, sender, db_name, id),
        }) else {
            return false;
        };
        if !wait.pending_versionchange.is_empty() {
            return false;
        }
        if wait.pending_close.is_empty() {
            return true;
        }
        if !wait.blocked_sent {
            wait.blocked_sent = true;
            let _ = sender.send(ConnectionMsg::Blocked {
                name: name.clone(),
                id: *id,
                old_version: wait.old_version,
                version: wait.new_version,
            });
        }
        false
    }

    /// Abort the open or delete request, returning any upgrade to roll back.
    fn abort(&self) -> Option<VersionUpgrade> {
        match self {
            Self::Open {
                sender,
                db_name,
                pending_upgrade,
                id,
                ..
            } => {
                let _ = sender.send(ConnectionMsg::AbortError {
                    name: db_name.clone(),
                    id: *id,
                });
                pending_upgrade.clone()
            },
            Self::Delete {
                sender,
                db_name,
                id,
                ..
            } => {
                let _ = sender.send(ConnectionMsg::DeleteResult {
                    name: db_name.clone(),
                    id: *id,
                    result: Err(BackendError::Abort),
                });
                None
            },
        }
    }
}

#[derive(Clone, MallocSizeOf)]
struct VersionUpgrade {
    old: u64,
    new: u64,
    transaction: u64,
}

/// <https://w3c.github.io/IndexedDB/#connection>
#[derive(MallocSizeOf)]
struct Connection {
    /// <https://w3c.github.io/IndexedDB/#connection-close-pending-flag>
    close_pending: bool,

    /// The callback used to send a result to script.
    sender: GenericCallback<ConnectionMsg>,
}

struct IndexedDBManager {
    port: GenericReceiver<IndexedDBThreadMsg>,
    manager_sender: GenericSender<IndexedDBThreadMsg>,
    databases: HashMap<IndexedDBDescription, IndexedDBEnvironment<SqliteEngine>>,
    thread_pool: Arc<ThreadPool>,

    /// A global counter to produce unique transaction ids.
    /// TODO: remove once db connections lifecyle is managed.
    /// A global counter is only necessary because of how deleting a db currently
    /// does not wait for connection to close and transactions to finish.
    serial_number_counter: u64,

    /// <https://w3c.github.io/IndexedDB/#connection-queue>
    connection_queues: HashMap<IndexedDBDescription, VecDeque<OpenRequest>>,

    /// <https://w3c.github.io/IndexedDB/#connection>
    connections: HashMap<IndexedDBDescription, HashMap<Uuid, Connection>>,
}

impl IndexedDBManager {
    fn new(
        port: GenericReceiver<IndexedDBThreadMsg>,
        manager_sender: GenericSender<IndexedDBThreadMsg>,
    ) -> IndexedDBManager {
        debug!("New indexedDBManager");

        IndexedDBManager {
            port,
            manager_sender,
            databases: HashMap::new(),
            thread_pool: ThreadPool::global(),
            serial_number_counter: 0,
            connection_queues: Default::default(),
            connections: Default::default(),
        }
    }
}

impl IndexedDBManager {
    fn start(&mut self) {
        loop {
            // FIXME:(arihant2math) No message *most likely* means that
            // the ipc sender has been dropped, so we break the look
            let message = match self.port.recv() {
                Ok(msg) => msg,
                Err(ReceiveError::Disconnected) => {
                    break;
                },
                Err(e) => {
                    warn!("Error in IndexedDB thread: {e:?}");
                    continue;
                },
            };
            match message {
                IndexedDBThreadMsg::Sync(SyncOperation::Exit(sender)) => {
                    let _ = sender.send(());
                    break;
                },
                IndexedDBThreadMsg::Sync(operation) => {
                    self.handle_sync_operation(operation);
                },
                IndexedDBThreadMsg::Async(
                    origin,
                    db_name,
                    store_name,
                    txn,
                    _request_id,
                    _mode,
                    operation,
                ) => {
                    if let Some(db) = self.get_database_mut(origin.clone(), db_name.clone()) {
                        // Queues an operation for a transaction without starting it
                        db.queue_operation(store_name, txn, operation);
                        db.schedule_transactions(origin, &db_name);
                    } else {
                        operation.notify_error(BackendError::DbNotFound);
                    }
                },
                IndexedDBThreadMsg::EngineTxnBatchComplete {
                    origin,
                    db_name,
                    txn,
                } => {
                    let Some(db) = self.get_database_mut(origin.clone(), db_name.clone()) else {
                        continue;
                    };
                    db.running_readonly.remove(&txn);
                    if db.running_readwrite == Some(txn) {
                        db.running_readwrite = None;
                    }
                    if db.txn_info.get(&txn).is_some_and(|info| info.abandoned) {
                        self.finish_transaction_and_resume(origin, db_name, txn);
                    } else if !db.abort(&origin, &db_name, txn) {
                        db.schedule_transactions(origin.clone(), &db_name);
                        if db.can_notify_txn_maybe_commit(txn) {
                            self.handle_txn_maybe_commit(origin, db_name, txn);
                        }
                    }
                },
                IndexedDBThreadMsg::CollectMemoryReport(sender) => {
                    let reports = self.collect_memory_reports();
                    sender.send(ProcessReports::new(reports));
                },
                IndexedDBThreadMsg::AsyncSchemaOperation {
                    origin,
                    database_name,
                    store_name,
                    operation,
                    transaction_serial_number,
                } => {
                    if let Some(database) =
                        self.get_database_mut(origin.clone(), database_name.clone())
                    {
                        // Queues an operation for a transaction without starting it
                        database.queue_operation(
                            store_name,
                            transaction_serial_number,
                            AsyncOperation::Schema(operation),
                        );
                        database.schedule_transactions(origin, &database_name);
                    } else {
                        operation.notify_error(BackendError::DbNotFound);
                    }
                },
            }
        }
    }

    fn dispatch_txn_maybe_commit(&self, origin: ImmutableOrigin, db_name: String, txn: u64) {
        let key = IndexedDBDescription {
            origin,
            name: db_name.clone(),
        };
        let Some(info) = self
            .databases
            .get(&key)
            .and_then(|db| db.txn_info.get(&txn))
        else {
            return;
        };
        if let Some(connection) = self
            .connections
            .get(&key)
            .and_then(|connections| connections.get(&info.connection))
        {
            let _ = connection
                .sender
                .send(ConnectionMsg::TxnMaybeCommit { db_name, txn });
        }
    }

    fn handle_txn_maybe_commit(&mut self, origin: ImmutableOrigin, db_name: String, txn: u64) {
        let key = IndexedDBDescription {
            origin: origin.clone(),
            name: db_name.clone(),
        };
        let (callbacks, result) = {
            let Some(db) = self.databases.get_mut(&key) else {
                return;
            };
            if !db.can_commit_now(txn) {
                return;
            }
            let callbacks = db.take_pending_commit_callbacks(txn);
            let result = if callbacks.is_empty() {
                Ok(())
            } else {
                db.commit_transaction(txn)
            };
            (callbacks, result)
        };

        if callbacks.is_empty() {
            self.dispatch_txn_maybe_commit(origin, db_name, txn);
            return;
        }

        for callback in callbacks {
            if callback
                .send(TxnCompleteMsg {
                    origin: origin.clone(),
                    db_name: db_name.clone(),
                    txn,
                    result: result.clone(),
                })
                .is_err()
            {
                error!(
                    "Failed to send deferred commit completion for db '{}' txn {}.",
                    db_name, txn
                );
            }
        }
    }

    /// Handle when an upgrade transaction finishes in script.
    fn handle_upgrade_transaction_finished(
        &mut self,
        name: String,
        origin: ImmutableOrigin,
        txn: u64,
        committed: bool,
    ) {
        let key = IndexedDBDescription {
            name: name.clone(),
            origin: origin.clone(),
        };

        if committed {
            let Some(queue) = self.connection_queues.get_mut(&key) else {
                return debug_assert!(false, "A connection queue should exist.");
            };
            let Some(front) = queue.front() else {
                return debug_assert!(false, "A pending open request should exist.");
            };
            let OpenRequest::Open {
                pending_upgrade: Some(pending_upgrade),
                ..
            } = front
            else {
                return;
            };
            if pending_upgrade.transaction != txn {
                return;
            }

            let Some(open_request) = queue.pop_front() else {
                return;
            };
            let OpenRequest::Open {
                sender,
                db_name,
                version: _,
                processed: _,
                pending_upgrade: Some(pending_upgrade),
                waiting: _,
                id,
                proxy_map: _,
            } = open_request
            else {
                return;
            };
            let VersionUpgrade { new, .. } = pending_upgrade;
            let object_store_names = self
                .databases
                .get(&key)
                .and_then(|db| db.object_store_names().ok())
                .unwrap_or_default();
            if sender
                .send(ConnectionMsg::Connection {
                    id,
                    name: db_name,
                    version: new,
                    upgraded: true,
                    object_store_names,
                })
                .is_err()
            {
                error!("Failed to send ConnectionMsg::Connection to script.");
            };

            self.advance_connection_queue(key);
            return;
        }

        let (request_id, proxy_map) = {
            let Some(queue) = self.connection_queues.get_mut(&key) else {
                return debug_assert!(false, "A connection queue should exist.");
            };
            let Some(front) = queue.front() else {
                return debug_assert!(false, "A pending open request should exist.");
            };
            let OpenRequest::Open {
                pending_upgrade: Some(pending_upgrade),
                id,
                proxy_map,
                ..
            } = front
            else {
                return;
            };
            if pending_upgrade.transaction != txn {
                return;
            }
            (*id, (*proxy_map).clone())
        };

        self.abort_pending_upgrade(name, request_id, origin, &proxy_map);
    }

    /// Run the next open request in the queue.
    fn advance_connection_queue(&mut self, key: IndexedDBDescription) {
        loop {
            let is_open = {
                let Some(queue) = self.connection_queues.get_mut(&key) else {
                    return;
                };
                if queue.is_empty() {
                    return;
                }
                queue.front().expect("Queue is not empty.").is_open()
            };

            if is_open {
                self.open_database(key.clone());
            } else {
                self.delete_database(key.clone());
            }

            let was_pruned = self.maybe_remove_front_from_queue(&key);

            if !was_pruned {
                // A queued open or deletion can wait for existing connections.
                break;
            }
        }
    }

    /// Remove the record at the front if it is not pending.
    fn maybe_remove_front_from_queue(&mut self, key: &IndexedDBDescription) -> bool {
        let (is_empty, was_pruned) = {
            let Some(queue) = self.connection_queues.get_mut(key) else {
                debug_assert!(false, "A connection queue should exist.");
                return false;
            };
            let mut pruned = false;
            let front_is_pending = queue.front().map(|record| record.is_pending());
            if let Some(is_pending) = front_is_pending &&
                !is_pending
            {
                queue.pop_front().expect("Queue has a non-pending item.");
                pruned = true
            }
            (queue.is_empty(), pruned)
        };
        if is_empty {
            self.connection_queues.remove(key);
        }
        was_pruned
    }

    fn remove_connection(&mut self, key: &IndexedDBDescription, id: &Uuid) {
        let is_empty = {
            let Some(connections) = self.connections.get_mut(key) else {
                return debug!("Connection already removed.");
            };
            connections.remove(id);
            connections.is_empty()
        };

        if is_empty {
            self.connections.remove(key);
        }
    }

    /// Revert the backing database state after aborting an upgrade transaction.
    ///
    /// <https://w3c.github.io/IndexedDB/#abort-an-upgrade-transaction>
    /// IndexedDB §5.8 step 3 restores the previous version, or `0` if the database
    /// was newly created. Step 4 restores the previous object store set, or the
    /// empty set if the database was newly created. Servo eagerly creates the
    /// backing database with version `0` and no stores during open, so aborting
    /// that first upgrade must roll back to the pre-creation state by deleting the
    /// placeholder backing store entirely.
    ///
    /// Related: <https://github.com/servo/servo/pull/42998>
    fn revert_aborted_upgrade(
        &mut self,
        key: &IndexedDBDescription,
        upgrade: &VersionUpgrade,
        proxy_map: &StorageProxyMap,
    ) {
        let Some(db) = self.databases.get_mut(key) else {
            return debug_assert!(false, "Db should have been created");
        };
        db.rollback_write(upgrade.transaction);
        db.finish_transaction(upgrade.transaction);

        // The owner can disappear after SQLite commits and before script
        // acknowledges completion. Preserve the committed database in that case.
        if upgrade.old == 0 && matches!(db.version(), Ok(0)) {
            if let Some(db) = self.databases.remove(key) {
                // Note: ensure db is dropped before deleting directory,
                // to get around windows file locks.
                drop(db);
                let response = proxy_map
                    .handle
                    .delete_database(proxy_map.bottle_id, key.name.clone())
                    .recv();
                if response.is_err() {
                    error!("Failed to communicate with client storage.");
                    return;
                }
                if response.unwrap().is_err() {
                    error!("Failed to delete database {:?}", key.name);
                }
            }
        }
    }

    /// Aborting the current upgrade for an origin.
    /// <https://w3c.github.io/IndexedDB/#abort-an-upgrade-transaction>
    fn abort_pending_upgrade(
        &mut self,
        name: String,
        id: Uuid,
        origin: ImmutableOrigin,
        proxy_map: &StorageProxyMap,
    ) {
        let key = IndexedDBDescription { name, origin };
        let upgrade = {
            let Some(queue) = self.connection_queues.get_mut(&key) else {
                return debug_assert!(
                    false,
                    "There should be a connection queue for the aborted upgrade."
                );
            };
            let Some(open_request) = queue.pop_front() else {
                return debug_assert!(false, "There should be an open request to upgrade.");
            };
            if open_request.get_id() != id {
                return debug_assert!(
                    false,
                    "Open request to abort should be at the head of the queue."
                );
            }
            open_request.abort()
        };
        if let Some(upgrade) = upgrade {
            self.revert_aborted_upgrade(&key, &upgrade, proxy_map);
        }

        self.remove_connection(&key, &id);

        self.advance_connection_queue(key);
    }

    /// Aborting all upgrades for an origin
    // https://w3c.github.io/IndexedDB/#abort-an-upgrade-transaction
    fn abort_pending_upgrades(
        &mut self,
        pending_upgrades: HashMap<String, HashSet<Uuid>>,
        origin: ImmutableOrigin,
        proxy_map: StorageProxyMap,
    ) {
        for (name, ids) in pending_upgrades.into_iter() {
            let mut upgrade_to_revert: Option<VersionUpgrade> = None;
            let key = IndexedDBDescription {
                name: name.clone(),
                origin: origin.clone(),
            };
            let mut removed_front = false;
            if let Some(queue) = self.connection_queues.get_mut(&key) {
                removed_front = queue
                    .front()
                    .is_some_and(|request| ids.contains(&request.get_id()));
                queue.retain(|request| {
                    if !ids.contains(&request.get_id()) {
                        return true;
                    }
                    if let Some(upgrade) = request.abort() {
                        upgrade_to_revert = Some(upgrade);
                    }
                    false
                });
                if queue.is_empty() {
                    self.connection_queues.remove(&key);
                }
            }
            if let Some(upgrade) = upgrade_to_revert {
                self.revert_aborted_upgrade(&key, &upgrade, &proxy_map);
            }
            if let Some(wait) = self
                .connection_queues
                .get_mut(&key)
                .and_then(VecDeque::front_mut)
                .and_then(|request| request.waiting_mut().as_mut())
            {
                wait.pending_versionchange
                    .retain(|connection| !ids.contains(connection));
            }
            let mut finished = Vec::new();
            if let Some(db) = self.databases.get_mut(&key) {
                for (txn, info) in &mut db.txn_info {
                    if ids.contains(&info.connection) {
                        info.abandoned = true;
                        if let Some(transaction) = db.transactions.get(txn) {
                            transaction.cancelled.store(true, Ordering::Release);
                        }
                        if db.running_readwrite != Some(*txn) && !db.running_readonly.contains(txn)
                        {
                            finished.push(*txn);
                        }
                    }
                }
            }
            for id in ids {
                self.close_database(origin.clone(), id, name.clone());
            }
            if removed_front && self.connection_queues.contains_key(&key) {
                self.advance_connection_queue(key);
            }
            for txn in finished {
                self.finish_transaction_and_resume(origin.clone(), name.clone(), txn);
            }
        }
    }

    /// <https://w3c.github.io/IndexedDB/#open-a-database-connection>
    fn open_a_database_connection(
        &mut self,
        sender: GenericCallback<ConnectionMsg>,
        origin: ImmutableOrigin,
        db_name: String,
        version: Option<u64>,
        id: Uuid,
        proxy_map: StorageProxyMap,
    ) {
        let key = IndexedDBDescription {
            name: db_name.clone(),
            origin,
        };
        let open_request = OpenRequest::Open {
            sender,
            db_name,
            version,
            processed: false,
            waiting: None,
            pending_upgrade: None,
            id,
            proxy_map,
        };
        let should_continue = {
            // Step 1: Let queue be the connection queue for storageKey and name.
            let queue = self.connection_queues.entry(key.clone()).or_default();

            // Step 2: Add request to queue.
            queue.push_back(open_request);
            queue.len() == 1
        };

        // Step 3: Wait until all previous requests in queue have been processed.
        if should_continue {
            self.open_database(key.clone());
            self.maybe_remove_front_from_queue(&key);
        }
    }

    fn get_database(
        &self,
        origin: ImmutableOrigin,
        db_name: String,
    ) -> Option<&IndexedDBEnvironment<SqliteEngine>> {
        let idb_description = IndexedDBDescription {
            origin,
            name: db_name,
        };

        self.databases.get(&idb_description)
    }

    fn get_database_mut(
        &mut self,
        origin: ImmutableOrigin,
        db_name: String,
    ) -> Option<&mut IndexedDBEnvironment<SqliteEngine>> {
        let idb_description = IndexedDBDescription {
            origin,
            name: db_name,
        };

        self.databases.get_mut(&idb_description)
    }

    /// <https://w3c.github.io/IndexedDB/#upgrade-a-database>
    /// To upgrade a database with connection (a connection),
    /// a new version, and a request, run these steps:
    fn upgrade_database(&mut self, key: IndexedDBDescription, new_version: u64) {
        let Some(queue) = self.connection_queues.get_mut(&key) else {
            return debug_assert!(false, "A connection queue should exist.");
        };
        let Some(open_request) = queue.front_mut() else {
            return debug_assert!(false, "An open request should be in the queue.");
        };
        let OpenRequest::Open {
            sender,
            db_name,
            version: _,
            processed,
            id,
            waiting,
            pending_upgrade,
            proxy_map: _,
        } = open_request
        else {
            return;
        };

        *waiting = None;
        // Step 1: Let db be connection’s database.
        let db = self
            .databases
            .get_mut(&key)
            .expect("Db should have been opened.");

        // Step 2: Let transaction be a new upgrade transaction with connection used as connection.
        let transaction = self.serial_number_counter;
        self.serial_number_counter += 1;

        // Step 3: Set transaction’s scope to connection’s object store set.
        let scope = db
            .object_store_names()
            .expect("Fetching object store names should not fail.");

        let old_version = db.version().expect("DB should have a version.");

        // The version and every operation in this upgrade share a SQLite
        // transaction so abort restores both schema and records.
        if let Err(error) = db.engine.begin_write(transaction, Some(new_version)) {
            *processed = true;
            let connection_id = *id;
            let _ = sender.send(ConnectionMsg::DatabaseError {
                id: connection_id,
                name: db_name.clone(),
                error: backend_error_from_sqlite_error(error),
            });
            self.remove_connection(&key, &connection_id);
            return;
        }
        db.active_writer = Some(transaction);
        db.register_transaction(
            transaction,
            *id,
            IndexedDBTxnMode::Versionchange,
            scope.clone(),
        );

        // Step 9: Set request’s processed flag to true.
        *processed = true;
        let _ = pending_upgrade.insert(VersionUpgrade {
            old: old_version,
            new: new_version,
            transaction,
        });

        // Step 10: Queue a database task to run these steps.
        if sender
            .send(ConnectionMsg::Upgrade {
                id: *id,
                name: db_name.clone(),
                version: new_version,
                old_version,
                transaction,
                object_store_names: scope,
            })
            .is_err()
        {
            error!("Couldn't queue task for indexeddb upgrade event.");
            self.handle_upgrade_transaction_finished(key.name, key.origin, transaction, false);
        }

        // Step 11: Wait for transaction to finish.
        // Queue progression remains blocked while `pending_upgrade` is set.
    }

    fn handle_version_change_done(
        &mut self,
        key: IndexedDBDescription,
        connection: Uuid,
        request_id: Uuid,
    ) {
        let Some(request) = self
            .connection_queues
            .get_mut(&key)
            .and_then(VecDeque::front_mut)
        else {
            return;
        };
        if request.get_id() != request_id {
            return;
        }
        if let Some(wait) = request.waiting_mut() {
            wait.pending_versionchange.remove(&connection);
        }
        self.continue_connection_request(key);
    }

    fn continue_connection_request(&mut self, key: IndexedDBDescription) {
        let Some(request) = self
            .connection_queues
            .get_mut(&key)
            .and_then(VecDeque::front_mut)
        else {
            return;
        };
        if !request.ready_after_notifications() {
            return;
        }
        match request {
            OpenRequest::Open {
                version: Some(version),
                ..
            } => {
                let version = *version;
                self.upgrade_database(key.clone(), version);
            },
            OpenRequest::Delete { .. } => self.delete_database(key.clone()),
            OpenRequest::Open { .. } => unreachable!("A waiting open request has a target version"),
        }
        if self.maybe_remove_front_from_queue(&key) {
            self.advance_connection_queue(key);
        }
    }

    /// <https://w3c.github.io/IndexedDB/#open-a-database-connection>
    /// The part where the open request is ready for processing.
    fn open_database(&mut self, key: IndexedDBDescription) {
        let Some(queue) = self.connection_queues.get_mut(&key) else {
            return debug_assert!(false, "A connection queue should exist.");
        };
        let Some(open_request) = queue.front_mut() else {
            return debug_assert!(false, "An open request should be in the queue.");
        };
        let OpenRequest::Open {
            sender,
            db_name,
            version,
            id,
            processed,
            pending_upgrade: _pending_upgrade,
            waiting,
            proxy_map,
        } = open_request
        else {
            return debug_assert!(
                false,
                "An request to open a connection should be in the queue."
            );
        };

        let requested_version = *version;

        // Step 4: Let db be the database named name in origin, or null otherwise.
        let db_version = match self.databases.entry(key.clone()) {
            Entry::Vacant(e) => {
                // Step 5: If version is undefined, let version be 1 if db is null, or db’s version otherwise.
                // Note: done below with the zero as first tuple item.

                // https://www.w3.org/TR/IndexedDB/#open-a-database-connection
                // Step 6: If db is null, let db be a new database
                // with name name, version 0 (zero), and with no object stores.
                // If this fails for any reason, return an appropriate error
                // (e.g. a "QuotaExceededError" or "UnknownError" DOMException).
                let Ok(response) = proxy_map
                    .handle
                    .create_database(proxy_map.bottle_id, db_name.clone())
                    .recv()
                else {
                    if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                        id: *id,
                        name: db_name.clone(),
                        error: BackendError::DbErr(
                            "Failed to communicate with client storage.".to_string(),
                        ),
                    }) {
                        debug!("Script exit during indexeddb database open {:?}", e);
                    }
                    return;
                };
                let (path, created) = match response {
                    Ok((path, created)) => (path, created),
                    Err(err) => {
                        if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                            id: *id,
                            name: db_name.clone(),
                            error: BackendError::DbErr(format!("{err:?}")),
                        }) {
                            debug!("Script exit during indexeddb database open {:?}", e);
                        }
                        return;
                    },
                };
                let engine = match SqliteEngine::new(path, created, &key, self.thread_pool.clone())
                {
                    Ok(engine) => engine,
                    Err(err) => {
                        let error = backend_error_from_sqlite_error(err);
                        if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                            id: *id,
                            name: db_name.clone(),
                            error,
                        }) {
                            debug!("Script exit during indexeddb database open {:?}", e);
                        }
                        *processed = true;
                        return;
                    },
                };
                let created_db_path = engine.created_db_path();
                let db = IndexedDBEnvironment::new(engine, self.manager_sender.clone());
                let db_version = match db.version() {
                    Ok(version) => version,
                    Err(err) => {
                        let error = backend_error_from_sqlite_error(err);
                        if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                            id: *id,
                            name: db_name.clone(),
                            error,
                        }) {
                            debug!("Script exit during indexeddb database open {:?}", e);
                        }
                        *processed = true;
                        return;
                    },
                };

                *version = if created_db_path {
                    Some(requested_version.unwrap_or(1))
                } else {
                    Some(requested_version.unwrap_or(db_version))
                };

                e.insert(db);
                db_version
            },
            Entry::Occupied(db) => {
                let db_version = match db.get().version() {
                    Ok(version) => version,
                    Err(err) => {
                        let error = backend_error_from_sqlite_error(err);
                        if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                            id: *id,
                            name: db_name.clone(),
                            error,
                        }) {
                            debug!("Script exit during indexeddb database open {:?}", e);
                        }
                        *processed = true;
                        return;
                    },
                };
                // Step 5: If version is undefined, let version be 1 if db is null, or db’s version otherwise.
                *version = Some(requested_version.unwrap_or(db_version));
                db_version
            },
        };

        let Some(version) = *version else {
            return debug_assert!(
                false,
                "An upgrade version should have been determined by now."
            );
        };

        // Step 7: If db’s version is greater than version,
        // return a newly created "VersionError" DOMException
        // and abort these steps.
        if version < db_version {
            if sender
                .send(ConnectionMsg::VersionError {
                    name: db_name.clone(),
                    id: *id,
                })
                .is_err()
            {
                debug!("Script exit during indexeddb database open");
            }
            *processed = true;
            return;
        }

        // Step 8: Let connection be a new connection to db.
        // Step 9: Set connection’s version to version.
        let connection = Connection {
            close_pending: false,
            sender: sender.clone(),
        };
        let entry = self.connections.entry(key.clone()).or_default();
        entry.insert(*id, connection);

        if db_version < version {
            let wait = ConnectionWait::notify(Some(entry), *id, db_name, db_version, Some(version));
            *waiting = Some(wait);
            if open_request.ready_after_notifications() {
                self.upgrade_database(key, version);
            }
            return;
        }

        // Step 11:
        let object_store_names = self
            .databases
            .get(&key)
            .and_then(|db| db.object_store_names().ok())
            .unwrap_or_default();
        *processed = true;
        if sender
            .send(ConnectionMsg::Connection {
                name: db_name.clone(),
                id: *id,
                version: db_version,
                upgraded: false,
                object_store_names,
            })
            .is_err()
        {
            error!("Failed to send ConnectionMsg::Connection to script.");
        };
    }

    /// <https://w3c.github.io/IndexedDB/#delete-a-database>
    fn start_delete_database(
        &mut self,
        key: IndexedDBDescription,
        id: Uuid,
        proxy_map: StorageProxyMap,
        sender: GenericCallback<ConnectionMsg>,
    ) {
        let queue = self.connection_queues.entry(key.clone()).or_default();
        queue.push_back(OpenRequest::Delete {
            sender,
            db_name: key.name.clone(),
            processed: false,
            waiting: None,
            proxy_map,
            id,
        });
        if queue.len() == 1 {
            self.advance_connection_queue(key);
        }
    }

    /// <https://w3c.github.io/IndexedDB/#delete-a-database>
    fn delete_database(&mut self, key: IndexedDBDescription) {
        let Some(request) = self
            .connection_queues
            .get_mut(&key)
            .and_then(VecDeque::front_mut)
        else {
            return;
        };
        let OpenRequest::Delete {
            waiting,
            proxy_map,
            sender,
            id,
            processed,
            ..
        } = request
        else {
            return;
        };

        // Look up persisted databases even if this browser session has never opened them.
        if waiting.is_none() {
            let version = if let Some(db) = self.databases.get(&key) {
                db.version()
                    .map(Some)
                    .map_err(backend_error_from_sqlite_error)
            } else {
                Self::persisted_version(proxy_map, &key.name)
            };
            match version {
                Ok(Some(version)) => {
                    *waiting = Some(ConnectionWait::notify(
                        self.connections.get(&key),
                        *id,
                        &key.name,
                        version,
                        None,
                    ));
                },
                Ok(None) | Err(_) => {
                    let result = version.map(|version| version.unwrap_or(0));
                    *processed = true;
                    let _ = sender.send(ConnectionMsg::DeleteResult {
                        name: key.name,
                        id: *id,
                        result,
                    });
                    return;
                },
            }
        }

        if !request.ready_after_notifications() ||
            self.databases
                .get(&key)
                .is_some_and(|db| !db.txn_info.is_empty())
        {
            return;
        }

        let OpenRequest::Delete {
            waiting: Some(wait),
            proxy_map,
            sender,
            id,
            processed,
            ..
        } = request
        else {
            unreachable!("A ready delete request has an old version");
        };
        // Close SQLite before removing its files, including on Windows.
        drop(self.databases.remove(&key));
        let result = proxy_map
            .handle
            .delete_database(proxy_map.bottle_id, key.name.clone())
            .recv()
            .map_err(|error| {
                BackendError::DbErr(format!("Database delete reply failed: {error:?}"))
            })
            .and_then(|result| result.map_err(BackendError::DbErr))
            .map(|()| wait.old_version);
        *processed = true;
        let _ = sender.send(ConnectionMsg::DeleteResult {
            name: key.name,
            id: *id,
            result,
        });
    }

    fn persisted_version(proxy_map: &StorageProxyMap, name: &str) -> BackendResult<Option<u64>> {
        let path = proxy_map
            .handle
            .find_database(proxy_map.bottle_id, name.into())
            .recv()
            .map_err(|error| {
                BackendError::DbErr(format!("Database lookup reply failed: {error:?}"))
            })?
            .map_err(BackendError::DbErr)?;
        path.map(|path| {
            SqliteEngine::version_at_path(&path).map_err(backend_error_from_sqlite_error)
        })
        .transpose()
    }

    /// <https://w3c.github.io/IndexedDB/#closing-connection>
    fn close_database(&mut self, origin: ImmutableOrigin, id: Uuid, name: String) {
        let key = IndexedDBDescription { origin, name };
        if let Some(connection) = self
            .connections
            .get_mut(&key)
            .and_then(|connections| connections.get_mut(&id))
        {
            connection.close_pending = true;
        }
        if self
            .databases
            .get(&key)
            .is_some_and(|db| db.txn_info.values().any(|info| info.connection == id))
        {
            return;
        }

        self.remove_connection(&key, &id);
        if let Some(wait) = self
            .connection_queues
            .get_mut(&key)
            .and_then(VecDeque::front_mut)
            .and_then(|request| request.waiting_mut().as_mut())
        {
            wait.pending_close.remove(&id);
        }
        self.continue_connection_request(key);
    }

    fn finish_transaction_and_resume(
        &mut self,
        origin: ImmutableOrigin,
        db_name: String,
        txn: u64,
    ) {
        let key = IndexedDBDescription {
            origin: origin.clone(),
            name: db_name.clone(),
        };
        let Some(db) = self.databases.get_mut(&key) else {
            return;
        };
        let connection = db.txn_info.get(&txn).map(|info| info.connection);
        db.finish_transaction(txn);
        db.schedule_transactions(origin.clone(), &db_name);
        let candidates = db.maybe_commit_candidates();
        if let Some(id) = connection &&
            self.connections
                .get(&key)
                .and_then(|connections| connections.get(&id))
                .is_some_and(|connection| connection.close_pending)
        {
            self.close_database(origin.clone(), id, db_name.clone());
        }
        if self
            .connection_queues
            .get(&key)
            .and_then(|queue| queue.front())
            .is_some_and(|request| !request.is_open())
        {
            self.advance_connection_queue(key);
        }
        for candidate in candidates {
            self.handle_txn_maybe_commit(origin.clone(), db_name.clone(), candidate);
        }
    }

    fn handle_sync_operation(&mut self, operation: SyncOperation) {
        match operation {
            SyncOperation::GetDatabases(sender, origin) => {
                // The in-parallel steps of https://www.w3.org/TR/IndexedDB/#dom-idbfactory-databases

                // Step 4.1 Let databases be the set of databases in storageKey.
                // If this cannot be determined for any reason,
                // then queue a database task to reject p with an appropriate error
                // (e.g. an "UnknownError" DOMException) and terminate these steps.
                // TODO: separate database and connection concepts.
                // For now using `self.databases`, which track connections.

                let result = self
                    .databases
                    .iter()
                    .filter(|(description, _)| description.origin == origin)
                    .filter_map(|(description, database)| {
                        // The connection running the upgrade sees the new version,
                        // while databases() takes a snapshot of committed metadata.
                        let version = match self
                            .connection_queues
                            .get(description)
                            .and_then(VecDeque::front)
                        {
                            Some(OpenRequest::Open {
                                pending_upgrade: Some(upgrade),
                                ..
                            }) => Ok(upgrade.old),
                            _ => database.version().map_err(backend_error_from_sqlite_error),
                        };
                        match version {
                            Ok(0) => None,
                            Ok(version) => Some(Ok(DatabaseInfo {
                                name: description.name.clone(),
                                version,
                            })),
                            Err(error) => Some(Err(error)),
                        }
                    })
                    .collect::<BackendResult<Vec<_>>>();

                // Step 4.4: Queue a database task to resolve p with result.
                if sender.send(result).is_err() {
                    debug!("Couldn't send SyncOperation::GetDatabases reply.");
                }
            },
            SyncOperation::CloseDatabase(origin, id, db_name) => {
                self.close_database(origin, id, db_name);
            },
            SyncOperation::OpenDatabase(sender, origin, db_name, version, id, proxy_map) => {
                self.open_a_database_connection(sender, origin, db_name, version, id, proxy_map);
            },
            SyncOperation::AbortPendingUpgrades {
                pending_upgrades,
                origin,
                proxy_map,
            } => {
                self.abort_pending_upgrades(pending_upgrades, origin, proxy_map);
            },
            SyncOperation::DeleteDatabase(callback, origin, db_name, proxy_map, id) => {
                let idb_description = IndexedDBDescription {
                    origin,
                    name: db_name,
                };
                self.start_delete_database(idb_description, id, proxy_map, callback);
            },
            SyncOperation::GetObjectStore(sender, origin, db_name, store_name) => {
                // FIXME:(arihant2math) Should we error out more aggressively here?
                let result = self.get_database(origin, db_name).map(|db| {
                    let key_generator_current_number = db.key_generator_current_number(&store_name);
                    IndexedDBObjectStore {
                        key_path: db.key_path(&store_name),
                        has_key_generator: key_generator_current_number.is_some(),
                        key_generator_current_number,
                        indexes: db.indexes(&store_name).unwrap_or_default(),
                        name: store_name,
                    }
                });
                let _ = sender.send(result.ok_or(BackendError::DbNotFound));
            },
            SyncOperation::Commit(callback, origin, db_name, txn) => {
                // https://w3c.github.io/IndexedDB/#commit-a-transaction
                if let Some(db) = self.get_database_mut(origin.clone(), db_name.clone()) {
                    if db.can_commit_now(txn) {
                        if callback
                            .send(TxnCompleteMsg {
                                origin: origin.clone(),
                                db_name: db_name.clone(),
                                txn,
                                result: db.commit_transaction(txn),
                            })
                            .is_err()
                        {
                            error!(
                                "Failed to send immediate commit completion for db '{}' txn {}.",
                                db_name, txn
                            );
                        }
                    } else {
                        db.queue_pending_commit_callback(txn, callback);
                    }
                    db.schedule_transactions(origin, &db_name);
                } else if callback
                    .send(TxnCompleteMsg {
                        origin,
                        db_name: db_name.clone(),
                        txn,
                        // If the database entry has already been removed, treat commit as a
                        // no-op success so script side completion does not spuriously abort.
                        result: Ok(()),
                    })
                    .is_err()
                {
                    error!(
                        "Failed to send commit completion for missing db '{}' txn {}.",
                        db_name, txn
                    );
                }
            },
            SyncOperation::Abort(abort_callback, origin, db_name, txn) => {
                self.handle_abort(abort_callback, origin, db_name, txn);
            },
            SyncOperation::UpgradeTransactionFinished {
                origin,
                db_name,
                txn,
                committed,
            } => {
                self.handle_upgrade_transaction_finished(db_name, origin, txn, committed);
            },
            SyncOperation::RequestHandled {
                origin,
                db_name,
                txn,
                request_id,
            } => {
                // https://w3c.github.io/IndexedDB/#transaction-lifecycl
                // The implementation must attempt to commit an inactive transaction
                // when all requests placed against the transaction have completed
                // and their returned results handled, no new requests have been
                // placed against the transaction, and the transaction has not been aborted

                let should_notify =
                    if let Some(db) = self.get_database_mut(origin.clone(), db_name.clone()) {
                        db.mark_request_handled(txn, request_id);
                        db.can_notify_txn_maybe_commit(txn)
                    } else {
                        false
                    };
                if should_notify {
                    self.handle_sync_operation(SyncOperation::TxnMaybeCommit {
                        origin,
                        db_name,
                        txn,
                    });
                }
            },
            SyncOperation::TxnMaybeCommit {
                origin,
                db_name,
                txn,
            } => {
                self.handle_txn_maybe_commit(origin, db_name, txn);
            },
            SyncOperation::TransactionFinished {
                origin,
                db_name,
                txn,
            } => {
                self.finish_transaction_and_resume(origin, db_name, txn);
            },
            SyncOperation::CreateTransaction {
                sender,
                origin,
                db_name,
                connection,
                mode,
                scope,
            } => {
                let key = IndexedDBDescription {
                    origin: origin.clone(),
                    name: db_name.clone(),
                };
                if let Some(db) = self.databases.get_mut(&key) {
                    let transaction_id = self.serial_number_counter;
                    self.serial_number_counter += 1;
                    db.register_transaction(transaction_id, connection, mode, scope);
                    db.schedule_transactions(origin, &db_name);
                    let _ = sender.send(Ok(transaction_id));
                } else {
                    let _ = sender.send(Err(BackendError::DbNotFound));
                }
            },
            SyncOperation::UpgradeVersion(sender, origin, db_name, _txn, version) => {
                if let Some(db) = self.get_database_mut(origin, db_name) {
                    if version > db.version().unwrap_or(0) {
                        let _ = db.set_version(version);
                    }
                    // erroring out if the version is not upgraded can be and non-replicable
                    let _ = sender.send(db.version().map_err(backend_error_from_sqlite_error));
                } else {
                    let _ = sender.send(Err(BackendError::DbNotFound));
                }
            },
            SyncOperation::Version(sender, origin, db_name) => {
                if let Some(db) = self.get_database(origin, db_name) {
                    let _ = sender.send(db.version().map_err(backend_error_from_sqlite_error));
                } else {
                    let _ = sender.send(Err(BackendError::DbNotFound));
                }
            },
            SyncOperation::NotifyEndOfVersionChange {
                id,
                request_id,
                name,
                origin,
            } => {
                self.handle_version_change_done(
                    IndexedDBDescription { name, origin },
                    id,
                    request_id,
                );
            },
            SyncOperation::CloseAll(sender) => {
                self.connection_queues.clear();
                self.connections.clear();
                self.databases.clear();
                let _ = sender.send(());
            },
            SyncOperation::Exit(_) => {
                unreachable!("We must've already broken out of event loop.");
            },
        }
    }

    /// Handling for the `Abort` message which will call [`Self::abort`] if the transaction
    /// being aborted is not ongoing. If the transaction is in process, abort is delayed until
    /// the batch finishes.
    fn handle_abort(
        &mut self,
        abort_callback: GenericCallback<TxnCompleteMsg>,
        origin: ImmutableOrigin,
        database_name: String,
        transaction: u64,
    ) {
        let message = || TxnCompleteMsg {
            origin: origin.clone(),
            db_name: database_name.clone(),
            txn: transaction,
            result: Err(BackendError::Abort),
        };

        let Some(database) = self.get_database_mut(origin.clone(), database_name.clone()) else {
            // We didn't find the database, so just treat the transaction as aborted.
            if abort_callback.send(message()).is_err() {
                error!(
                    "Failed to send abort completion for database \
                    '{database_name}' transaction {transaction}.",
                );
            }
            return;
        };

        if let Some(active) = database.transactions.get(&transaction) {
            active.cancelled.store(true, Ordering::Release);
        }
        database
            .pending_abort_callbacks
            .entry(transaction)
            .or_default()
            .push(abort_callback);

        // If the transaction is running wait to abort until after it finishes to actually
        // abort.
        if database.running_readwrite == Some(transaction) ||
            database.running_readonly.contains(&transaction)
        {
            return;
        }

        database.abort(&origin, &database_name, transaction);
    }

    fn collect_memory_reports(&self) -> Vec<Report> {
        let mut reports = vec![];
        perform_memory_report(|ops| {
            reports.push(Report {
                path: path!["indexeddb"],
                kind: ReportKind::ExplicitJemallocHeapSize,
                size: self.connections.size_of(ops) +
                    self.databases.size_of(ops) +
                    self.connection_queues.size_of(ops),
            });
        });
        reports
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use profile_traits::generic_callback::GenericCallback;
    use servo_base::generic_channel;
    use servo_base::id::{PipelineNamespace, PipelineNamespaceId, TEST_PAINTER_ID, WebViewId};
    use servo_base::threadpool::ThreadPool;
    use servo_url::ServoUrl;
    use storage_traits::client_storage::{
        ClientStorageThreadHandle, ClientStorageThreadMessage, StorageIdentifier, StorageType,
    };
    use storage_traits::indexeddb::ConnectionMsg;
    use uuid::Uuid;

    use super::{IndexedDBDescription, IndexedDBManager};
    use crate::ClientStorageThreadFactory;
    use crate::indexeddb::engines::{KvsEngine, SqliteEngine};

    #[test]
    fn deletes_persisted_database_without_an_open_connection() {
        PipelineNamespace::install(PipelineNamespaceId(1));
        let directory = tempfile::tempdir().unwrap();
        let storage: ClientStorageThreadHandle =
            ClientStorageThreadFactory::new(Some(directory.path().to_path_buf()), false);
        let key = IndexedDBDescription {
            origin: ServoUrl::parse("https://example.test").unwrap().origin(),
            name: "existing".into(),
        };
        let proxy = storage
            .obtain_a_storage_bottle_map(
                StorageType::Local,
                Some(WebViewId::new(TEST_PAINTER_ID)),
                StorageIdentifier::IndexedDB,
                key.origin.clone(),
            )
            .recv()
            .unwrap()
            .unwrap();
        let (path, created) = storage
            .create_database(proxy.bottle_id, key.name.clone())
            .recv()
            .unwrap()
            .unwrap();
        let db = SqliteEngine::new(path.clone(), created, &key, ThreadPool::global()).unwrap();
        db.set_version(7).unwrap();
        drop(db);

        let (sender, receiver) = generic_channel::channel().unwrap();
        let mut manager = IndexedDBManager::new(receiver, sender);
        let id = Uuid::new_v4();
        let (reply, replies) = mpsc::channel();
        manager.start_delete_database(
            key.clone(),
            id,
            proxy.clone(),
            GenericCallback::new(move |message| reply.send(message.unwrap()).unwrap()).unwrap(),
        );
        let result = replies.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(
            result,
            ConnectionMsg::DeleteResult { name, id: completed, result: Ok(7) }
                if name == key.name && completed == id
        ));
        assert!(!path.exists());
        assert!(
            storage
                .find_database(proxy.bottle_id, key.name)
                .recv()
                .unwrap()
                .unwrap()
                .is_none()
        );
        assert!(manager.connection_queues.is_empty());

        let (sender, receiver) = generic_channel::channel().unwrap();
        storage
            .send(ClientStorageThreadMessage::Exit(sender))
            .unwrap();
        receiver.recv().unwrap();
    }
}
