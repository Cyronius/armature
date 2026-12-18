/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::path::PathBuf;
use std::time::SystemTime;

use net_traits::pub_domains::{StoragePartition, TopLevelPartition};
use rusqlite::Connection;
use servo_base::generic_channel;
use servo_base::generic_channel::GenericCallback;
use servo_base::id::{
    BrowsingContextId, PIPELINE_NAMESPACE, PipelineNamespace, PipelineNamespaceId, WebViewId,
};
use servo_url::ServoUrl;
use storage::ClientStorageThreadFactory;
use storage_traits::client_storage::{
    ClientStorageThreadHandle, ClientStorageThreadMessage, StorageIdentifier, StorageProxyMap,
    StorageType,
};
use storage_traits::service_worker::{
    ServiceWorkerScriptType, ServiceWorkerUpdateCache, StoredServiceWorker,
    StoredServiceWorkerRegistration, StoredServiceWorkerScript,
};

fn install_test_namespace() {
    if PIPELINE_NAMESPACE.get().is_none() {
        PipelineNamespace::install(PipelineNamespaceId(1));
    }
}

fn registry_db_path(tmp_dir: &tempfile::TempDir) -> PathBuf {
    tmp_dir
        .path()
        .join("clientstorage")
        .join("default_v1")
        .join("reg.sqlite")
}

fn open_registry(tmp_dir: &tempfile::TempDir) -> Connection {
    Connection::open(registry_db_path(tmp_dir)).expect("Registry database should exist")
}

fn obtain_bottle_map(
    handle: &ClientStorageThreadHandle,
    storage_type: StorageType,
    webview: Option<WebViewId>,
    storage_identifier: StorageIdentifier,
    origin: servo_url::ImmutableOrigin,
) -> StorageProxyMap {
    handle
        .obtain_a_storage_bottle_map(storage_type, webview, storage_identifier, origin)
        .recv()
        .unwrap()
        .unwrap()
}

#[test]
fn test_exit() {
    let handle: ClientStorageThreadHandle = ClientStorageThreadFactory::new(None, false);

    let (sender, receiver) = generic_channel::channel().unwrap();
    handle
        .send(ClientStorageThreadMessage::Exit(sender))
        .unwrap();
    receiver.recv().unwrap();

    // Workaround for https://github.com/servo/servo/issues/32912
    #[cfg(windows)]
    std::thread::sleep(std::time::Duration::from_millis(1000));
}

