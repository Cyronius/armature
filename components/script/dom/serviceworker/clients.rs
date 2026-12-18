/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::reflector::{Reflector, reflect_dom_object};
use servo_base::generic_channel::GenericCallback;
use servo_constellation_traits::ServiceWorkerClaimError;
use uuid::Uuid;

use crate::dom::bindings::codegen::Bindings::ClientBinding::ClientType;
use crate::dom::bindings::codegen::Bindings::ClientsBinding::{ClientQueryOptions, ClientsMethods};
use crate::dom::bindings::error::Error;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::refcounted::{Trusted, TrustedPromise};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::client::{Client, client_id};
use crate::dom::promise::{Promise, RootedPromise};
use crate::dom::serviceworkerglobalscope::ServiceWorkerGlobalScope;

#[dom_struct]
pub(crate) struct Clients {
    reflector_: Reflector,
}

impl Clients {
    pub(crate) fn new(cx: &mut JSContext, global: &ServiceWorkerGlobalScope) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector_: Reflector::new(),
            }),
            global,
        )
    }

    fn query(
        &self,
        cx: &mut JSContext,
        id: Option<Uuid>,
        include_uncontrolled: bool,
    ) -> RootedPromise {
        let global = self.global();
        let worker = global
            .downcast::<ServiceWorkerGlobalScope>()
            .expect("Clients belong to a Service Worker");
        let promise = Promise::new(cx, &global);
        let task_source = global
            .task_manager()
            .dom_manipulation_task_source()
            .to_sendable();
        let destination = Trusted::new(worker);
        let mut pending = Some(TrustedPromise::new(&promise));
        let callback = GenericCallback::new(move |result| {
            let Some(pending) = pending.take() else {
                return;
            };
            let worker = destination.clone();
            task_source.queue(task!(resolve_service_worker_clients: move |cx| {
                let promise = pending.root(cx);
                let Ok(clients): Result<Vec<servo_constellation_traits::ServiceWorkerWindowClient>, _> = result else {
                    promise.reject_error(cx, Error::Operation(Some("Could not get the Service Worker's clients".into())));
                    return;
                };
                let worker = worker.root();
                if let Some(id) = id {
                    if let Some(client) = clients.into_iter().find(|info| client_id(info.pipeline_id) == id) {
                        let client = worker.window_client(cx, client);
                        promise.resolve_native(cx, client.upcast::<Client>());
                    } else {
                        promise.resolve_native(cx, &());
                    }
                } else {
                    let clients: Vec<_> = clients.into_iter().map(|info| {
                        let window = worker.window_client(cx, info);
                        DomRoot::from_ref(window.upcast::<Client>())
                    }).collect();
                    promise.resolve_native(cx, &clients);
                }
            }));
        });
        if callback.is_err() ||
            !worker.query_window_clients(include_uncontrolled, callback.unwrap())
        {
            promise.reject_error(
                cx,
                Error::Operation(Some("Could not get the Service Worker's clients".into())),
            );
        }
        promise
    }
}

impl ClientsMethods<crate::DomTypeHolder> for Clients {
    /// <https://w3c.github.io/ServiceWorker/#dom-clients-claim>
    fn Claim(&self, cx: &mut JSContext) -> RootedPromise {
        let global = self.global();
        let worker = global
            .downcast::<ServiceWorkerGlobalScope>()
            .expect("Clients belong to a Service Worker");
        let promise = Promise::new(cx, &global);
        let task_source = global
            .task_manager()
            .dom_manipulation_task_source()
            .to_sendable();
        let mut pending = Some(TrustedPromise::new(&promise));
        let callback = GenericCallback::new(move |result| {
            let Some(pending) = pending.take() else {
                return;
            };
            task_source.queue(task!(finish_claiming_service_worker_clients: move |cx| {
                let promise = pending.root(cx);
                match result {
                    Ok(Ok(())) => promise.resolve_native(cx, &()),
                    Ok(Err(ServiceWorkerClaimError::Inactive)) => promise.reject_error(
                        cx,
                        Error::InvalidState(Some("Only the active Service Worker can claim clients".into())),
                    ),
                    _ => promise.reject_error(cx, Error::Operation(Some("Could not claim Service Worker clients".into()))),
                }
            }));
        });
        if !callback.is_ok_and(|callback| worker.claim_clients(callback)) {
            promise.reject_error(
                cx,
                Error::Operation(Some("Could not contact the Service Worker manager".into())),
            );
        }
        promise
    }

    fn Get(&self, cx: &mut JSContext, id: DOMString) -> RootedPromise {
        let id_text = id.str();
        let Ok(id) = Uuid::parse_str(&id_text) else {
            return Promise::new_resolved(cx, &self.global(), ());
        };
        // The client ID is an exact string match.
        if id.to_string() != &*id_text {
            return Promise::new_resolved(cx, &self.global(), ());
        }
        self.query(cx, Some(id), true)
    }

    fn MatchAll(&self, cx: &mut JSContext, options: &ClientQueryOptions) -> RootedPromise {
        match options.type_ {
            ClientType::Window | ClientType::All => {
                self.query(cx, None, options.includeUncontrolled)
            },
            ClientType::Worker | ClientType::Sharedworker => {
                Promise::new_resolved(cx, &self.global(), Vec::<DomRoot<Client>>::new())
            },
        }
    }
}
