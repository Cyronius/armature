/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use dom_struct::dom_struct;
use http::{Method, header};
use js::context::JSContext;
use js::jsval::UndefinedValue;
use js::realm::CurrentRealm;
use js::rust::HandleValue;
use net_traits::policy_container::cross_origin_resource_policy_allows;
use net_traits::pub_domains::StoragePartition;
use net_traits::request::Request as NetRequest;
use net_traits::response::ResponseType;
use script_bindings::reflector::{Reflector, reflect_dom_object};
use script_bindings::root::DomRoot;
use script_bindings::utils::to_frozen_array;
use servo_base::generic_channel::{GenericCallback, GenericSend, GenericSender};
use servo_url::ImmutableOrigin;
use storage_traits::cache_storage::{
    CacheEntry, CacheError, CacheId, CacheOperation, CacheQuery, CacheResult,
    CacheStorageThreadMessage, CacheStorageThreadResponse, CachedResponse,
};

use crate::dom::abortcontroller::AbortController;
use crate::dom::abortsignal::AbortSignal;
use crate::dom::bindings::codegen::Bindings::CacheBinding::CacheMethods;
use crate::dom::bindings::codegen::Bindings::RequestBinding::{RequestInit, RequestMethods};
use crate::dom::bindings::codegen::Bindings::ResponseBinding::ResponseMethods;
use crate::dom::bindings::codegen::GenericBindings::CacheBinding::CacheQueryOptions;
use crate::dom::bindings::codegen::UnionTypes::RequestOrUSVString;
use crate::dom::bindings::conversions::{ToJSValConvertible, root_from_handlevalue};
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::refcounted::{Trusted, TrustedPromise};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::str::DOMString;
use crate::dom::bindings::trace::RootedTraceableBox;
use crate::dom::fetch::request::Request;
use crate::dom::fetch::response::Response;
use crate::dom::globalscope::GlobalScope;
use crate::dom::promisenativehandler::{Callback, PromiseNativeHandler};
use crate::dom::{Promise, RootedPromise};
use crate::fetch::fetch::Fetch;
use crate::realms::enter_auto_realm;

#[dom_struct]
pub(crate) struct Cache {
    reflector_: Reflector,
    #[no_trace]
    #[ignore_malloc_size_of = "The cache is owned by the storage thread"]
    handle: CacheHandle,
}

struct CacheHandle {
    id: CacheId,
    partition: StoragePartition,
    sender: GenericSender<CacheStorageThreadMessage>,
}

impl Drop for CacheHandle {
    fn drop(&mut self) {
        let _ = self.sender.send(CacheStorageThreadMessage::Release(
            self.partition.clone(),
            self.id,
        ));
    }
}

impl Cache {
    pub(crate) fn new(cx: &mut JSContext, global: &GlobalScope, id: CacheId) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector_: Reflector::new(),
                handle: CacheHandle {
                    id,
                    partition: global.storage_partition(),
                    sender: GenericSend::<CacheStorageThreadMessage>::sender(
                        global.storage_threads(),
                    ),
                },
            }),
            global,
        )
    }

    fn query(
        &self,
        cx: &mut JSContext,
        input: Option<RequestOrUSVString>,
        operation: impl FnOnce(Option<Box<NetRequest>>) -> CacheOperation,
        single: bool,
    ) -> RootedPromise {
        let global = self.global();
        let promise = Promise::new(cx, &global);
        let request = input
            .map(|input| cache_request(cx, &global, input))
            .transpose();
        match request {
            Ok(request) => send_operation(cx, &global, &promise, operation(request), single),
            Err(error) => promise.reject_error(cx, error),
        }
        promise
    }
}

pub(super) fn cache_query(options: &CacheQueryOptions) -> CacheQuery {
    CacheQuery {
        ignore_search: options.ignoreSearch,
        ignore_method: options.ignoreMethod,
        ignore_vary: options.ignoreVary,
    }
}

