/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg_attr(crown, allow(crown::jscontext_first_arg))]

use std::cell::Cell;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::conversions::{ConversionResult, ToJSValConvertible};
use js::jsapi::Heap;
use js::jsval::{DoubleValue, JSVal, NullValue, ObjectValue, UndefinedValue};
use js::rust::HandleValue;
use profile_traits::generic_callback::GenericCallback;
use script_bindings::cell::DomRefCell;
use script_bindings::reflector::{DomObject, reflect_dom_object};
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{GenericSend, SendError};
use storage_traits::indexeddb::{
    AsyncOperation, AsyncReadOnlyOperation, BackendError, BackendResult, IndexedDBKeyRange,
    IndexedDBKeyType, IndexedDBRecord, IndexedDBThreadMsg, IndexedDBTxnMode, PutItemResult,
    SyncOperation,
};
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::IDBCursorBinding::IDBCursorDirection;
use crate::dom::bindings::codegen::Bindings::IDBObjectStoreBinding::IDBGetAllOptions;
use crate::dom::bindings::codegen::Bindings::IDBRequestBinding::{
    IDBRequestMethods, IDBRequestReadyState,
};
use crate::dom::bindings::codegen::Bindings::IDBTransactionBinding::IDBTransactionMode;
use crate::dom::bindings::codegen::UnionTypes::IDBObjectStoreOrIDBIndexOrIDBCursor;
use crate::dom::bindings::error::{Error, Fallible, create_dom_exception};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot, MutNullableDom};
use crate::dom::bindings::structuredclone;
use crate::dom::domexception::DOMException;
use crate::dom::event::{Event, EventBubbles, EventCancelable};
use crate::dom::eventtarget::EventTarget;
use crate::dom::globalscope::GlobalScope;
use crate::dom::indexeddb::idbcursor::{IDBCursor, IterationParam, iterate_cursor};
use crate::dom::indexeddb::idbcursorwithvalue::IDBCursorWithValue;
use crate::dom::indexeddb::idbindex::IDBIndex;
use crate::dom::indexeddb::idbobjectstore::IDBObjectStore;
use crate::dom::indexeddb::idbrecord::IDBRecord;
use crate::dom::indexeddb::idbtransaction::IDBTransaction;
use crate::dom::indexeddb::key::{
    convert_value_to_key_range, key_type_to_jsval, try_get_all_key_range,
};
use crate::realms::enter_auto_realm;

#[derive(Clone)]
struct RequestListener {
    request: Trusted<IDBRequest>,
    record_query: Option<RecordQuery>,
    request_id: u64,
}

#[derive(Clone)]
pub(crate) enum RecordQuery {
    Cursor(IterationParam),
    Select {
        index: Option<Trusted<IDBIndex>>,
        range: IndexedDBKeyRange,
        selection: RecordSelection,
    },
}

#[derive(Clone, Copy)]
pub(crate) enum RecordSelection {
    Value,
    PrimaryKey,
    Count,
    Multiple {
        kind: GetAllKind,
        direction: IDBCursorDirection,
        count: Option<u32>,
    },
}

#[derive(Clone, Copy)]
pub(crate) enum GetAllKind {
    Values,
    PrimaryKeys,
    Records,
}

impl RecordSelection {
    fn select(self, mut records: Vec<IndexedDBRecord>) -> IdbResult {
        match self {
            Self::Value => records.into_iter().next().map(|record| record.value).into(),
            Self::PrimaryKey => records
                .into_iter()
                .next()
                .map(|record| record.primary_key)
                .into(),
            Self::Count => IdbResult::Count(records.len() as u64),
            Self::Multiple {
                kind,
                direction,
                count,
            } => {
                if matches!(
                    direction,
                    IDBCursorDirection::Nextunique | IDBCursorDirection::Prevunique
                ) {
                    records.dedup_by(|a, b| a.key == b.key);
                }
                if matches!(
                    direction,
                    IDBCursorDirection::Prev | IDBCursorDirection::Prevunique
                ) {
                    records.reverse();
                }
                if let Some(count) = count.filter(|&count| count != 0) {
                    records.truncate(count as usize);
                }
                match kind {
                    GetAllKind::Values => {
                        IdbResult::Values(records.into_iter().map(|record| record.value).collect())
                    },
                    GetAllKind::PrimaryKeys => IdbResult::Keys(
                        records
                            .into_iter()
                            .map(|record| record.primary_key)
                            .collect(),
                    ),
                    GetAllKind::Records => IdbResult::Records(records),
                }
            },
        }
    }
}

