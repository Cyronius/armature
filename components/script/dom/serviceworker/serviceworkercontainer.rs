/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::jsval::{NullValue, UndefinedValue};
use js::realm::CurrentRealm;
use js::rust::wrappers2::JS_ClearPendingException;
use script_bindings::callback::RootedCallback;
use script_bindings::cell::DomRefCell;
use script_bindings::inheritance::Castable;
use script_bindings::reflector::reflect_dom_object;
use script_bindings::utils::to_frozen_array;
use servo_base::generic_channel::GenericCallback;
use servo_constellation_traits::{
    Job, JobError, JobResult, JobResultValue, JobType, ScriptToConstellationMessage,
    ServiceWorkerAlgorithm, ServiceWorkerAlgorithmResult, ServiceWorkerClientMessage,
    ServiceWorkerRegistrationInfo, ServiceWorkerScriptType,
};

use crate::dom::RootedPromise;
use crate::dom::bindings::codegen::Bindings::EventHandlerBinding::EventHandlerNonNull;
use crate::dom::bindings::codegen::Bindings::ServiceWorkerContainerBinding::{
    RegistrationOptions, ServiceWorkerContainerMethods,
};
use crate::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
use crate::dom::bindings::codegen::Bindings::WorkerBinding::WorkerType;
use crate::dom::bindings::codegen::UnionTypes::WindowProxyOrMessagePortOrServiceWorker;
use crate::dom::bindings::error::Error;
use crate::dom::bindings::refcounted::{Trusted, TrustedPromise};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::{DOMString, USVString};
use crate::dom::bindings::structuredclone;
use crate::dom::event::Event;
use crate::dom::eventtarget::EventTarget;
use crate::dom::globalscope::GlobalScope;
use crate::dom::promise::Promise;
use crate::dom::serviceworker::ServiceWorker;
use crate::dom::serviceworkerregistration::{
    ServiceWorkerRegistration, service_worker_update_cache,
};
use crate::dom::types::MessageEvent;
use crate::realms::enter_auto_realm;

/// <https://w3c.github.io/ServiceWorker/#serviceworkercontainer>
#[dom_struct]
pub(crate) struct ServiceWorkerContainer {
    eventtarget: EventTarget,
    message_queue_enabled: Cell<bool>,
    #[no_trace]
    queued_messages: DomRefCell<Vec<ServiceWorkerClientMessage>>,
}

impl ServiceWorkerContainer {
    fn new_inherited(message_queue_enabled: bool) -> ServiceWorkerContainer {
        ServiceWorkerContainer {
            eventtarget: EventTarget::new_inherited(),
            message_queue_enabled: Cell::new(message_queue_enabled),
            queued_messages: Default::default(),
        }
    }

    pub(crate) fn new(cx: &mut JSContext, global: &GlobalScope) -> DomRoot<ServiceWorkerContainer> {
        let message_queue_enabled = global
            .as_window()
            .Document()
            .navigation_timing()
            .dom_content_loaded_event_end
            .get()
            .is_some();
        reflect_dom_object(
            cx,
            Box::new(ServiceWorkerContainer::new_inherited(message_queue_enabled)),
            global,
        )
    }

    /// <https://w3c.github.io/ServiceWorker/#reject-job-promise>
    /// <https://w3c.github.io/ServiceWorker/#resolve-job-promise>
    fn handle_job_result(&self, cx: &mut JSContext, result: JobResult, promise: &RootedPromise) {
        let global = self.global();
        match result {
            // <https://w3c.github.io/ServiceWorker/#reject-job-promise>
            // Step 2.2: Queue a task, on equivalentJob’s client’s responsible event loop
            // using the DOM manipulation task source,
            // to reject equivalentJob’s job promise with a new exception with errorData,
            // in equivalentJob’s client’s Realm.
            // Note: we are in the task already.
            JobResult::RejectPromise(error) => match error {
                JobError::TypeError => {
                    promise.reject_error(
                        cx,
                        Error::Type(c"Failed to register a ServiceWorker".to_owned()),
                    );
                },
                JobError::SecurityError => {
                    promise.reject_error(
                        cx,
                        Error::Security(Some(
                            "The Service Worker registration was blocked for security reasons"
                                .into(),
                        )),
                    );
                },
            },
            // <https://w3c.github.io/ServiceWorker/#resolve-job-promise>
            JobResult::ResolvePromise(value) => match value {
                JobResultValue::Unregister(success) => {
                    promise.resolve_native(cx, &success);
                },
                JobResultValue::Register(value) => {
                    let registration = global.get_serviceworker_registration(cx, &value);
                    promise.resolve_native(cx, &*registration);
                },
            },
        }
    }