fn request_object(
    cx: &mut JSContext,
    global: &GlobalScope,
    input: RequestOrUSVString,
) -> Fallible<DomRoot<Request>> {
    match input {
        RequestOrUSVString::Request(request) => Ok(request),
        input => Request::constructor(cx, global, None, input, &RequestInit::default(), None),
    }
}

fn snapshot_request(cx: &mut JSContext, request: &Request) -> Box<NetRequest> {
    let mut snapshot = Box::new(request.request().clone());
    snapshot.headers = request.Headers(cx).get_headers_list();
    snapshot.body = None;
    snapshot.client = None;
    snapshot.service_worker_abort_observer = None;
    snapshot.pipeline_id = None;
    snapshot.target_webview_id = None;
    snapshot.preload_id = None;
    snapshot
}

pub(super) fn cache_request(
    cx: &mut JSContext,
    global: &GlobalScope,
    input: RequestOrUSVString,
) -> Fallible<Box<NetRequest>> {
    request_object(cx, global, input).map(|request| snapshot_request(cx, &request))
}

fn write_request(request: &NetRequest) -> Fallible<()> {
    if !matches!(request.url().scheme(), "http" | "https") || request.method != Method::GET {
        return Err(Error::Type(
            c"Cache writes require an HTTP(S) GET request".to_owned(),
        ));
    }
    Ok(())
}

fn cache_error() -> Error {
    Error::Operation(Some("Cache storage operation failed".into()))
}

pub(super) fn send_operation(
    cx: &mut JSContext,
    global: &GlobalScope,
    promise: &RootedPromise,
    operation: CacheOperation,
    single: bool,
) {
    let partition = global.storage_partition();
    if matches!(partition.origin, ImmutableOrigin::Opaque(_)) {
        promise.reject_error(
            cx,
            Error::Security(Some(
                "Cache storage is not available to opaque origins".into(),
            )),
        );
        return;
    }
    let task_source = global
        .task_manager()
        .dom_manipulation_task_source()
        .to_sendable();
    let listener = Trusted::new(global);
    let mut pending = Some(TrustedPromise::new(promise));
    let callback = GenericCallback::<CacheStorageThreadResponse>::new(move |result| {
        if let Some(pending) = pending.take() {
            let listener = listener.clone();
            task_source.queue(task!(cache_operation_result: move |cx| {
                let promise = pending.root(cx);
                let global = listener.root();
                match result {
                    Ok(Ok(result)) => resolve_operation(cx, &global, &promise, result, single),
                    Ok(Err(CacheError::Duplicate)) => promise.reject_error(cx, Error::InvalidState(Some("The batch contains duplicate requests".into()))),
                    Ok(Err(CacheError::QuotaExceeded)) => promise.reject_error(cx, Error::QuotaExceeded {
                        quota: None,
                        requested: None,
                    }),
                    _ => promise.reject_error(cx, cache_error()),
                }
            }));
        }
    });
    let sent = callback.and_then(|callback| {
        global
            .storage_threads()
            .send(CacheStorageThreadMessage::Operation {
                partition,
                operation: Box::new(operation),
                callback,
            })
    });
    if sent.is_err() {
        promise.reject_error(cx, cache_error());
    }
}

fn resolve_frozen<T: ToJSValConvertible>(
    cx: &mut JSContext,
    promise: &RootedPromise,
    values: &[T],
) {
    let mut realm = enter_auto_realm(cx, &**promise);
    let cx = &mut realm.current_realm();
    rooted!(&in(cx) let mut array = UndefinedValue());
    to_frozen_array(cx, values, array.handle_mut());
    promise.resolve(cx, array.handle());
}