pub(crate) struct GetAllQuery {
    range: IndexedDBKeyRange,
    direction: IDBCursorDirection,
    count: Option<u32>,
}

impl GetAllQuery {
    /// <https://w3c.github.io/IndexedDB/#create-a-request-to-retrieve-multiple-items>
    pub(crate) fn new(
        cx: &mut JSContext,
        query_or_options: HandleValue,
        count: Option<u32>,
    ) -> Fallible<Self> {
        if let Some(range) = try_get_all_key_range(cx, query_or_options)? {
            return Ok(Self {
                range,
                direction: IDBCursorDirection::Next,
                count,
            });
        }

        // A primitive that is neither a key nor null or undefined is an invalid query.
        if !query_or_options.is_object() {
            return Err(Error::Data(Some(
                "The query is not a valid key or key range".into(),
            )));
        }
        match IDBGetAllOptions::new(cx, query_or_options).map_err(|()| Error::JSFailed)? {
            ConversionResult::Success(options) => Self::from_options(cx, &options),
            ConversionResult::Failure(message) => Err(Error::Type(message.into_owned())),
        }
    }

    pub(crate) fn from_options(cx: &mut JSContext, options: &IDBGetAllOptions) -> Fallible<Self> {
        rooted!(&in(cx) let query = options.query.get());
        Ok(Self {
            range: convert_value_to_key_range(cx, query.handle(), None)?,
            direction: options.direction,
            count: options.count,
        })
    }

    pub(crate) fn execute(
        self,
        cx: &mut JSContext,
        store: &IDBObjectStore,
        index: Option<&IDBIndex>,
        kind: GetAllKind,
    ) -> Fallible<DomRoot<IDBRequest>> {
        let Self {
            range,
            direction,
            count,
        } = self;
        // For an ascending object store query, let SQL apply the range and limit.
        if index.is_none() &&
            matches!(
                direction,
                IDBCursorDirection::Next | IDBCursorDirection::Nextunique
            )
        {
            let count = count.filter(|&count| count != 0);
            match kind {
                GetAllKind::Values => {
                    return IDBRequest::execute_async(
                        cx,
                        store,
                        |callback| {
                            AsyncOperation::ReadOnly(AsyncReadOnlyOperation::GetAllItems {
                                callback,
                                key_range: range,
                                count,
                            })
                        },
                        None,
                        None,
                    );
                },
                GetAllKind::PrimaryKeys => {
                    return IDBRequest::execute_async(
                        cx,
                        store,
                        |callback| {
                            AsyncOperation::ReadOnly(AsyncReadOnlyOperation::GetAllKeys {
                                callback,
                                key_range: range,
                                count,
                            })
                        },
                        None,
                        None,
                    );
                },
                GetAllKind::Records => {},
            }
        }

        IDBRequest::select_records(
            cx,
            store,
            index,
            range,
            RecordSelection::Multiple {
                kind,
                direction,
                count,
            },
        )
    }
}

pub enum IdbResult {
    Key(IndexedDBKeyType),
    Keys(Vec<IndexedDBKeyType>),
    Value(Vec<u8>),
    Values(Vec<Vec<u8>>),
    Count(u64),
    Iterate(Vec<IndexedDBRecord>),
    Records(Vec<IndexedDBRecord>),
    Error(Error),
    None,
}

impl From<IndexedDBKeyType> for IdbResult {
    fn from(value: IndexedDBKeyType) -> Self {
        IdbResult::Key(value)
    }
}

impl From<Vec<IndexedDBKeyType>> for IdbResult {
    fn from(value: Vec<IndexedDBKeyType>) -> Self {
        IdbResult::Keys(value)
    }
}

impl From<Vec<u8>> for IdbResult {
    fn from(value: Vec<u8>) -> Self {
        IdbResult::Value(value)
    }
}

impl From<Vec<Vec<u8>>> for IdbResult {
    fn from(value: Vec<Vec<u8>>) -> Self {
        IdbResult::Values(value)
    }
}

impl From<PutItemResult> for IdbResult {
    fn from(value: PutItemResult) -> Self {
        match value {
            PutItemResult::Key(key) => Self::Key(key),
            PutItemResult::CannotOverwrite | PutItemResult::KeyGeneratorExhausted => {
                Self::Error(Error::Constraint(Some(
                    "The key already exists or the key generator is exhausted".into(),
                )))
            },
        }
    }
}

