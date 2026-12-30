/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::thread;
use std::time::Duration;

use http::{HeaderMap, Method, header};
use hyper_serde::Serde;
use net_traits::fetch::headers::get_value_from_header_list;
use net_traits::http_status::HttpStatus;
use net_traits::pub_domains::{Site, StoragePartition, TopLevelPartition};
use net_traits::request::Request;
use net_traits::response::ResponseType;
use rusqlite::{Connection, ErrorCode, OptionalExtension, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use servo_base::generic_channel;
use servo_url::ServoUrl;
use storage_traits::cache_storage::{
    CacheEntry, CacheError, CacheId, CacheName, CacheOperation, CacheQuery, CacheResult,
    CacheStorageThreadHandle, CacheStorageThreadMessage, CachedResponse,
};
use storage_traits::client_storage::{ClientStorageThreadHandle, StorageIdentifier, StorageType};

type CacheResultValue<T> = Result<T, StorageError>;

struct StorageError(CacheError);

impl From<CacheError> for StorageError {
    fn from(error: CacheError) -> Self {
        Self(error)
    }
}

/// Separates the databases (and their reported usage) for one origin's storage partitions.
pub(crate) fn cache_database_name(partition: &TopLevelPartition) -> String {
    let bytes = postcard::to_stdvec(partition).expect("A Cache Storage partition is serializable");
    let mut name = String::from("cache-v1-");
    for byte in bytes {
        write!(name, "{byte:02x}").expect("Writing to a string cannot fail");
    }
    name
}

fn encode(value: &impl Serialize) -> CacheResultValue<Vec<u8>> {
    postcard::to_stdvec(value).map_err(|_| StorageError(CacheError::Internal))
}

fn decode<T: DeserializeOwned>(data: &[u8]) -> CacheResultValue<T> {
    postcard::from_bytes(data).map_err(|_| StorageError(CacheError::Internal))
}

fn create_schema(db: &Connection, schema: &str) -> rusqlite::Result<()> {
    db.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS {schema}.caches (
            position INTEGER PRIMARY KEY,
            id BLOB NOT NULL UNIQUE,
            name BLOB NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS {schema}.entries (
            position INTEGER PRIMARY KEY,
            cache_id BLOB NOT NULL REFERENCES caches(id) ON DELETE CASCADE,
            request BLOB NOT NULL,
            response BLOB NOT NULL,
            body BLOB
        );
        CREATE INDEX IF NOT EXISTS {schema}.cache_entries ON entries(cache_id, position);"
    ))
}

struct PartitionCaches {
    db: Connection,
    persistent: bool,
    handles: HashMap<CacheId, usize>,
    deleted: HashSet<CacheId>,
}

impl PartitionCaches {
    fn open(
        partition: &StoragePartition,
        registry: Option<&ClientStorageThreadHandle>,
        create: bool,
    ) -> CacheResultValue<Option<Self>> {
        let registry =
            registry.filter(|_| !matches!(partition.top_level_partition.site, Site::Opaque(_)));
        let db = if let Some(registry) = registry {
            let proxy = registry
                .obtain_a_storage_bottle_map(
                    StorageType::Local,
                    None,
                    StorageIdentifier::Caches,
                    partition.origin.clone(),
                )
                .recv()
                .map_err(|_| CacheError::Internal)?
                .map_err(|_| CacheError::Internal)?;
            let name = cache_database_name(&partition.top_level_partition);
            let path = if create {
                let (path, _) = registry
                    .create_database(proxy.bottle_id, name)
                    .recv()
                    .map_err(|_| CacheError::Internal)?
                    .map_err(|_| CacheError::Internal)?;
                std::fs::create_dir_all(&path).map_err(|_| CacheError::Internal)?;
                path.join("caches.sqlite")
            } else {
                let Some(path) = registry
                    .find_database(proxy.bottle_id, name)
                    .recv()
                    .map_err(|_| CacheError::Internal)?
                    .map_err(|_| CacheError::Internal)?
                else {
                    return Ok(None);
                };
                let path = path.join("caches.sqlite");
                if !path.try_exists().map_err(|_| CacheError::Internal)? {
                    return Ok(None);
                }
                path
            };
            Connection::open(path)?
        } else if create {
            Connection::open_in_memory()?
        } else {
            return Ok(None);
        };
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys = ON; PRAGMA temp_store = MEMORY;")?;
        create_schema(&db, "main")?;
        create_schema(&db, "temp")?;
        Ok(Some(Self {
            db,
            persistent: registry.is_some(),
            handles: HashMap::new(),
            deleted: HashSet::new(),
        }))
    }