fn resolve_operation(
    cx: &mut JSContext,
    global: &GlobalScope,
    promise: &RootedPromise,
    result: CacheResult,
    single: bool,
) {
    match result {
        CacheResult::Bool(value) => promise.resolve_native(cx, &value),
        CacheResult::Open(id) => {
            let cache = Cache::new(cx, global, id);
            promise.resolve_native(cx, &cache);
        },
        CacheResult::Names(names) => {
            let names: Vec<_> = names.into_iter().map(DOMString::from_utf16).collect();
            promise.resolve_native(cx, &names);
        },
        CacheResult::Requests(requests) => {
            let requests: Vec<_> = requests
                .into_iter()
                .map(|request| Request::from_cached(cx, global, request))
                .collect();
            resolve_frozen(cx, promise, &requests);
        },
        CacheResult::Responses(responses) => {
            let origin = global.origin();
            let policy = global.policy_container().embedder_policy.value;
            if responses.iter().any(|response| {
                response.response_type == ResponseType::Opaque &&
                    !cross_origin_resource_policy_allows(
                        Some(origin.immutable()),
                        policy,
                        response.url.as_ref(),
                        &response.headers,
                    )
            }) {
                promise.reject_error(
                    cx,
                    Error::Type(
                        c"Cached response blocked by Cross-Origin-Resource-Policy".to_owned(),
                    ),
                );
                return;
            }
            let responses: Fallible<Vec<_>> = responses
                .into_iter()
                .map(|response| Response::from_cached(cx, global, response))
                .collect();
            match responses {
                Ok(mut responses) if single => {
                    if let Some(response) = responses.pop() {
                        promise.resolve_native(cx, &response);
                    } else {
                        promise.resolve_native(cx, &());
                    }
                },
                Ok(responses) => resolve_frozen(cx, promise, &responses),
                Err(error) => promise.reject_error(cx, error),
            }
        },
        CacheResult::Written => promise.resolve_native(cx, &()),
    }
}

struct WriteBatch {
    cache: Trusted<Cache>,
    promise: RefCell<Option<TrustedPromise>>,
    entries: RefCell<Vec<Option<CacheEntry>>>,
    pending: Cell<usize>,
    abort: Option<Trusted<AbortController>>,
    failed: Cell<bool>,
}

impl WriteBatch {
    fn new(
        cache: &Cache,
        promise: &RootedPromise,
        len: usize,
        abort: Option<&AbortController>,
    ) -> Rc<Self> {
        Rc::new(Self {
            cache: Trusted::new(cache),
            promise: RefCell::new(Some(TrustedPromise::new(promise))),
            entries: RefCell::new(vec![None; len]),
            pending: Cell::new(len),
            abort: abort.map(Trusted::new),
            failed: Cell::new(false),
        })
    }

    fn reject(&self, cx: &mut JSContext, reject: impl FnOnce(&RootedPromise, &mut JSContext)) {
        if !self.failed.replace(true) {
            self.entries.borrow_mut().clear();
            let promise = self
                .promise
                .take()
                .expect("The batch promise is pending")
                .root(cx);
            reject(&promise, cx);
            if let Some(abort) = &self.abort {
                let abort = abort.root();
                let mut realm = enter_auto_realm(cx, &*abort);
                let cx = &mut realm.current_realm();
                rooted!(&in(cx) let reason = UndefinedValue());
                abort.signal_abort(cx, reason.handle());
            }
        }
    }

    fn store(&self, cx: &mut JSContext, index: usize, entry: CacheEntry) {
        if self.failed.get() {
            return;
        }
        self.entries.borrow_mut()[index] = Some(entry);
        self.pending.set(self.pending.get() - 1);
        if self.pending.get() == 0 {
            let entries = self
                .entries
                .take()
                .into_iter()
                .map(|entry| entry.unwrap())
                .collect();
            let cache = self.cache.root();
            let promise = self
                .promise
                .take()
                .expect("The batch promise is pending")
                .root(cx);
            send_operation(
                cx,
                &cache.global(),
                &promise,
                CacheOperation::Write {
                    id: cache.handle.id,
                    entries,
                },
                false,
            );
        }
    }