impl From<Vec<IndexedDBRecord>> for IdbResult {
    fn from(value: Vec<IndexedDBRecord>) -> Self {
        Self::Iterate(value)
    }
}

impl From<()> for IdbResult {
    fn from(_value: ()) -> Self {
        Self::None
    }
}

impl<T> From<Option<T>> for IdbResult
where
    T: Into<IdbResult>,
{
    fn from(value: Option<T>) -> Self {
        match value {
            Some(value) => value.into(),
            None => IdbResult::None,
        }
    }
}

impl From<u64> for IdbResult {
    fn from(value: u64) -> Self {
        IdbResult::Count(value)
    }
}

impl RequestListener {
    fn send_request_handled(cx: &mut JSContext, transaction: &IDBTransaction, request_id: u64) {
        let global = transaction.global();
        // https://w3c.github.io/IndexedDB/#transaction-lifecycle
        // A transaction is inactive after control returns to the event loop and
        // when events are not being dispatched. We call this after dispatching
        // the request event, so the backend can reevaluate commit eligibility.
        let send_result = global.storage_threads().send(IndexedDBThreadMsg::Sync(
            SyncOperation::RequestHandled {
                origin: global.origin().immutable().clone(),
                db_name: String::from(transaction.get_db_name()),
                txn: transaction.get_serial_number(),
                request_id,
            },
        ));
        if send_result.is_err() {
            error!("Failed to send SyncOperation::RequestHandled");
        }
        transaction.mark_request_handled(request_id);

        // This request's result has been handled by script, the
        // transaction might finally be ready to auto-commit.
        transaction.maybe_commit(cx);
    }