#[test]
fn service_worker_scripts_and_lifecycle_survive_reopening_the_partition() {
    let profile = tempfile::tempdir().unwrap();
    let open = |temporary| {
        <ClientStorageThreadHandle as ClientStorageThreadFactory>::new(
            Some(profile.path().to_path_buf()),
            temporary,
        )
    };
    let close = |handle: ClientStorageThreadHandle| {
        let (sender, receiver) = generic_channel::channel().unwrap();
        handle
            .send(ClientStorageThreadMessage::Exit(sender))
            .unwrap();
        receiver.recv().unwrap();
    };
    let scope = ServoUrl::parse("https://worker.example/app/").unwrap();
    let partition = StoragePartition {
        origin: scope.origin(),
        top_level_partition: TopLevelPartition::for_top_level(&scope.origin()),
    };
    let another_top_level = ServoUrl::parse("https://top-level.example/").unwrap();
    let other_partition = StoragePartition {
        top_level_partition: TopLevelPartition::for_top_level(&another_top_level.origin()),
        ..partition.clone()
    };
    let script_url = scope.join("sw.js").unwrap();
    let module_url = scope.join("dependency.js").unwrap();
    let resource = |url: &ServoUrl, body: &'static [u8]| {
        let mut headers = http::HeaderMap::new();
        headers.insert(
            http::header::CONTENT_TYPE,
            "text/javascript".parse().unwrap(),
        );
        (
            url.clone(),
            StoredServiceWorkerScript {
                final_url: url.clone(),
                headers: Some(hyper_serde::Serde(headers)),
                bytes: body.into(),
                muted_errors: false,
            },
        )
    };
    let active = StoredServiceWorker {
        script_url: script_url.clone(),
        script_type: ServiceWorkerScriptType::Classic,
        digest: [1; 32],
        resources: vec![resource(&script_url, b"/* installed classic script */")],
    };
    let waiting = StoredServiceWorker {
        script_url: script_url.clone(),
        script_type: ServiceWorkerScriptType::Module,
        digest: [2; 32],
        resources: vec![
            resource(&script_url, b"import './dependency.js';"),
            resource(&module_url, b"export const ready = true;"),
        ],
    };
    let checked = SystemTime::now();
    let mut registration = StoredServiceWorkerRegistration {
        scope_url: scope.clone(),
        update_via_cache: ServiceWorkerUpdateCache::Imports,
        last_update_check: Some(checked),
        active: Some(active),
        waiting: None,
    };
    let handle = open(false);
    handle
        .store_service_worker_registration(partition.clone(), registration.clone())
        .recv()
        .unwrap()
        .unwrap();
    registration.update_via_cache = ServiceWorkerUpdateCache::None;
    registration.waiting = Some(waiting);
    handle
        .store_service_worker_registration(partition.clone(), registration)
        .recv()
        .unwrap()
        .unwrap();
    close(handle);

    let temporary = open(true);
    assert!(
        temporary
            .service_worker_registrations(partition.clone())
            .recv()
            .unwrap()
            .unwrap()
            .is_empty()
    );
    close(temporary);

    let handle = open(false);
    assert!(
        handle
            .service_worker_registrations(other_partition)
            .recv()
            .unwrap()
            .unwrap()
            .is_empty()
    );
    let mut records = handle
        .service_worker_registrations(partition.clone())
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(records.len(), 1);
    let record = records.pop().unwrap();
    assert_eq!(record.scope_url, scope);
    assert_eq!(record.last_update_check, Some(checked));
    assert_eq!(record.update_via_cache, ServiceWorkerUpdateCache::None);
    assert_eq!(record.active.unwrap().digest, [1; 32]);
    let waiting = record.waiting.unwrap();
    assert_eq!(waiting.script_type, ServiceWorkerScriptType::Module);
    assert_eq!(waiting.resources[1].0, module_url);
    assert_eq!(
        waiting.resources[1].1.bytes.as_ref(),
        b"export const ready = true;"
    );
    assert_eq!(
        waiting.resources[1].1.headers.as_ref().unwrap().0[http::header::CONTENT_TYPE],
        "text/javascript"
    );
    handle
        .delete_service_worker_registration(partition.clone(), scope)
        .recv()
        .unwrap()
        .unwrap();
    close(handle);

    let handle = open(false);
    assert!(
        handle
            .service_worker_registrations(partition)
            .recv()
            .unwrap()
            .unwrap()
            .is_empty()
    );
    close(handle);
}

#[test]
fn test_workflow() {
    install_test_namespace();
    let tmp_dir = tempfile::tempdir().unwrap();
    let handle: ClientStorageThreadHandle =
        ClientStorageThreadFactory::new(Some(tmp_dir.path().to_path_buf()), false);

    let url = ServoUrl::parse("https://example.com").unwrap();

    // Obtain a first storage proxy map.
    let storage_proxy_map = handle
        .obtain_a_storage_bottle_map(
            StorageType::Local,
            Some(WebViewId::new(servo_base::id::TEST_PAINTER_ID)),
            StorageIdentifier::IndexedDB,
            url.origin(),
        )
        .recv()
        .unwrap()
        .unwrap();

    // Create a db.
    let receiver = handle.create_database(storage_proxy_map.bottle_id, "test1".to_string());
    let (path, created) = receiver.recv().unwrap().expect("Path should be created");
    assert!(created);

    assert!(std::fs::read_dir(path.clone()).is_ok());

    // Create another db with the same name.
    let receiver = handle.create_database(storage_proxy_map.bottle_id, "test1".to_string());
    let (path, created) = receiver.recv().unwrap().expect("Path should be created");
    assert!(!created);

    // Create another db with a different same.
    let receiver = handle.create_database(storage_proxy_map.bottle_id, "test2".to_string());
    let (yet_another_path, created) = receiver.recv().unwrap().expect("Path should be created");
    assert_ne!(path, yet_another_path);
    assert!(created);

    // Delete the dbs.
    let receiver = handle.delete_database(storage_proxy_map.bottle_id, "test1".to_string());
    receiver.recv().unwrap().expect("Db should be deleted");
    let receiver = handle.delete_database(storage_proxy_map.bottle_id, "test2".to_string());
    receiver.recv().unwrap().expect("Db should be deleted");

    assert!(std::fs::read_dir(path).is_err());

    // Get another proxy map fro the same parameters.
    let second_proxy_map = handle
        .obtain_a_storage_bottle_map(
            StorageType::Local,
            Some(WebViewId::new(servo_base::id::TEST_PAINTER_ID)),
            StorageIdentifier::IndexedDB,
            url.origin(),
        )
        .recv()
        .unwrap()
        .unwrap();

    // Bottle id should be the same, because the manager returned the existing id.
    assert_eq!(second_proxy_map.bottle_id, storage_proxy_map.bottle_id);

    // Workaround for https://github.com/servo/servo/issues/32912
    #[cfg(windows)]
    std::thread::sleep(std::time::Duration::from_millis(1000));
}

