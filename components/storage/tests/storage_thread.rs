/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::path::{Path, PathBuf};

use profile::mem as profile_mem;
use servo_base::generic_channel::{self, GenericSend};
use servo_base::id::TEST_WEBVIEW_ID;
use servo_url::{ImmutableOrigin, ServoUrl};
use storage_traits::StorageThreads;
use storage_traits::cache_storage::CacheStorageThreadMessage;
use storage_traits::client_storage::{ClientStorageThreadMessage, StorageIdentifier, StorageType};
use storage_traits::indexeddb::{IndexedDBThreadMsg, SyncOperation};
use storage_traits::webstorage_thread::{WebStorageThreadMsg, WebStorageType};

fn shutdown_storage_group(threads: &StorageThreads) {
    let (client_sender, client_receiver) = generic_channel::channel().unwrap();
    GenericSend::send(threads, ClientStorageThreadMessage::Exit(client_sender))
        .expect("failed to send client storage exit");
    client_receiver
        .recv()
        .expect("failed to receive client storage exit ack");

    let (cache_sender, cache_receiver) = generic_channel::channel().unwrap();
    GenericSend::send(
        threads,
        CacheStorageThreadMessage::Exit(cache_sender.into()),
    )
    .expect("failed to send cache storage exit");
    cache_receiver
        .recv()
        .expect("failed to receive cache storage exit ack");

    let (idb_sender, idb_receiver) = generic_channel::channel().unwrap();
    GenericSend::send(
        threads,
        IndexedDBThreadMsg::Sync(SyncOperation::Exit(idb_sender)),
    )
    .expect("failed to send indexeddb exit");
    idb_receiver
        .recv()
        .expect("failed to receive indexeddb exit ack");

    let (web_storage_sender, web_storage_receiver) = generic_channel::channel().unwrap();
    GenericSend::send(threads, WebStorageThreadMsg::Exit(web_storage_sender))
        .expect("failed to send web storage exit");
    web_storage_receiver
        .recv()
        .expect("failed to receive web storage exit ack");
}

#[test]
fn test_new_storage_threads_create_independent_groups() {
    let mem_profiler_chan = profile_mem::Profiler::create();
    let (private_storage_threads, public_storage_threads) =
        storage::new_storage_threads(mem_profiler_chan, None, false);

    shutdown_storage_group(&private_storage_threads);
    shutdown_storage_group(&public_storage_threads);

    // Workaround for https://github.com/servo/servo/issues/32912
    #[cfg(windows)]
    std::thread::sleep(std::time::Duration::from_millis(1000));
}

#[test]
fn clearing_everything_leaves_no_trace_of_a_site() {
    let profile = tempfile::tempdir().unwrap();
    let (private_threads, public_threads) = storage::new_storage_threads(
        profile_mem::Profiler::create(),
        Some(profile.path().to_path_buf()),
        false,
    );
    let origin = ServoUrl::parse("https://visited.example").unwrap().origin();
    for threads in [&public_threads, &private_threads] {
        store(threads, &origin);
        assert!(threads.clear_all());
        assert!(threads.webstorage_origins(WebStorageType::Local).is_empty());
        // The same name makes a new database, so the old one is gone.
        let (path, created) = database(threads, &origin);
        assert!(created);
        std::fs::remove_dir_all(path).unwrap();
        assert!(threads.clear_all());
    }
    shutdown_storage_group(&private_threads);
    shutdown_storage_group(&public_threads);

    for entry in walkdir(profile.path()) {
        let bytes = std::fs::read(&entry).unwrap();
        assert!(
            !bytes.windows(15).any(|part| part == b"visited.example"),
            "{} still names the site",
            entry.display()
        );
    }
}

#[test]
fn private_files_are_gone_after_exit_and_after_a_crash() {
    let profile = tempfile::tempdir().unwrap();
    let left_by_a_crash = profile.path().join("private").join("old");
    std::fs::create_dir_all(&left_by_a_crash).unwrap();
    let (private_threads, public_threads) = storage::new_storage_threads(
        profile_mem::Profiler::create(),
        Some(profile.path().to_path_buf()),
        false,
    );
    assert!(!left_by_a_crash.exists());
    let origin = ServoUrl::parse("https://visited.example").unwrap().origin();
    store(&private_threads, &origin);
    shutdown_storage_group(&private_threads);
    shutdown_storage_group(&public_threads);
    assert!(walkdir(&profile.path().join("private")).is_empty());
}

fn store(threads: &StorageThreads, origin: &ImmutableOrigin) {
    let (sender, receiver) = generic_channel::channel().unwrap();
    GenericSend::send(
        threads,
        WebStorageThreadMsg::SetItem(
            sender,
            WebStorageType::Local,
            TEST_WEBVIEW_ID,
            origin.clone(),
            "name".to_owned(),
            "value".to_owned(),
        ),
    )
    .unwrap();
    receiver.recv().unwrap().unwrap();
    let (path, created) = database(threads, origin);
    assert!(created);
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("data"), "visited.example").unwrap();
}

fn database(threads: &StorageThreads, origin: &ImmutableOrigin) -> (PathBuf, bool) {
    let client_storage = threads.client_storage_handle();
    let bottle = client_storage
        .obtain_a_storage_bottle_map(
            StorageType::Local,
            None,
            StorageIdentifier::IndexedDB,
            origin.clone(),
        )
        .recv()
        .unwrap()
        .unwrap();
    client_storage
        .create_database(bottle.bottle_id, "database".to_owned())
        .recv()
        .unwrap()
        .unwrap()
}

fn walkdir(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return vec![];
    };
    entries
        .flat_map(|entry| {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walkdir(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}