    // https://www.w3.org/TR/IndexedDB-3/#async-execute-request
    // Implements Step 5.4
    fn handle_async_request_finished(&self, cx: &mut JSContext, result: BackendResult<IdbResult>) {
        let request = self.request.root();
        let global = request.global();

        let transaction = request
            .transaction
            .get()
            .expect("Request unexpectedly has no transaction");
        if transaction.is_aborting() || transaction.is_finished() {
            return;
        }
        // Substep 1: Set the result of request to result.
        request.set_ready_state_done();

        let mut realm = enter_auto_realm(cx, &*request);
        let cx: &mut JSContext = &mut realm;
        rooted!(&in(cx) let mut answer = UndefinedValue());

        let result = result.map(|data| match (data, &self.record_query) {
            (
                IdbResult::Iterate(records),
                Some(RecordQuery::Select {
                    index,
                    range,
                    selection,
                }),
            ) => {
                let records = match index {
                    Some(index) => index.root().index_records(cx, records, range),
                    None => Ok(records),
                };
                match records {
                    Ok(records) => selection.select(records),
                    Err(error) => IdbResult::Error(error),
                }
            },
            (data, _) => data,
        });

        if let Ok(data) = result {
            match data {
                IdbResult::Key(key) => key_type_to_jsval(cx, &key, answer.handle_mut()),
                IdbResult::Keys(keys) => {
                    rooted!(&in(cx) let mut array = vec![JSVal::default(); keys.len()]);
                    for (i, key) in keys.into_iter().enumerate() {
                        key_type_to_jsval(cx, &key, array.handle_mut_at(i));
                    }
                    array.to_jsval(cx, answer.handle_mut());
                },
                IdbResult::Value(serialized_data) => {
                    let result = postcard::from_bytes(&serialized_data)
                        .map_err(|_| Error::Data(Some("The stored value could not be read".into())))
                        .and_then(|data| {
                            structuredclone::read(cx, &global, data, answer.handle_mut())
                        });
                    if let Err(e) = result {
                        warn!("Error reading structuredclone data");
                        Self::handle_async_request_error(&global, cx, request, e, self.request_id);
                        return;
                    };
                },
                IdbResult::Values(serialized_values) => {
                    rooted!(&in(cx) let mut values = vec![JSVal::default(); serialized_values.len()]);
                    for (i, serialized_data) in serialized_values.into_iter().enumerate() {
                        let result = postcard::from_bytes(&serialized_data)
                            .map_err(|_| {
                                Error::Data(Some("The stored value could not be read".into()))
                            })
                            .and_then(|data| {
                                structuredclone::read(cx, &global, data, values.handle_mut_at(i))
                            });
                        if let Err(e) = result {
                            warn!("Error reading structuredclone data");
                            Self::handle_async_request_error(
                                &global,
                                cx,
                                request,
                                e,
                                self.request_id,
                            );
                            return;
                        };
                    }
                    values.to_jsval(cx, answer.handle_mut());
                },
                IdbResult::Records(records) => {
                    rooted!(&in(cx) let mut values = vec![JSVal::default(); records.len()]);
                    for (i, record) in records.into_iter().enumerate() {
                        match IDBRecord::new(cx, &global, record) {
                            Ok(record) => record.to_jsval(cx, values.handle_mut_at(i)),
                            Err(error) => {
                                Self::handle_async_request_error(
                                    &global,
                                    cx,
                                    request,
                                    error,
                                    self.request_id,
                                );
                                return;
                            },
                        }
                    }
                    values.to_jsval(cx, answer.handle_mut());
                },
                IdbResult::Count(count) => {
                    answer.handle_mut().set(DoubleValue(count as f64));
                },
                IdbResult::Iterate(records) => {
                    let Some(RecordQuery::Cursor(param)) = &self.record_query else {
                        unreachable!("An unprocessed record snapshot requires a cursor");
                    };
                    let cursor = match iterate_cursor(&global, cx, param, records) {
                        Ok(cursor) => cursor,
                        Err(e) => {
                            warn!("Error reading structuredclone data");
                            Self::handle_async_request_error(
                                &global,
                                cx,
                                request,
                                e,
                                self.request_id,
                            );
                            return;
                        },
                    };
                    if let Some(cursor) = cursor {
                        match cursor.downcast::<IDBCursorWithValue>() {
                            Some(cursor_with_value) => {
                                answer.handle_mut().set(ObjectValue(
                                    *cursor_with_value.reflector().get_jsobject(),
                                ));
                            },
                            None => {
                                answer
                                    .handle_mut()
                                    .set(ObjectValue(*cursor.reflector().get_jsobject()));
                            },
                        }
                    } else {
                        answer.handle_mut().set(NullValue());
                    }
                },
                IdbResult::None => {
                    // no-op
                },
                IdbResult::Error(error) => {
                    // Substep 2
                    Self::handle_async_request_error(&global, cx, request, error, self.request_id);
                    return;
                },
            }

            // Substep 3.1: Set the result of request to answer.
            request.set_result(answer.handle());

            // Substep 3.2: Set the error of request to undefined
            request.set_error(cx, None);

            // https://w3c.github.io/IndexedDB/#fire-success-event
            // Step 1: Let event be the result of creating an event using Event.
            // Step 2: Set event’s type attribute to "success".
            // Step 3: Set event’s bubbles and cancelable attributes to false.
            let event = Event::new(
                cx,
                &global,
                Atom::from("success"),
                EventBubbles::DoesNotBubble,
                EventCancelable::NotCancelable,
            );

            // Step 5: Let legacyOutputDidListenersThrowFlag be initially false.
            let did_listeners_throw = Cell::new(false);
            // Step 6: If transaction’s state is inactive, then set transaction’s state to active.
            if transaction.is_inactive() {
                transaction.set_active_flag(true);
            }
            // Step 7: Dispatch event at request with legacyOutputDidListenersThrowFlag.
            event
                .upcast::<Event>()
                .fire_with_legacy_output_did_listeners_throw(
                    cx,
                    request.upcast(),
                    &did_listeners_throw,
                );
            // Step 8: If transaction’s state is active, then:
            if transaction.is_active() {
                // Step 8.1: Set transaction’s state to inactive.
                transaction.set_active_flag(false);
                // Step 8.2: If legacyOutputDidListenersThrowFlag is true, then run abort a
                // transaction with transaction and a newly created "AbortError" DOMException.
                if did_listeners_throw.get() {
                    transaction.initiate_abort(
                        cx,
                        Some(Error::Abort(Some(
                            "An event listener threw an exception".into(),
                        ))),
                    );
                    transaction.request_backend_abort();
                }
            }
            transaction.request_finished();

            Self::send_request_handled(cx, &transaction, self.request_id);
        } else {
            // FIXME:(arihant2math) dispatch correct error
            // Substep 2
            Self::handle_async_request_error(
                &global,
                cx,
                request,
                Error::Data(Some("The request could not be completed".into())),
                self.request_id,
            );
        }
    }