#[test]
fn test_repeated_local_obtain_reuses_same_logical_rows() {
    install_test_namespace();
    let tmp_dir = tempfile::tempdir().unwrap();
    let handle: ClientStorageThreadHandle =
        ClientStorageThreadFactory::new(Some(tmp_dir.path().to_path_buf()), false);

    let origin = ServoUrl::parse("https://example.com").unwrap().origin();
    let webview = Some(WebViewId::new(servo_base::id::TEST_PAINTER_ID));

    let first = obtain_bottle_map(
        &handle,
        StorageType::Local,
        webview,
        StorageIdentifier::IndexedDB,
        origin.clone(),
    );
    let second = obtain_bottle_map(
        &handle,
        StorageType::Local,
        webview,
        StorageIdentifier::IndexedDB,
        origin.clone(),
    );

    assert_eq!(first.bottle_id, second.bottle_id);

    let registry = open_registry(&tmp_dir);
    let local_shed_count: i64 = registry
        .query_row(
            "SELECT COUNT(*) FROM sheds WHERE storage_type = 'local' AND browsing_context IS NULL;",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let shelf_count: i64 = registry
        .query_row(
            "SELECT COUNT(*) FROM shelves WHERE origin = ?1;",
            [origin.ascii_serialization().into_owned()],
            |row| row.get(0),
        )
        .unwrap();
    let bucket_count: i64 = registry
        .query_row("SELECT COUNT(*) FROM buckets;", [], |row| row.get(0))
        .unwrap();
    let bottle_count: i64 = registry
        .query_row("SELECT COUNT(*) FROM bottles;", [], |row| row.get(0))
        .unwrap();

    assert_eq!(local_shed_count, 1);
    assert_eq!(shelf_count, 1);
    assert_eq!(bucket_count, 1);
    assert_eq!(bottle_count, 4);
}

#[test]
fn test_repeated_session_obtain_reuses_same_logical_rows() {
    install_test_namespace();
    let tmp_dir = tempfile::tempdir().unwrap();
    let handle: ClientStorageThreadHandle =
        ClientStorageThreadFactory::new(Some(tmp_dir.path().to_path_buf()), false);

    let origin = ServoUrl::parse("https://example.com").unwrap().origin();
    let webview = Some(WebViewId::new(servo_base::id::TEST_PAINTER_ID));
    let browsing_context = Into::<BrowsingContextId>::into(webview.clone().unwrap()).to_string();

    let first = obtain_bottle_map(
        &handle,
        StorageType::Session,
        webview,
        StorageIdentifier::SessionStorage,
        origin.clone(),
    );
    let second = obtain_bottle_map(
        &handle,
        StorageType::Session,
        webview,
        StorageIdentifier::SessionStorage,
        origin.clone(),
    );

    assert_eq!(first.bottle_id, second.bottle_id);

    let registry = open_registry(&tmp_dir);
    let session_shed_count: i64 = registry
        .query_row(
            "SELECT COUNT(*) FROM sheds WHERE storage_type = 'session' AND browsing_context = ?1;",
            [browsing_context],
            |row| row.get(0),
        )
        .unwrap();
    let shelf_count: i64 = registry
        .query_row(
            "SELECT COUNT(*) FROM shelves WHERE origin = ?1;",
            [origin.ascii_serialization().into_owned()],
            |row| row.get(0),
        )
        .unwrap();
    let bucket_count: i64 = registry
        .query_row("SELECT COUNT(*) FROM buckets;", [], |row| row.get(0))
        .unwrap();
    let bottle_count: i64 = registry
        .query_row("SELECT COUNT(*) FROM bottles;", [], |row| row.get(0))
        .unwrap();

    assert_eq!(session_shed_count, 1);
    assert_eq!(shelf_count, 1);
    assert_eq!(bucket_count, 1);
    assert_eq!(bottle_count, 1);
}

#[test]
fn test_local_persistence_and_estimate() {
    install_test_namespace();
    let tmp_dir = tempfile::tempdir().unwrap();
    let handle: ClientStorageThreadHandle =
        ClientStorageThreadFactory::new(Some(tmp_dir.path().to_path_buf()), false);

    let origin = ServoUrl::parse("https://example.com").unwrap().origin();
    let webview = WebViewId::new(servo_base::id::TEST_PAINTER_ID);
    let storage_proxy_map = obtain_bottle_map(
        &handle,
        StorageType::Local,
        Some(webview),
        StorageIdentifier::IndexedDB,
        origin.clone(),
    );

    let (cb, rx) = GenericCallback::new_blocking().unwrap();
    handle.persisted(origin.clone(), cb).unwrap();
    assert!(!rx.recv().unwrap().unwrap());

    let (cb, rx) = GenericCallback::new_blocking().unwrap();
    handle.persist(origin.clone(), false, cb).unwrap();
    assert!(!rx.recv().unwrap().unwrap());

    let (cb, rx) = GenericCallback::new_blocking().unwrap();
    handle.persisted(origin.clone(), cb).unwrap();
    assert!(!rx.recv().unwrap().unwrap());

    let (cb, rx) = GenericCallback::new_blocking().unwrap();
    handle.persist(origin.clone(), true, cb).unwrap();
    assert!(rx.recv().unwrap().unwrap());

    let (cb, rx) = GenericCallback::new_blocking().unwrap();
    handle.persisted(origin.clone(), cb).unwrap();
    assert!(rx.recv().unwrap().unwrap());

    let (path, _created) = handle
        .create_database(storage_proxy_map.bottle_id, "estimate".to_string())
        .recv()
        .unwrap()
        .unwrap();
    let payload = vec![0x5a; 8192];
    std::fs::write(path.join("payload.bin"), &payload).unwrap();

    let (cb, rx) = GenericCallback::new_blocking().unwrap();
    handle.estimate(origin, cb).unwrap();
    let (usage, quota) = rx.recv().unwrap().unwrap();
    assert!(usage >= payload.len() as u64);
    assert!(quota > usage);
}

#[test]
fn test_storage_manager_operations_fail_for_opaque_origins() {
    install_test_namespace();
    let tmp_dir = tempfile::tempdir().unwrap();
    let handle: ClientStorageThreadHandle =
        ClientStorageThreadFactory::new(Some(tmp_dir.path().to_path_buf()), false);

    let origin = ServoUrl::parse("data:text/plain,hello").unwrap().origin();

    let (cb, rx) = GenericCallback::new_blocking().unwrap();
    handle.persisted(origin.clone(), cb).unwrap();
    assert!(rx.recv().unwrap().is_err());

    let (cb, rx) = GenericCallback::new_blocking().unwrap();
    handle.persist(origin.clone(), true, cb).unwrap();
    assert!(rx.recv().unwrap().is_err());

    let (cb, rx) = GenericCallback::new_blocking().unwrap();
    handle.estimate(origin, cb).unwrap();
    assert!(rx.recv().unwrap().is_err());
}
