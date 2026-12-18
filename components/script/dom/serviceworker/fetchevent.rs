/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::realm::CurrentRealm;
use js::rust::{HandleObject, HandleValue};
use net_traits::request::RequestMode;
use net_traits::{
    NetworkError, ServiceWorkerController, ServiceWorkerFetchRequest, ServiceWorkerFetchResult,
};
use script_bindings::domstring::TracedDOMString;
use script_bindings::reflector::reflect_dom_object_with_proto;
use servo_base::generic_channel::GenericCallback;
use stylo_atoms::Atom;

use crate::dom::RootedPromise;
use crate::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::dom::bindings::codegen::Bindings::ExtendableEventBinding::ExtendableEventMethods;
use crate::dom::bindings::codegen::Bindings::FetchEventBinding::{
    FetchEventInit, FetchEventMethods,
};
use crate::dom::bindings::conversions::root_from_handlevalue;
use crate::dom::bindings::error::{Error, ErrorResult, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::client::client_id;
use crate::dom::event::Event;
use crate::dom::extendableevent::ExtendableEvent;
use crate::dom::promise::{Promise, TracedPromise};
use crate::dom::promisenativehandler::{Callback, PromiseNativeHandler};
use crate::dom::request::Request;
use crate::dom::response::Response;
use crate::dom::serviceworkerglobalscope::{ServiceWorkerEventActivity, ServiceWorkerGlobalScope};

#[dom_struct]
pub(crate) struct FetchEvent {
    event: ExtendableEvent,
    request: Dom<Request>,
    preload_response: TracedPromise,
    handled: TracedPromise,
    client_id: TracedDOMString,
    resulting_client_id: TracedDOMString,
    replaces_client_id: TracedDOMString,
    respond_with_entered: Cell<bool>,
    #[no_trace]
    #[ignore_malloc_size_of = "Shared with the response transport"]
    response_activity: RefCell<Option<Arc<ServiceWorkerEventActivity>>>,
    #[no_trace]
    #[ignore_malloc_size_of = "The network thread owns the fetch result"]
    responder: RefCell<
        Option<(
            GenericCallback<ServiceWorkerFetchResult>,
            Option<ServiceWorkerController>,
        )>,
    >,
}

#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, expect(crown::unrooted_must_root))]
struct RespondWithReaction {
    event: Dom<FetchEvent>,
    rejected: bool,
}

impl Callback for RespondWithReaction {
    fn callback(&self, cx: &mut CurrentRealm, value: HandleValue) {
        let Some((sender, controller)) = self.event.responder.borrow_mut().take() else {
            return;
        };
        let activity = self.event.response_activity.borrow_mut().take();
        let response = if self.rejected {
            Err(NetworkError::ConnectionFailure)
        } else {
            root_from_handlevalue::<Response>(cx, value)
                .map_err(|_| NetworkError::ConnectionFailure)
                .and_then(|response| {
                    let request = self.event.request.request();
                    response.service_worker_response(cx, &request, activity)
                })
                .map(Some)
        };
        let handled = self.event.handled.root(cx);
        if response.is_ok() {
            handled.resolve_native(cx, &());
        } else {
            handled.reject_error(
                cx,
                Error::Network(Some(
                    "The response given to respondWith() was not usable".into(),
                )),
            );
        }
        let _ = sender.send(ServiceWorkerFetchResult {
            controller,
            response,
        });
    }
}

impl FetchEvent {
    pub(crate) fn dispatch(
        cx: &mut JSContext,
        worker: &ServiceWorkerGlobalScope,
        fetch: ServiceWorkerFetchRequest,
        controller: Option<ServiceWorkerController>,
    ) {
        let global = worker.upcast();
        let activity = worker.event_activity();
        let navigation = fetch.request.mode == RequestMode::Navigate;
        let pipeline = fetch
            .request
            .pipeline_id
            .map(|id| client_id(id).to_string())
            .unwrap_or_default();
        let Ok(request) = Request::for_service_worker(cx, global, fetch.request) else {
            let _ = fetch.response_chan.send(ServiceWorkerFetchResult {
                controller,
                response: Err(NetworkError::ConnectionFailure),
            });
            return;
        };
        let preload_response = Promise::new(cx, global);
        preload_response.resolve_native(cx, &());
        let handled = Promise::new(cx, global);
        let (client_id, resulting_client_id) = if navigation {
            (DOMString::new(), pipeline.into())
        } else {
            (pipeline.into(), DOMString::new())
        };
        let event = reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                event: ExtendableEvent::new_inherited(),
                request: Dom::from_ref(&*request),
                preload_response: preload_response.to_traced(),
                handled: handled.to_traced(),
                client_id: client_id.traced(),
                resulting_client_id: resulting_client_id.traced(),
                replaces_client_id: DOMString::new().traced(),
                respond_with_entered: Cell::new(false),
                response_activity: RefCell::new(Some(activity.clone())),
                responder: RefCell::new(Some((fetch.response_chan, controller))),
            }),
            worker,
            None,
        );
        event
            .upcast::<Event>()
            .init_event(Atom::from("fetch"), false, true);
        event
            .upcast::<ExtendableEvent>()
            .fire_with_lifetime(cx, worker.upcast(), move |_| drop(activity));
        if !event.respond_with_entered.get() {
            let response = if event.upcast::<Event>().DefaultPrevented() {
                handled.reject_error(
                    cx,
                    Error::Network(Some("The fetch event was canceled".into())),
                );
                Err(NetworkError::ConnectionFailure)
            } else {
                handled.resolve_native(cx, &());
                Ok(None)
            };
            if let Some((sender, controller)) = event.responder.borrow_mut().take() {
                let _ = sender.send(ServiceWorkerFetchResult {
                    controller,
                    response,
                });
            }
            event.response_activity.borrow_mut().take();
        }
    }
}