    fn release(&mut self, id: CacheId) {
        if let Some(handles) = self.handles.get_mut(&id) {
            *handles -= 1;
            if *handles == 0 {
                self.handles.remove(&id);
                if self.deleted.remove(&id) {
                    let _ = self.db.execute(
                        "DELETE FROM temp.caches WHERE id = ?1",
                        [id.as_bytes().as_slice()],
                    );
                }
            }
        }
    }

    fn tables(&self, id: CacheId) -> CacheResultValue<&'static str> {
        if !self.handles.contains_key(&id) {
            return Err(CacheError::Internal.into());
        }
        Ok(if self.deleted.contains(&id) {
            "temp"
        } else {
            "main"
        })
    }

    fn run(&mut self, operation: CacheOperation) -> CacheResultValue<CacheResult> {
        use CacheOperation::*;
        Ok(match operation {
            Has(name) => CacheResult::Bool(find_cache(&self.db, name)?.is_some()),
            Open(name) => {
                let name = encode(&name)?;
                let new_id = CacheId::new_v4();
                let id = self.db.query_row(
                    "INSERT INTO main.caches(id, name) VALUES (?1, ?2)
                     ON CONFLICT(name) DO UPDATE SET name = excluded.name RETURNING id",
                    params![new_id.as_bytes().as_slice(), &name],
                    read_id,
                )?;
                *self.handles.entry(id).or_default() += 1;
                CacheResult::Open(id)
            },
            DeleteCache(name) => {
                let tx = self
                    .db
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let Some(id) = find_cache(&tx, name)? else {
                    return Ok(CacheResult::Bool(false));
                };
                let id_bytes = id.as_bytes().as_slice();
                let still_open = self.handles.contains_key(&id);
                if still_open {
                    // The old object stays usable in this session and cannot see a new cache
                    // opened with the same name. Its contents disappear from disk in this commit.
                    tx.execute(
                        "INSERT INTO temp.caches(id, name) VALUES (?1, ?1)",
                        [id_bytes],
                    )?;
                    tx.execute(
                        "INSERT INTO temp.entries(cache_id, request, response, body)
                         SELECT cache_id, request, response, body FROM main.entries
                         WHERE cache_id = ?1 ORDER BY position",
                        [id_bytes],
                    )?;
                }
                tx.execute("DELETE FROM main.caches WHERE id = ?1", [id_bytes])?;
                tx.commit()?;
                if still_open {
                    self.deleted.insert(id);
                }
                CacheResult::Bool(true)
            },
            Names => {
                let mut statement = self
                    .db
                    .prepare("SELECT name FROM main.caches ORDER BY position")?;
                let names = statement.query_map([], |row| row.get::<_, Vec<u8>>(0))?;
                CacheResult::Names(
                    names
                        .map(|name| decode(&name?))
                        .collect::<CacheResultValue<_>>()?,
                )
            },
            MatchStorage {
                name,
                request,
                options,
            } => {
                let ids = if let Some(name) = name {
                    find_cache(&self.db, name)?.into_iter().collect()
                } else {
                    let mut statement = self
                        .db
                        .prepare("SELECT id FROM main.caches ORDER BY position")?;
                    statement
                        .query_map([], read_id)?
                        .collect::<rusqlite::Result<Vec<_>>>()?
                };
                let mut responses = Vec::new();
                for id in ids {
                    responses =
                        responses_matching(&self.db, "main", id, Some(&request), options, true)?;
                    if !responses.is_empty() {
                        break;
                    }
                }
                CacheResult::Responses(responses)
            },
            Match {
                id,
                request,
                options,
                first,
            } => CacheResult::Responses(responses_matching(
                &self.db,
                self.tables(id)?,
                id,
                request.as_deref(),
                options,
                first,
            )?),
            Keys {
                id,
                request,
                options,
            } => {
                let mut statement = self.db.prepare(&format!(
                    "SELECT position, request, response FROM {}.entries WHERE cache_id = ?1 ORDER BY position",
                    self.tables(id)?,
                ))?;
                let rows = statement.query_map([id.as_bytes().as_slice()], read_row)?;
                let mut requests = Vec::new();
                for row in rows {
                    let (_, entry) = decode_row(row?)?;
                    if matches(&entry, request.as_deref(), options) {
                        requests.push(entry.request);
                    }
                }
                CacheResult::Requests(requests)
            },
            Delete {
                id,
                request,
                options,
            } => {
                let schema = self.tables(id)?;
                let tx = self
                    .db
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let removed = remove_matching(&tx, schema, id, &request, options)?;
                tx.commit()?;
                CacheResult::Bool(removed)
            },
            Write { id, entries } => {
                let schema = self.tables(id)?;
                let options = CacheQuery::default();
                for (index, entry) in entries.iter().enumerate() {
                    if entries[..index]
                        .iter()
                        .any(|previous| matches(previous, Some(&entry.request), options))
                    {
                        return Err(CacheError::Duplicate.into());
                    }
                }
                let tx = self
                    .db
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                for mut entry in entries {
                    remove_matching(&tx, schema, id, &entry.request, options)?;
                    let body = entry.response.body.take();
                    tx.execute(
                        &format!("INSERT INTO {schema}.entries(cache_id, request, response, body) VALUES (?1, ?2, ?3, ?4)"),
                        params![id.as_bytes().as_slice(), encode(&entry.request)?, encode(&entry.response)?, body],
                    )?;
                }
                tx.commit()?;
                CacheResult::Written
            },
        })
    }
}