    /// Continuation of the parallel steps from
    /// <https://w3c.github.io/ServiceWorker/#dom-serviceworkercontainer-getregistration>
    fn handle_match_registration_result(
        &self,
        cx: &mut JSContext,
        registration_info: Option<ServiceWorkerRegistrationInfo>,
        promise: &RootedPromise,
    ) {
        // Step 8.1 Let registration be the result of running Match Service Worker Registration given storage key and clientURL.
        // Note: the `registration_info` argument is the result from the parallel algorithm run.

        // Step 8.2: If registration is null, resolve promise with undefined and abort these steps.
        let Some(info) = registration_info else {
            promise.resolve_native(cx, &());
            return;
        };

        // Step 8.3: Resolve promise with the result of getting the service worker registration object
        // that represents registration in promise’s relevant settings object.
        let registration = self.global().get_serviceworker_registration(cx, &info);
        promise.resolve_native(cx, &*registration);
    }

    fn handle_algorithm_result(
        &self,
        cx: &mut JSContext,
        result: ServiceWorkerAlgorithmResult,
        promise: Option<RootedPromise>,
    ) {
        match result {
            ServiceWorkerAlgorithmResult::Job(job_result) => {
                if let Some(promise) = promise {
                    self.handle_job_result(cx, job_result, &promise);
                }
            },
            ServiceWorkerAlgorithmResult::MatchServiceWorkerRegistration(registration_info) => {
                if let Some(promise) = promise {
                    self.handle_match_registration_result(cx, registration_info, &promise);
                }
            },
            ServiceWorkerAlgorithmResult::LifecycleUpdate(update) => {
                self.global().update_service_worker_lifecycle(cx, &update);
            },
        }
    }

    pub(crate) fn receive_worker_message(&self, message: ServiceWorkerClientMessage) {
        if !self.message_queue_enabled.get() {
            self.queued_messages.borrow_mut().push(message);
            return;
        }
        let container = Trusted::new(self);
        self.global()
            .task_manager()
            .dom_manipulation_task_source()
            .queue(task!(deliver_service_worker_message: move |cx| {
                container.root().dispatch_worker_message(cx, message);
            }));
    }

    pub(crate) fn enable_message_queue(&self) {
        if !self.message_queue_enabled.replace(true) {
            let messages = std::mem::take(&mut *self.queued_messages.borrow_mut());
            for message in messages {
                self.receive_worker_message(message);
            }
        }
    }

    #[expect(unsafe_code)]
    fn dispatch_worker_message(&self, cx: &mut JSContext, message: ServiceWorkerClientMessage) {
        let ServiceWorkerClientMessage {
            data,
            source,
            scope_url,
            script_url,
            origin,
            state,
        } = message;
        // <https://w3c.github.io/ServiceWorker/#dom-client-postmessage-message-options>
        // Add a task that runs the following steps to destination’s client message queue:
        // Note: we are in the task.
        // Step 4.5.2: Let source be the result of getting the service worker object
        // that represents contextObject’s relevant global object’s service worker in targetClient.
        let global = self.global();
        let mut realm = enter_auto_realm(cx, &*global);
        let cx = &mut realm.current_realm();

        let source = global.get_serviceworker(cx, &script_url, &scope_url, source);
        source.set_state(state);
        let source = WindowProxyOrMessagePortOrServiceWorker::ServiceWorker(source);

        rooted!(&in(cx) let mut message_val = UndefinedValue());
        let (name, ports) = match structuredclone::read(cx, &global, data, message_val.handle_mut())
        {
            Ok(ports) => (atom!("message"), ports),
            Err(error) => {
                if matches!(error, Error::JSFailed) {
                    // The deserialization failure is reported through the event.
                    unsafe { JS_ClearPendingException(cx) };
                }
                message_val.handle_mut().set(NullValue());
                (atom!("messageerror"), Vec::new())
            },
        };
        let event = MessageEvent::new(
            cx,
            &global,
            name,
            false,
            false,
            message_val.handle(),
            DOMString::from(origin.ascii_serialization().as_ref()),
            Some(&source),
            DOMString::new(),
            ports,
        );
        event.upcast::<Event>().fire(cx, self.upcast());
    }