    // https://www.w3.org/TR/IndexedDB-3/#async-execute-request
    // Implements Step 5.4.2
    fn handle_async_request_error(
        global: &GlobalScope,
        cx: &mut JSContext,
        request: DomRoot<IDBRequest>,
        error: Error,
        request_id: u64,
    ) {
        let transaction = request
            .transaction
            .get()
            .expect("Request has no transaction");
        // Substep 1: Set the result of request to undefined.
        rooted!(&in(cx) let undefined = UndefinedValue());
        request.set_result(undefined.handle());

        // Substep 2: Set the error of request to result.
        request.set_error(cx, Some(error.clone()));

        // https://w3c.github.io/IndexedDB/#fire-error-event
        // Step 1: Let event be the result of creating an event using Event.
        // Step 2: Set event’s type attribute to "error".
        // Step 3: Set event’s bubbles and cancelable attributes to true.
        let event = Event::new(
            cx,
            global,
            Atom::from("error"),
            EventBubbles::Bubbles,
            EventCancelable::Cancelable,
        );

        // If result is an error and transaction’s state is committing, then run abort a
        // transaction with transaction and result, and terminate these steps.
        if transaction.is_committing() {
            transaction.initiate_abort(cx, Some(error.clone()));
            transaction.request_backend_abort();
        }
        // Step 5: Let legacyOutputDidListenersThrowFlag be initially false.
        let did_listeners_throw = Cell::new(false);
        // Step 6: If transaction’s state is inactive, then set transaction’s state to active.
        if transaction.is_inactive() {
            transaction.set_active_flag(true);
        }
        // Step 7: Dispatch event at request with legacyOutputDidListenersThrowFlag.
        let default_not_prevented = event
            .upcast::<Event>()
            .fire_with_legacy_output_did_listeners_throw(
                cx,
                request.upcast(),
                &did_listeners_throw,
            );
        // Step 8: If transaction’s state is active, then:
        if transaction.is_active() {
            // Step 8.1: Set transaction’s state to inactive.
            transaction.set_active_flag(false);
            // Step 8.2: If legacyOutputDidListenersThrowFlag is true, then run abort a transaction
            // with transaction and a newly created "AbortError" DOMException and terminate these steps.
            // NOTE: This is done even if event’s canceled flag is false.
            // NOTE: This means that if an error event is fired and any of the event handlers throw an
            // exception, transaction’s error property is set to an AbortError rather than request’s
            // error, even if preventDefault() is never called.
            if did_listeners_throw.get() {
                transaction.initiate_abort(
                    cx,
                    Some(Error::Abort(Some(
                        "An event listener threw an exception".into(),
                    ))),
                );
                transaction.request_backend_abort();
            } else if default_not_prevented {
                // Step 8.3: If event’s canceled flag is false, then run abort a transaction
                // using transaction and request’s error, and terminate these steps.
                transaction.initiate_abort(cx, Some(error));
                transaction.request_backend_abort();
            }
        }
        transaction.request_finished();
        Self::send_request_handled(cx, &transaction, request_id);
    }
}

#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
enum RequestSource {
    ObjectStore(Dom<IDBObjectStore>),
    Index(Dom<IDBIndex>),
    Cursor(Dom<IDBCursor>),
}

#[dom_struct]
pub struct IDBRequest {
    eventtarget: EventTarget,
    #[ignore_malloc_size_of = "mozjs"]
    result: Heap<JSVal>,
    error: MutNullableDom<DOMException>,
    source: DomRefCell<Option<RequestSource>>,
    transaction: MutNullableDom<IDBTransaction>,
    ready_state: Cell<IDBRequestReadyState>,
}

impl IDBRequest {
    pub fn new_inherited() -> IDBRequest {
        IDBRequest {
            eventtarget: EventTarget::new_inherited(),

            result: Heap::default(),
            error: Default::default(),
            source: Default::default(),
            transaction: Default::default(),
            ready_state: Cell::new(IDBRequestReadyState::Pending),
        }
    }

    pub fn new(cx: &mut JSContext, global: &GlobalScope) -> DomRoot<IDBRequest> {
        reflect_dom_object(cx, Box::new(IDBRequest::new_inherited()), global)
    }

    pub(crate) fn set_index_source(&self, index: &IDBIndex) {
        *self.source.borrow_mut() = Some(RequestSource::Index(Dom::from_ref(index)));
    }