fn read_id(row: &rusqlite::Row<'_>) -> rusqlite::Result<CacheId> {
    row.get::<_, [u8; 16]>(0).map(CacheId::from_bytes)
}

fn find_cache(db: &Connection, name: CacheName) -> CacheResultValue<Option<CacheId>> {
    Ok(db
        .query_row(
            "SELECT id FROM main.caches WHERE name = ?1",
            [encode(&name)?],
            read_id,
        )
        .optional()?)
}

type EntryRow = (i64, Vec<u8>, Vec<u8>);

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<EntryRow> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
}

// SQLite stores the response metadata separately from the body. Older browser
// builds wrote this layout before storing the internal range-request flag.
#[derive(Deserialize)]
struct CachedResponseV1 {
    status: HttpStatus,
    response_type: ResponseType,
    headers: Serde<HeaderMap>,
    url: Option<ServoUrl>,
    url_list: Vec<ServoUrl>,
    redirected: bool,
    body: Option<Vec<u8>>,
}

fn decode_cached_response(bytes: &[u8]) -> CacheResultValue<CachedResponse> {
    if let Ok((response, [])) = postcard::take_from_bytes(bytes) {
        return Ok(response);
    }
    let (legacy, remainder): (CachedResponseV1, _) =
        postcard::take_from_bytes(bytes).map_err(|_| CacheError::Internal)?;
    if !remainder.is_empty() {
        return Err(CacheError::Internal.into());
    }
    Ok(CachedResponse {
        status: legacy.status,
        response_type: legacy.response_type,
        headers: legacy.headers,
        url: legacy.url,
        url_list: legacy.url_list,
        redirected: legacy.redirected,
        body: legacy.body,
        range_requested: false,
    })
}