    fn resolve_registrations(
        &self,
        cx: &mut JSContext,
        promise: &RootedPromise,
        infos: Vec<ServiceWorkerRegistrationInfo>,
    ) {
        let global = self.global();
        let registrations: Vec<DomRoot<ServiceWorkerRegistration>> = infos
            .into_iter()
            .map(|info| global.get_serviceworker_registration(cx, &info))
            .collect();
        let mut realm = enter_auto_realm(cx, &**promise);
        let cx = &mut realm.current_realm();
        rooted!(&in(cx) let mut array = UndefinedValue());
        to_frozen_array(cx, &registrations, array.handle_mut());
        promise.resolve(cx, array.handle());
    }

    fn algorithm_callback(
        &self,
        promise: &RootedPromise,
    ) -> Result<GenericCallback<ServiceWorkerAlgorithmResult>, servo_base::generic_channel::SendError>
    {
        let listener = Trusted::new(self);
        let mut pending = Some(TrustedPromise::from(promise));
        let task_source = self
            .global()
            .task_manager()
            .dom_manipulation_task_source()
            .to_sendable();

        GenericCallback::<ServiceWorkerAlgorithmResult>::new(move |result| {
            // A registration keeps its callback for messages emitted by its worker.
            // Those messages can arrive before or after the registration's job result.
            let promise = if matches!(
                &result,
                Ok(ServiceWorkerAlgorithmResult::LifecycleUpdate(_))
            ) {
                None
            } else {
                pending.take()
            };
            let listener = listener.clone();
            task_source.queue(task!(service_worker_algorithm_result: move |cx| {
                match result {
                    Ok(result) => {
                        let promise = promise.map(|promise| promise.root(cx));
                        listener.root().handle_algorithm_result(cx, result, promise);
                    },
                    Err(_) => {
                        if let Some(promise) = promise {
                            promise.root(cx).reject_error(cx, Error::Operation(Some("The Service Worker request could not be completed".into())));
                        }
                    },
                }
            }));
        })
    }
}