impl FetchEventMethods<crate::DomTypeHolder> for FetchEvent {
    fn Constructor(
        cx: &mut JSContext,
        worker: &ServiceWorkerGlobalScope,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &FetchEventInit,
    ) -> Fallible<DomRoot<Self>> {
        let preload_response = if let Some(promise) = &init.preloadResponse {
            promise.duplicate(cx)
        } else {
            let promise = Promise::new(cx, worker.upcast());
            promise.resolve_native(cx, &());
            promise
        };
        let handled = if let Some(promise) = &init.handled {
            promise.duplicate(cx)
        } else {
            Promise::new(cx, worker.upcast())
        };
        let event = reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                event: ExtendableEvent::new_inherited(),
                request: Dom::from_ref(&*init.request),
                preload_response: preload_response.to_traced(),
                handled: handled.to_traced(),
                client_id: init.clientId.clone().traced(),
                resulting_client_id: init.resultingClientId.clone().traced(),
                replaces_client_id: init.replacesClientId.clone().traced(),
                respond_with_entered: Cell::new(false),
                response_activity: RefCell::new(None),
                responder: RefCell::new(None),
            }),
            worker,
            proto,
        );
        event.upcast::<Event>().init_event(
            Atom::from(type_),
            init.parent.parent.bubbles,
            init.parent.parent.cancelable,
        );
        Ok(event)
    }

    fn Request(&self) -> DomRoot<Request> {
        DomRoot::from_ref(&*self.request)
    }

    fn PreloadResponse(&self, cx: &mut JSContext) -> RootedPromise {
        self.preload_response.root(cx)
    }

    fn Handled(&self, cx: &mut JSContext) -> RootedPromise {
        self.handled.root(cx)
    }

    fn ClientId(&self) -> DOMString {
        self.client_id.clone().root()
    }

    fn ResultingClientId(&self) -> DOMString {
        self.resulting_client_id.clone().root()
    }

    fn ReplacesClientId(&self) -> DOMString {
        self.replaces_client_id.clone().root()
    }

    fn IsTrusted(&self) -> bool {
        self.upcast::<Event>().IsTrusted()
    }

    fn RespondWith(&self, cx: &mut CurrentRealm, promise: &Promise) -> ErrorResult {
        let event = self.upcast::<Event>();
        if !event.dispatching() || self.respond_with_entered.get() {
            return Err(Error::InvalidState(Some(
                "respondWith() must be called once, while the event is dispatched".into(),
            )));
        }
        self.upcast::<ExtendableEvent>().WaitUntil(cx, promise)?;
        self.respond_with_entered.set(true);
        event.StopImmediatePropagation();
        let handler = PromiseNativeHandler::new(
            cx,
            &self.global(),
            Some(Box::new(RespondWithReaction {
                event: Dom::from_ref(self),
                rejected: false,
            })),
            Some(Box::new(RespondWithReaction {
                event: Dom::from_ref(self),
                rejected: true,
            })),
        );
        promise.append_native_handler(cx, &handler);
        Ok(())
    }
}