fn decode_row((position, request, response): EntryRow) -> CacheResultValue<(i64, CacheEntry)> {
    Ok((
        position,
        CacheEntry {
            request: decode(&request)?,
            response: decode_cached_response(&response)?,
        },
    ))
}

fn responses_matching(
    db: &Connection,
    schema: &str,
    id: CacheId,
    request: Option<&Request>,
    options: CacheQuery,
    first: bool,
) -> CacheResultValue<Vec<CachedResponse>> {
    let mut statement = db.prepare(&format!(
        "SELECT position, request, response FROM {schema}.entries WHERE cache_id = ?1 ORDER BY position"
    ))?;
    let mut body = db.prepare(&format!(
        "SELECT body FROM {schema}.entries WHERE position = ?1"
    ))?;
    let mut responses = Vec::new();
    for row in statement.query_map([id.as_bytes().as_slice()], read_row)? {
        let (position, mut entry) = decode_row(row?)?;
        if matches(&entry, request, options) {
            entry.response.body = body.query_row([position], |row| row.get(0))?;
            responses.push(entry.response);
            if first {
                break;
            }
        }
    }
    Ok(responses)
}

fn remove_matching(
    db: &Connection,
    schema: &str,
    id: CacheId,
    request: &Request,
    options: CacheQuery,
) -> CacheResultValue<bool> {
    let mut statement = db.prepare(&format!(
        "SELECT position, request, response FROM {schema}.entries WHERE cache_id = ?1"
    ))?;
    let mut positions = Vec::new();
    for row in statement.query_map([id.as_bytes().as_slice()], read_row)? {
        let (position, entry) = decode_row(row?)?;
        if matches(&entry, Some(request), options) {
            positions.push(position);
        }
    }
    let mut delete = db.prepare(&format!("DELETE FROM {schema}.entries WHERE position = ?1"))?;
    for position in &positions {
        delete.execute([position])?;
    }
    Ok(!positions.is_empty())
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        if error.sqlite_error_code() == Some(ErrorCode::DiskFull) {
            Self(CacheError::QuotaExceeded)
        } else {
            log::warn!("Cache Storage database operation failed: {error}");
            Self(CacheError::Internal)
        }
    }
}

fn matches(entry: &CacheEntry, request: Option<&Request>, options: CacheQuery) -> bool {
    let Some(request) = request else { return true };
    if !options.ignore_method && request.method != Method::GET {
        return false;
    }
    fn url_key(url: &ServoUrl, ignore_search: bool) -> &str {
        let end = if ignore_search {
            url::Position::AfterPath
        } else {
            url::Position::AfterQuery
        };
        &url[..end]
    }
    if url_key(&entry.request.url(), options.ignore_search) !=
        url_key(&request.url(), options.ignore_search)
    {
        return false;
    }
    options.ignore_vary ||
        matches!(
            entry.response.response_type,
            ResponseType::Opaque | ResponseType::OpaqueRedirect
        ) ||
        entry
            .response
            .headers
            .get_all(header::VARY)
            .iter()
            .all(|value| {
                value
                    .as_bytes()
                    .split(|byte| *byte == b',')
                    .map(|name| name.trim_ascii())
                    .filter(|name| !name.is_empty())
                    .all(|name| {
                        if name == b"*" {
                            return false;
                        }
                        header::HeaderName::from_bytes(name).map_or(true, |name| {
                            get_value_from_header_list(name.as_str(), &entry.request.headers) ==
                                get_value_from_header_list(name.as_str(), &request.headers)
                        })
                    })
            })
}

pub trait CacheStorageThreadFactory {
    fn new(persistent_registry: Option<ClientStorageThreadHandle>) -> Self;
}