    pub(crate) fn set_cursor_source(&self, cursor: &IDBCursor) {
        *self.source.borrow_mut() = Some(RequestSource::Cursor(Dom::from_ref(cursor)));
    }

    /// Resolve a request still pending when its transaction was aborted.
    pub(crate) fn abort_pending(&self, cx: &mut JSContext) {
        self.set_ready_state_done();
        self.set_result(HandleValue::undefined());
        self.set_error(
            cx,
            Some(Error::Abort(Some("The transaction was aborted".into()))),
        );
        let event = Event::new(
            cx,
            &self.global(),
            Atom::from("error"),
            EventBubbles::Bubbles,
            EventCancelable::Cancelable,
        );
        event.fire(cx, self.upcast());
    }

    pub fn set_ready_state_done(&self) {
        self.ready_state.set(IDBRequestReadyState::Done);
    }

    pub fn set_result(&self, result: HandleValue) {
        self.result.set(result.get());
    }

    pub fn set_error(&self, cx: &mut JSContext, error: Option<Error>) {
        if let Some(error) = error {
            if let Ok(exception) = create_dom_exception(cx, &self.global(), error) {
                self.error.set(Some(&exception));
            }
        } else {
            self.error.set(None);
        }
    }

    pub fn set_transaction(&self, transaction: &IDBTransaction) {
        self.transaction.set(Some(transaction));
    }

    pub fn clear_transaction(&self) {
        self.transaction.set(None);
    }

    pub fn unset_done_flag(&self) {
        self.ready_state.set(IDBRequestReadyState::Pending);
    }

    fn is_done(&self) -> bool {
        self.ready_state.get() == IDBRequestReadyState::Done
    }

    pub(crate) fn transaction(&self) -> Option<DomRoot<IDBTransaction>> {
        self.transaction.get()
    }

    pub(crate) fn select_records(
        cx: &mut JSContext,
        store: &IDBObjectStore,
        index: Option<&IDBIndex>,
        range: IndexedDBKeyRange,
        selection: RecordSelection,
    ) -> Fallible<DomRoot<Self>> {
        let key_range = if index.is_some() {
            IndexedDBKeyRange::default()
        } else {
            range.clone()
        };
        Self::execute_async(
            cx,
            store,
            |callback| {
                AsyncOperation::ReadOnly(AsyncReadOnlyOperation::Iterate {
                    callback,
                    key_range,
                })
            },
            None,
            Some(RecordQuery::Select {
                index: index.map(Trusted::new),
                range,
                selection,
            }),
        )
        .inspect(|request| {
            if let Some(index) = index {
                request.set_index_source(index);
            }
        })
    }

    // https://www.w3.org/TR/IndexedDB-3/#asynchronously-execute-a-request
    pub fn execute_async<T, F>(
        cx: &mut JSContext,
        source: &IDBObjectStore,
        operation_fn: F,
        request: Option<DomRoot<IDBRequest>>,
        record_query: Option<RecordQuery>,
    ) -> Fallible<DomRoot<IDBRequest>>
    where
        T: Into<IdbResult> + for<'a> Deserialize<'a> + Serialize + Send + Sync + 'static,
        F: FnOnce(GenericCallback<BackendResult<T>>) -> AsyncOperation,
    {
        // Step 1: Let transaction be the transaction associated with source.
        let transaction = source.transaction();
        let global = transaction.global();
        // Step 2: Assert: transaction is active.
        if !transaction.is_active() || !transaction.is_usable() {
            return Err(Error::TransactionInactive(Some(
                "The transaction is not active".into(),
            )));
        }

        let request_id = transaction.allocate_request_id();

        // Step 3: If request was not given, let request be a new request with source as source.
        let request = request.unwrap_or_else(|| {
            let new_request = IDBRequest::new(cx, &global);
            *new_request.source.borrow_mut() =
                Some(RequestSource::ObjectStore(Dom::from_ref(source)));
            new_request.set_transaction(&transaction);
            new_request
        });

        // Step 4: Add request to the end of transaction’s request list.
        transaction.add_request(request_id, &request);

        // Step 5: Run the operation, and queue a returning task in parallel
        // the result will be put into `receiver`
        let transaction_mode = match transaction.get_mode() {
            IDBTransactionMode::Readonly => IndexedDBTxnMode::Readonly,
            IDBTransactionMode::Readwrite => IndexedDBTxnMode::Readwrite,
            IDBTransactionMode::Versionchange => IndexedDBTxnMode::Versionchange,
        };

        let response_listener = RequestListener {
            request: Trusted::new(&request),
            record_query: record_query.clone(),
            request_id,
        };

        let task_source = global
            .task_manager()
            .database_access_task_source()
            .to_sendable();

        let closure = move |message: Result<BackendResult<T>, SendError>| {
            let response_listener = response_listener.clone();
            task_source.queue(task!(request_callback: move |cx| {
                response_listener.handle_async_request_finished(
                    cx,
                    message.expect("Could not unwrap message").inspect_err(|e| {
                        if let BackendError::DbErr(e) = e {
                            error!("Error in IndexedDB operation: {}", e);
                        }
                    }).map(|t| t.into()),
                );
            }));
        };
        let callback = GenericCallback::new(closure).expect("Could not create callback");
        let operation = operation_fn(callback);

        assert_eq!(
            matches!(
                operation,
                AsyncOperation::ReadOnly(AsyncReadOnlyOperation::Iterate { .. })
            ),
            record_query.is_some(),
        );

        // Start is a backend database task (spec). Script does not model it with a
        // separate queued task, backend scheduling decides when requests begin.
        transaction
            .global()
            .storage_threads()
            .send(IndexedDBThreadMsg::Async(
                global.origin().immutable().clone(),
                String::from(transaction.get_db_name()),
                String::from(source.get_name()),
                transaction.get_serial_number(),
                request_id,
                transaction_mode,
                operation,
            ))
            .unwrap();

        // Step 6
        Ok(request)
    }
}