    fn read_response(
        self: &Rc<Self>,
        cx: &mut JSContext,
        index: usize,
        request: NetRequest,
        response: &Response,
        require_ok: bool,
    ) {
        if self.failed.get() {
            return;
        }
        let cached = response.cache_snapshot(cx);
        if let Err(error) = validate_response(&cached, require_ok) {
            self.reject(cx, |promise, cx| promise.reject_error(cx, error));
            return;
        }
        let entry = CacheEntry {
            request,
            response: cached,
        };
        // Opaque responses have no observable body. Cache a clone so a later
        // put() of the same filtered response can still use its underlying body.
        let opaque_clone = if response.is_opaque() && response.internal_body().is_some() {
            match response.Clone(cx) {
                Ok(clone) => Some(clone),
                Err(error) => {
                    self.reject(cx, |promise, cx| promise.reject_error(cx, error));
                    return;
                },
            }
        } else {
            None
        };
        let Some(body) = opaque_clone.as_deref().unwrap_or(response).internal_body() else {
            self.store(cx, index, entry);
            return;
        };
        if body.is_locked() || body.is_disturbed() {
            self.reject(cx, |promise, cx| {
                promise.reject_error(cx, Error::Type(c"Response body is unusable".to_owned()));
            });
            return;
        }
        let reader = match body.acquire_default_reader(cx) {
            Ok(reader) => reader,
            Err(error) => {
                self.reject(cx, |promise, cx| promise.reject_error(cx, error));
                return;
            },
        };
        let entry = RefCell::new(Some(entry));
        let success = self.clone();
        let failure = self.clone();
        reader.read_all_bytes_keep_lock(
            cx,
            Rc::new(move |cx, bytes| {
                if let Some(mut entry) = entry.borrow_mut().take() {
                    entry.response.body = Some(bytes);
                    success.store(cx, index, entry);
                }
            }),
            Rc::new(move |cx, error| {
                failure.reject(cx, |promise, cx| promise.reject(cx, error));
            }),
        );
    }
}

fn validate_response(response: &CachedResponse, require_ok: bool) -> Fallible<()> {
    if matches!(
        response.response_type,
        ResponseType::Opaque | ResponseType::OpaqueRedirect
    ) {
        return if require_ok {
            Err(Error::Type(
                c"Response cannot be added to the cache".to_owned(),
            ))
        } else {
            Ok(())
        };
    }
    if response.status.raw_code() == 206 ||
        (require_ok && !response.status.in_range(200..=299)) ||
        response.headers.get_all(header::VARY).iter().any(|value| {
            value
                .as_bytes()
                .split(|byte| *byte == b',')
                .any(|name| name.trim_ascii() == b"*")
        })
    {
        return Err(Error::Type(
            c"Response cannot be stored in the cache".to_owned(),
        ));
    }
    Ok(())
}

#[derive(JSTraceable, MallocSizeOf)]
struct CacheFetchReaction {
    #[no_trace]
    #[ignore_malloc_size_of = "The batch is shared across handlers"]
    batch: Rc<WriteBatch>,
    #[no_trace]
    request: Option<Box<NetRequest>>,
    index: usize,
}

impl Callback for CacheFetchReaction {
    fn callback(&self, cx: &mut CurrentRealm, value: HandleValue) {
        let Some(request) = self.request.as_ref() else {
            self.batch
                .reject(cx, |promise, cx| promise.reject(cx, value));
            return;
        };
        if let Ok(response) = root_from_handlevalue::<Response>(cx, value) {
            self.batch
                .read_response(cx, self.index, (**request).clone(), &response, true);
        } else {
            self.batch
                .reject(cx, |promise, cx| promise.reject_error(cx, cache_error()));
        }
    }
}