impl CacheStorageThreadFactory for CacheStorageThreadHandle {
    fn new(registry: Option<ClientStorageThreadHandle>) -> Self {
        let (sender, receiver) = generic_channel::channel().unwrap();
        thread::Builder::new()
            .name("CacheStorageThread".into())
            .spawn(move || {
                let mut partitions = HashMap::<StoragePartition, PartitionCaches>::new();
                while let Ok(message) = receiver.recv() {
                    match message {
                        CacheStorageThreadMessage::Operation {
                            partition,
                            operation,
                            callback,
                        } => {
                            if !partitions.contains_key(&partition) {
                                let create = matches!(*operation, CacheOperation::Open(_));
                                match PartitionCaches::open(&partition, registry.as_ref(), create) {
                                    Ok(Some(db)) => {
                                        partitions.insert(partition.clone(), db);
                                    },
                                    Ok(None) => {
                                        let result = match *operation {
                                            CacheOperation::Has(_) |
                                            CacheOperation::DeleteCache(_) => {
                                                Ok(CacheResult::Bool(false))
                                            },
                                            CacheOperation::Names => {
                                                Ok(CacheResult::Names(Vec::new()))
                                            },
                                            CacheOperation::MatchStorage { .. } => {
                                                Ok(CacheResult::Responses(Vec::new()))
                                            },
                                            _ => Err(CacheError::Internal),
                                        };
                                        let _ = callback.send(result);
                                        continue;
                                    },
                                    Err(StorageError(error)) => {
                                        let _ = callback.send(Err(error));
                                        continue;
                                    },
                                }
                            }
                            let db = partitions.get_mut(&partition).unwrap();
                            let response = db.run(*operation).map_err(|StorageError(error)| error);
                            let opened = match &response {
                                Ok(CacheResult::Open(id)) => Some(*id),
                                _ => None,
                            };
                            if callback.send(response).is_err() &&
                                let Some(id) = opened
                            {
                                db.release(id);
                            }
                            if db.persistent && db.handles.is_empty() {
                                partitions.remove(&partition);
                            }
                        },
                        CacheStorageThreadMessage::Release(partition, id) => {
                            if let Some(db) = partitions.get_mut(&partition) {
                                db.release(id);
                                if db.persistent && db.handles.is_empty() {
                                    partitions.remove(&partition);
                                }
                            }
                        },
                        CacheStorageThreadMessage::ClearAll(ack) => {
                            partitions.clear();
                            let _ = ack.send(());
                        },
                        CacheStorageThreadMessage::Exit(ack) => {
                            partitions.clear();
                            let _ = ack.send(());
                            break;
                        },
                    }
                }
            })
            .expect("Thread spawning failed");
        CacheStorageThreadHandle::new(sender)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_legacy_cached_metadata_without_dropping_a_new_range_flag() {
        let url = ServoUrl::parse("https://example.com/").unwrap();
        let status = HttpStatus::default();
        let headers = Serde(HeaderMap::new());
        let legacy = (
            status.clone(),
            ResponseType::Basic,
            headers.clone(),
            Some(url.clone()),
            vec![url.clone()],
            false,
            None::<Vec<u8>>,
        );
        let bytes = postcard::to_stdvec(&legacy).unwrap();
        let decoded = decode_cached_response(&bytes).ok().unwrap();
        assert_eq!(decoded.url.as_ref(), Some(&url));
        assert!(!decoded.range_requested);

        let current = CachedResponse {
            status,
            response_type: ResponseType::Opaque,
            headers,
            url: Some(url),
            url_list: Vec::new(),
            redirected: false,
            body: None,
            range_requested: true,
        };
        let bytes = postcard::to_stdvec(&current).unwrap();
        assert!(decode_cached_response(&bytes).ok().unwrap().range_requested);

        let mut corrupt = bytes;
        *corrupt.last_mut().unwrap() = 42;
        assert!(decode_cached_response(&corrupt).is_err());
    }
}
