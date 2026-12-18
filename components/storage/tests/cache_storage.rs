/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use servo_base::generic_channel;
use storage::CacheStorageThreadFactory;
use storage_traits::cache_storage::{CacheStorageThreadHandle, CacheStorageThreadMessage};

#[test]
fn test_exit() {
    let handle: CacheStorageThreadHandle = CacheStorageThreadFactory::new(None);

    let (sender, receiver) = generic_channel::channel().unwrap();
    handle
        .send(CacheStorageThreadMessage::Exit(sender.into()))
        .unwrap();
    receiver.recv().unwrap();

    // Workaround for https://github.com/servo/servo/issues/32912
    #[cfg(windows)]
    std::thread::sleep(std::time::Duration::from_millis(1000));
}

#[test]
fn restores_ordered_cache_names_and_entries_after_restarting_the_profile() {
    use http::header::{self, HeaderMap, HeaderValue};
    use net_traits::blob_url_store::UrlWithBlobClaim;
    use net_traits::http_status::HttpStatus;
    use net_traits::pub_domains::{StoragePartition, TopLevelPartition};
    use net_traits::request::{Referrer, Request, RequestId};
    use net_traits::response::ResponseType;
    use servo_base::generic_channel::GenericCallback;
    use servo_url::ServoUrl;
    use storage::ClientStorageThreadFactory;
    use storage_traits::cache_storage::{
        CacheEntry, CacheName, CacheOperation, CacheQuery, CacheResult, CacheStorageThreadResponse,
        CachedResponse,
    };
    use storage_traits::client_storage::{ClientStorageThreadHandle, ClientStorageThreadMessage};

    let profile = tempfile::tempdir().unwrap();
    let url = ServoUrl::parse("https://cache.example/resource?q=1").unwrap();
    let origin = url.origin();
    let partition = StoragePartition {
        top_level_partition: TopLevelPartition::for_top_level(&origin),
        origin: origin.clone(),
    };
    let other_site = ServoUrl::parse("https://other.test/").unwrap().origin();
    let embedded = StoragePartition {
        top_level_partition: TopLevelPartition::for_top_level(&other_site).for_descendant(&origin),
        origin,
    };
    let name: CacheName = vec![b'c' as u16, 0xd800];
    let deleted_name: CacheName = "deleted".encode_utf16().collect();
    let last_name: CacheName = "last".encode_utf16().collect();

    let start = || {
        let registry: ClientStorageThreadHandle =
            ClientStorageThreadFactory::new(Some(profile.path().to_path_buf()), false);
        let cache: CacheStorageThreadHandle =
            CacheStorageThreadFactory::new(Some(registry.clone()));
        (cache, registry)
    };
    let stop = |cache: CacheStorageThreadHandle, registry: ClientStorageThreadHandle| {
        let (sender, receiver) = generic_channel::channel().unwrap();
        cache.send(CacheStorageThreadMessage::Exit(sender)).unwrap();
        receiver.recv().unwrap();
        let (sender, receiver) = generic_channel::channel().unwrap();
        registry
            .send(ClientStorageThreadMessage::Exit(sender))
            .unwrap();
        receiver.recv().unwrap();
    };
    let operation = |thread: &CacheStorageThreadHandle, partition: &StoragePartition, operation| {
        let (sender, receiver) = std::sync::mpsc::channel();
        let callback = GenericCallback::<CacheStorageThreadResponse>::new(move |result| {
            let _ = sender.send(result.unwrap());
        })
        .unwrap();
        thread
            .send(CacheStorageThreadMessage::Operation {
                partition: partition.clone(),
                operation: Box::new(operation),
                callback,
            })
            .unwrap();
        receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .unwrap()
    };

    let mut request = Request::new(
        RequestId(uuid::Uuid::new_v4()),
        UrlWithBlobClaim::from_url_without_having_claimed_blob(url.clone()),
        None,
        Referrer::NoReferrer,
        None,
        None,
    );
    request.headers.insert(
        header::ACCEPT,
        HeaderValue::from_static("application/octet-stream"),
    );
    let entry = |body: Vec<u8>| CacheEntry {
        request: request.clone(),
        response: CachedResponse {
            status: HttpStatus::default(),
            response_type: ResponseType::Basic,
            headers: hyper_serde::Serde(HeaderMap::from_iter([(
                header::VARY,
                HeaderValue::from_static("Accept"),
            )])),
            url: Some(url.clone()),
            url_list: vec![url.clone()],
            redirected: false,
            body: Some(body),
            range_requested: false,
        },
    };
    let lookup = |id| CacheOperation::Match {
        id,
        request: Some(Box::new(request.clone())),
        options: CacheQuery::default(),
        first: true,
    };

    let (cache, registry) = start();
    let CacheResult::Open(id) = operation(&cache, &partition, CacheOperation::Open(name.clone()))
    else {
        panic!("Opening a cache must return a handle");
    };
    let CacheResult::Open(deleted_id) = operation(
        &cache,
        &partition,
        CacheOperation::Open(deleted_name.clone()),
    ) else {
        panic!("Opening a cache must return a handle");
    };
    operation(&cache, &partition, CacheOperation::Open(last_name.clone()));
    let bytes = vec![0, 1, 255, 13];
    operation(
        &cache,
        &partition,
        CacheOperation::Write {
            id,
            entries: vec![entry(bytes.clone())],
        },
    );
    operation(
        &cache,
        &partition,
        CacheOperation::Write {
            id: deleted_id,
            entries: vec![entry(vec![5])],
        },
    );
    assert!(matches!(
        operation(
            &cache,
            &partition,
            CacheOperation::DeleteCache(deleted_name.clone())
        ),
        CacheResult::Bool(true)
    ));
    assert!(
        matches!(operation(&cache, &partition, lookup(deleted_id)), CacheResult::Responses(responses) if responses[0].body.as_deref() == Some(&[5][..]))
    );
    assert!(
        matches!(operation(&cache, &embedded, CacheOperation::Names), CacheResult::Names(names) if names.is_empty())
    );
    let estimate = |partition: &StoragePartition| {
        let (sender, receiver) = std::sync::mpsc::channel();
        registry
            .send(ClientStorageThreadMessage::Estimate {
                partition: partition.clone(),
                sender: GenericCallback::new(
                    move |result: Result<Result<(u64, u64), String>, _>| {
                        let _ = sender.send(result.unwrap().unwrap().0);
                    },
                )
                .unwrap(),
            })
            .unwrap();
        receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
    };
    assert!(estimate(&partition) > 0);
    assert_eq!(estimate(&embedded), 0);
    stop(cache, registry);

    let ephemeral: CacheStorageThreadHandle = CacheStorageThreadFactory::new(None);
    assert!(
        matches!(operation(&ephemeral, &partition, CacheOperation::Names), CacheResult::Names(names) if names.is_empty())
    );
    operation(
        &ephemeral,
        &partition,
        CacheOperation::Open("private".encode_utf16().collect()),
    );
    let (sender, receiver) = generic_channel::channel().unwrap();
    ephemeral
        .send(CacheStorageThreadMessage::Exit(sender))
        .unwrap();
    receiver.recv().unwrap();

    let (cache, registry) = start();
    assert!(
        matches!(operation(&cache, &partition, CacheOperation::Names), CacheResult::Names(names) if names == [name.clone(), last_name])
    );
    assert!(matches!(
        operation(&cache, &partition, CacheOperation::Has(deleted_name)),
        CacheResult::Bool(false)
    ));
    let CacheResult::Open(reopened) = operation(&cache, &partition, CacheOperation::Open(name))
    else {
        panic!("A persisted cache must reopen");
    };
    assert_eq!(reopened, id);
    assert!(
        matches!(operation(&cache, &partition, lookup(reopened)), CacheResult::Responses(responses) if responses[0].body.as_ref() == Some(&bytes))
    );
    stop(cache, registry);
}