impl CacheMethods<crate::DomTypeHolder> for Cache {
    fn Match(
        &self,
        cx: &mut JSContext,
        request: RequestOrUSVString,
        options: &CacheQueryOptions,
    ) -> RootedPromise {
        self.query(
            cx,
            Some(request),
            |request| CacheOperation::Match {
                id: self.handle.id,
                request,
                options: cache_query(options),
                first: true,
            },
            true,
        )
    }

    fn MatchAll(
        &self,
        cx: &mut JSContext,
        request: Option<RequestOrUSVString>,
        options: &CacheQueryOptions,
    ) -> RootedPromise {
        self.query(
            cx,
            request,
            |request| CacheOperation::Match {
                id: self.handle.id,
                request,
                options: cache_query(options),
                first: false,
            },
            false,
        )
    }

    fn Keys(
        &self,
        cx: &mut JSContext,
        request: Option<RequestOrUSVString>,
        options: &CacheQueryOptions,
    ) -> RootedPromise {
        self.query(
            cx,
            request,
            |request| CacheOperation::Keys {
                id: self.handle.id,
                request,
                options: cache_query(options),
            },
            false,
        )
    }

    fn Delete(
        &self,
        cx: &mut JSContext,
        request: RequestOrUSVString,
        options: &CacheQueryOptions,
    ) -> RootedPromise {
        self.query(
            cx,
            Some(request),
            |request| CacheOperation::Delete {
                id: self.handle.id,
                request: request.unwrap(),
                options: cache_query(options),
            },
            false,
        )
    }

    fn Put(
        &self,
        cx: &mut JSContext,
        request: RequestOrUSVString,
        response: &Response,
    ) -> RootedPromise {
        let global = self.global();
        let promise = Promise::new(cx, &global);
        let request = cache_request(cx, &global, request).and_then(|request| {
            write_request(&request)?;
            Ok(request)
        });
        match request {
            Ok(request) => WriteBatch::new(self, &promise, 1, None)
                .read_response(cx, 0, *request, response, false),
            Err(error) => promise.reject_error(cx, error),
        }
        promise
    }

    fn Add(&self, cx: &mut JSContext, request: RequestOrUSVString) -> RootedPromise {
        self.AddAll(cx, vec![request])
    }

    fn AddAll(&self, cx: &mut JSContext, requests: Vec<RequestOrUSVString>) -> RootedPromise {
        let global = self.global();
        let promise = Promise::new(cx, &global);
        let requests: Fallible<Vec<_>> = requests
            .into_iter()
            .map(|input| {
                let request = request_object(cx, &global, input)?;
                let snapshot = snapshot_request(cx, &request);
                write_request(&snapshot)?;
                Ok((request, snapshot))
            })
            .collect();
        let requests = match requests {
            Ok(requests) => requests,
            Err(error) => {
                promise.reject_error(cx, error);
                return promise;
            },
        };
        if requests.is_empty() {
            promise.resolve_native(cx, &());
            return promise;
        }
        let abort = AbortController::new_with_proto(cx, &global, None);
        let batch = WriteBatch::new(self, &promise, requests.len(), Some(&abort));
        let mut realm = enter_auto_realm(cx, &*global);
        let cx = &mut realm.current_realm();
        for (index, (request, snapshot)) in requests.into_iter().enumerate() {
            let signal = AbortSignal::create_dependent_abort_signal(
                cx,
                vec![request.Signal(), abort.signal()],
                &global,
            );
            let init = RootedTraceableBox::new(RequestInit {
                signal: Some(Some(signal)),
                ..RequestInit::default()
            });
            let fetched = Fetch(&global, RequestOrUSVString::Request(request), &init, cx);
            let handler = PromiseNativeHandler::new(
                cx,
                &global,
                Some(Box::new(CacheFetchReaction {
                    batch: batch.clone(),
                    request: Some(snapshot),
                    index,
                })),
                Some(Box::new(CacheFetchReaction {
                    batch: batch.clone(),
                    request: None,
                    index,
                })),
            );
            fetched.append_native_handler(cx, &handler);
        }
        promise
    }
}