impl ServiceWorkerContainerMethods<crate::DomTypeHolder> for ServiceWorkerContainer {
    /// <https://w3c.github.io/ServiceWorker/#service-worker-container-controller-attribute>
    fn GetController(&self) -> Option<DomRoot<ServiceWorker>> {
        self.global().service_worker_controller()
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-container-ready-attribute>
    fn Ready(&self, cx: &mut JSContext) -> RootedPromise {
        self.global().service_worker_ready(cx)
    }

    /// <https://w3c.github.io/ServiceWorker/#dom-serviceworkercontainer-register> - A
    /// and <https://w3c.github.io/ServiceWorker/#start-register> - B
    fn Register(
        &self,
        realm: &mut CurrentRealm,
        script_url: USVString,
        options: &RegistrationOptions,
    ) -> RootedPromise {
        // A: Step 2.
        let global = self.global();

        // A: Step 1
        let promise = Promise::new_in_realm(realm);
        let USVString(ref script_url) = script_url;

        // A: Step 3
        let api_base_url = global.api_base_url();
        let mut script_url = match api_base_url.join(script_url) {
            Ok(url) => url,
            Err(_) => {
                // B: Step 1
                promise.reject_error(realm, Error::Type(c"Invalid script URL".to_owned()));
                return promise;
            },
        };

        // A: Step 4-5
        let mut scope = match options.scope {
            Some(ref scope) => {
                let USVString(inner_scope) = scope;
                match api_base_url.join(inner_scope) {
                    Ok(url) => url,
                    Err(_) => {
                        promise.reject_error(realm, Error::Type(c"Invalid scope URL".to_owned()));
                        return promise;
                    },
                }
            },
            // A script URL that can't be a base (for example in a detached iframe's
            // about:blank document) has no default scope.
            None => match script_url.join("./") {
                Ok(url) => url,
                Err(_) => {
                    promise.reject_error(
                        realm,
                        Error::Type(c"Only secure origins are allowed".to_owned()),
                    );
                    return promise;
                },
            },
        };

        // A: Step 6 -> invoke B.

        // Fragments do not identify worker scripts or registrations.
        script_url.set_fragment(None);
        scope.set_fragment(None);

        // B: Step 3
        match script_url.scheme() {
            "https" | "http" => {},
            _ => {
                promise.reject_error(
                    realm,
                    Error::Type(c"Only secure origins are allowed".to_owned()),
                );
                return promise;
            },
        }
        // B: Step 4
        if script_url.path().to_ascii_lowercase().contains("%2f") ||
            script_url.path().to_ascii_lowercase().contains("%5c")
        {
            promise.reject_error(
                realm,
                Error::Type(c"Script URL contains forbidden characters".to_owned()),
            );
            return promise;
        }

        // B: Step 6
        match scope.scheme() {
            "https" | "http" => {},
            _ => {
                promise.reject_error(
                    realm,
                    Error::Type(c"Only secure origins are allowed".to_owned()),
                );
                return promise;
            },
        }
        // B: Step 7
        if scope.path().to_ascii_lowercase().contains("%2f") ||
            scope.path().to_ascii_lowercase().contains("%5c")
        {
            promise.reject_error(
                realm,
                Error::Type(c"Scope URL contains forbidden characters".to_owned()),
            );
            return promise;
        }

        let mut scope_things =
            ServiceWorkerRegistration::create_scope_things(&global, script_url.clone());
        scope_things.script_type = match options.type_ {
            WorkerType::Classic => ServiceWorkerScriptType::Classic,
            WorkerType::Module => ServiceWorkerScriptType::Module,
        };

        // B: Step 8 - 13

        // Step 10: Let storage key be the result of running obtain a storage key given client.
        let Some(storage_key) = global.obtain_storage_key() else {
            promise.reject_error(
                realm,
                Error::Type(c"Failed to obtain a storage key".to_owned()),
            );
            return promise;
        };

        let Ok(result_handler) = self.algorithm_callback(&promise) else {
            promise.reject_error(
                realm,
                Error::Operation(Some("Could not reach the Service Worker manager".into())),
            );
            return promise;
        };
        let job = Job::create_job(
            JobType::Register(service_worker_update_cache(options.updateViaCache)),
            scope,
            script_url,
            Some(result_handler),
            global.creation_url(),
            Some(scope_things),
            storage_key,
        );

        // B: Step 14: schedule job.
        if global
            .script_to_constellation_chan()
            .send(ScriptToConstellationMessage::ServiceWorkerAlgorithm(
                ServiceWorkerAlgorithm::StartRegister(job),
            ))
            .is_err()
        {
            debug_assert!(
                false,
                "Failed to send StartRegister algorithm message to the constellation."
            );
            promise.reject_error(
                realm,
                Error::Type(c"Failed to register a ServiceWorker".to_owned()),
            );
        }

        // A: Step 7
        promise
    }

    /// <https://w3c.github.io/ServiceWorker/#navigator-service-worker-getRegistration>
    fn GetRegistration(&self, realm: &mut CurrentRealm, client_url: USVString) -> RootedPromise {
        // Step 1: Let client be this’s service worker client.
        let global = self.global();

        // Step 7: Let promise be a new promise.
        // Note: done here so it can be used to handle failure of the below steps.
        let promise = Promise::new_in_realm(realm);

        // Step 2: Let client storage key be the result of running obtain a storage key given client.
        let Some(storage_key) = global.obtain_storage_key() else {
            promise.reject_error(
                realm,
                Error::Type(c"Failed to obtain a storage key".to_owned()),
            );
            return promise;
        };

        // Step 3: Let clientURL be the result of parsing clientURL with this’s relevant settings object’s API base URL.
        let mut client_url = match global.api_base_url().join(&client_url.0) {
            Ok(url) => url,
            Err(_) => {
                // Step 4: If clientURL is failure, return a promise rejected with a TypeError.
                promise.reject_error(realm, Error::Type(c"Failed to parse clientURL".to_owned()));
                return promise;
            },
        };

        // Step 5: Set clientURL’s fragment to null.
        client_url.set_fragment(None);

        // Step 6: If the origin of clientURL is not client’s origin, return a promise rejected with a "SecurityError" DOMException.
        if &client_url.origin() != global.origin().immutable() {
            promise.reject_error(
                realm,
                Error::Security(Some(
                    "The client URL is not same-origin with this document".into(),
                )),
            );
            return promise;
        }

        let Ok(result_handler) = self.algorithm_callback(&promise) else {
            promise.reject_error(
                realm,
                Error::Operation(Some("Could not reach the Service Worker manager".into())),
            );
            return promise;
        };

        // Step 8: Run the following substeps in parallel:
        // Note: continues in parallel in the service worker manager,
        // by way of the constellation.
        if global
            .script_to_constellation_chan()
            .send(ScriptToConstellationMessage::ServiceWorkerAlgorithm(
                ServiceWorkerAlgorithm::MatchServiceWorkerRegistration {
                    client_url,
                    storage_key,
                    result_handler,
                },
            ))
            .is_err()
        {
            promise.reject_error(
                realm,
                Error::Type(c"Failed to send MatchServiceWorkerRegistration algorithm".to_owned()),
            );
        }

        // Step 9: Return promise.
        promise
    }

    /// <https://w3c.github.io/ServiceWorker/#dom-serviceworkercontainer-getregistrations>
    fn GetRegistrations(&self, realm: &mut CurrentRealm) -> RootedPromise {
        let promise = Promise::new_in_realm(realm);
        let global = self.global();
        let Some(storage_key) = global.obtain_storage_key() else {
            self.resolve_registrations(realm, &promise, Vec::new());
            return promise;
        };

        let container = Trusted::new(self);
        let mut pending = Some(TrustedPromise::from(&promise));
        let tasks = global
            .task_manager()
            .dom_manipulation_task_source()
            .to_sendable();
        let result_handler = GenericCallback::<Vec<ServiceWorkerRegistrationInfo>>::new(
            move |result| {
                let Some(pending) = pending.take() else {
                    return;
                };
                let container = container.clone();
                tasks.queue(task!(get_service_worker_registrations: move |cx| {
                    let promise = pending.root(cx);
                    let container = container.root();
                    match result {
                        Ok(infos) => container.resolve_registrations(cx, &promise, infos),
                        Err(_) => promise.reject_error(
                            cx, Error::Type(c"Failed to get ServiceWorker registrations".to_owned()),
                        ),
                    }
                }));
            },
        );
        let sent = result_handler.is_ok_and(|result_handler| {
            global
                .script_to_constellation_chan()
                .send(ScriptToConstellationMessage::ServiceWorkerAlgorithm(
                    ServiceWorkerAlgorithm::GetRegistrations {
                        storage_key,
                        result_handler,
                    },
                ))
                .is_ok()
        });
        if !sent {
            promise.reject_error(
                realm,
                Error::Type(c"Failed to request ServiceWorker registrations".to_owned()),
            );
        }
        promise
    }

    // <https://w3c.github.io/ServiceWorker/#dom-serviceworkercontainer-onmessage>
    fn StartMessages(&self) {
        self.enable_message_queue();
    }

    fn GetOnmessage(&self, cx: &mut JSContext) -> Option<RootedCallback<EventHandlerNonNull>> {
        self.upcast::<EventTarget>()
            .get_event_handler_common(cx, "message")
    }

    fn SetOnmessage(
        &self,
        cx: &mut JSContext,
        listener: Option<RootedCallback<EventHandlerNonNull>>,
    ) {
        self.upcast::<EventTarget>()
            .set_event_handler_common(cx, "message", listener);
        self.enable_message_queue();
    }

    // <https://w3c.github.io/ServiceWorker/#dom-serviceworkercontainer-onmessageerror>
    event_handler!(messageerror, GetOnmessageerror, SetOnmessageerror);
    event_handler!(
        controllerchange,
        GetOncontrollerchange,
        SetOncontrollerchange
    );
}