impl IDBRequestMethods<crate::DomTypeHolder> for IDBRequest {
    /// <https://www.w3.org/TR/IndexedDB-3/#dom-idbrequest-result>
    fn GetResult(
        &self,
        _cx: &mut JSContext,
        mut val: js::rust::MutableHandle<'_, js::jsapi::Value>,
    ) -> Fallible<()> {
        // Step 1. If this's done flag is false, then throw an "InvalidStateError" DOMException.
        if !self.is_done() {
            return Err(Error::InvalidState(Some(
                "Cannot get result on a request that is still pending.".into(),
            )));
        }

        // Step 2. Return this's result, or undefined if the request resulted in an error.
        val.set(self.result.get());
        Ok(())
    }

    /// <https://www.w3.org/TR/IndexedDB-3/#dom-idbrequest-error>
    fn GetError(&self) -> Fallible<Option<DomRoot<DOMException>>> {
        // Step 1. If this's done flag is false, then throw an "InvalidStateError" DOMException.
        if !self.is_done() {
            return Err(Error::InvalidState(Some(
                "Cannot get error on a request that is still pending.".into(),
            )));
        }

        // Step 2. Return this's error, or null if no error occurred.
        Ok(self.error.get())
    }

    /// <https://www.w3.org/TR/IndexedDB-3/#dom-idbrequest-source>
    fn GetSource(&self) -> Option<IDBObjectStoreOrIDBIndexOrIDBCursor> {
        Some(match self.source.borrow().as_ref()? {
            RequestSource::ObjectStore(store) => {
                IDBObjectStoreOrIDBIndexOrIDBCursor::IDBObjectStore(store.as_rooted())
            },
            RequestSource::Index(index) => {
                IDBObjectStoreOrIDBIndexOrIDBCursor::IDBIndex(index.as_rooted())
            },
            RequestSource::Cursor(cursor) => {
                IDBObjectStoreOrIDBIndexOrIDBCursor::IDBCursor(cursor.as_rooted())
            },
        })
    }

    /// <https://www.w3.org/TR/IndexedDB-3/#dom-idbrequest-transaction>
    fn GetTransaction(&self) -> Option<DomRoot<IDBTransaction>> {
        self.transaction.get()
    }

    /// <https://www.w3.org/TR/IndexedDB-3/#dom-idbrequest-readystate>
    fn ReadyState(&self) -> IDBRequestReadyState {
        self.ready_state.get()
    }

    // https://www.w3.org/TR/IndexedDB-3/#dom-idbrequest-onsuccess
    event_handler!(success, GetOnsuccess, SetOnsuccess);

    // https://www.w3.org/TR/IndexedDB-3/#dom-idbrequest-onerror
    event_handler!(error, GetOnerror, SetOnerror);
}
