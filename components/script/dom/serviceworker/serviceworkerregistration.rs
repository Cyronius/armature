/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use dom_struct::dom_struct;
use js::context::JSContext;
use net_traits::request::Referrer;
use script_bindings::cell::DomRefCell;
use script_bindings::reflector::reflect_dom_object;
use servo_base::generic_channel::GenericCallback;
use servo_base::id::{ServiceWorkerRegistrationId, WorkerId};
use servo_constellation_traits::{
    Job, JobError, JobResult, JobResultValue, JobType, ScopeThings, ScriptToConstellationMessage,
    ServiceWorkerAlgorithm, ServiceWorkerAlgorithmResult, ServiceWorkerScriptType,
    ServiceWorkerUpdateCache, WorkerScriptLoadOrigin,
};
use servo_url::ServoUrl;
use uuid::Uuid;

use crate::dom::RootedPromise;
use crate::dom::bindings::codegen::Bindings::ServiceWorkerBinding::{
    ServiceWorkerMethods, ServiceWorkerState,
};
use crate::dom::bindings::codegen::Bindings::ServiceWorkerGlobalScopeBinding::ServiceWorkerGlobalScopeMethods;
use crate::dom::bindings::codegen::Bindings::ServiceWorkerRegistrationBinding::{
    ServiceWorkerRegistrationMethods, ServiceWorkerUpdateViaCache,
};
use crate::dom::bindings::error::Error;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::refcounted::{Trusted, TrustedPromise};
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{DomRoot, MutNullableDom};
use crate::dom::bindings::str::{ByteString, USVString};
use crate::dom::cookiestoremanager::CookieStoreManager;
use crate::dom::eventtarget::EventTarget;
use crate::dom::globalscope::GlobalScope;
use crate::dom::navigationpreloadmanager::NavigationPreloadManager;
use crate::dom::promise::Promise;
use crate::dom::serviceworker::ServiceWorker;
use crate::dom::serviceworkerglobalscope::ServiceWorkerGlobalScope;
use crate::dom::window::Window;
use crate::dom::workerglobalscope::prepare_workerscope_init;

#[dom_struct]
pub(crate) struct ServiceWorkerRegistration {
    eventtarget: EventTarget,
    active: MutNullableDom<ServiceWorker>,
    installing: MutNullableDom<ServiceWorker>,
    waiting: MutNullableDom<ServiceWorker>,
    navigation_preload: MutNullableDom<NavigationPreloadManager>,
    // Each ServiceWorkerRegistration has an associated CookieStoreManager object.
    // https://cookiestore.spec.whatwg.org/#dom-serviceworkerregistration-cookies
    cookie_manager: MutNullableDom<CookieStoreManager>,
    #[no_trace]
    scope: ServoUrl,
    /// <https://w3c.github.io/ServiceWorker/#service-worker-registration-navigation-preload-enabled>
    navigation_preload_enabled: Cell<bool>,
    /// <https://w3c.github.io/ServiceWorker/#service-worker-registration-navigation-preload-header-value>
    navigation_preload_header_value: DomRefCell<ByteString>,
    update_via_cache: Cell<ServiceWorkerUpdateViaCache>,
    uninstalling: Cell<bool>,
    revision: Cell<Option<u64>>,
    last_update_found: Cell<Option<u64>>,
    #[no_trace]
    registration_id: ServiceWorkerRegistrationId,
}

impl ServiceWorkerRegistration {
    fn new_inherited(
        scope: ServoUrl,
        registration_id: ServiceWorkerRegistrationId,
    ) -> ServiceWorkerRegistration {
        ServiceWorkerRegistration {
            eventtarget: EventTarget::new_inherited(),
            active: MutNullableDom::new(None),
            installing: MutNullableDom::new(None),
            waiting: MutNullableDom::new(None),
            navigation_preload: MutNullableDom::new(None),
            cookie_manager: MutNullableDom::new(None),
            scope,
            // https://w3c.github.io/ServiceWorker/#service-worker-registration-navigation-preload-enabled
            // A service worker registration has an associated navigation preload enabled,
            // which is a boolean. It is initially set to false.
            navigation_preload_enabled: Cell::new(false),
            // https://w3c.github.io/ServiceWorker/#service-worker-registration-navigation-preload-header-value
            // A service worker registration has an associated navigation preload header value,
            // which is a byte sequence. It is initially set to `true`.
            navigation_preload_header_value: DomRefCell::new(ByteString::new(b"true".to_vec())),
            update_via_cache: Cell::new(ServiceWorkerUpdateViaCache::Imports),
            uninstalling: Cell::new(false),
            revision: Cell::new(None),
            last_update_found: Cell::new(None),
            registration_id,
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        scope: ServoUrl,
        registration_id: ServiceWorkerRegistrationId,
    ) -> DomRoot<ServiceWorkerRegistration> {
        reflect_dom_object(
            cx,
            Box::new(ServiceWorkerRegistration::new_inherited(
                scope,
                registration_id,
            )),
            global,
        )
    }

    /// <https://cookiestore.spec.whatwg.org/#subscribe>
    pub(crate) fn scope_url(&self) -> &ServoUrl {
        // Let url be registration's scope URL.
        &self.scope
    }

    /// The cookie change subscriptions of this registration's associated
    /// CookieStoreManager, as (name, url) pairs.
    pub(crate) fn cookie_change_subscriptions(&self) -> Vec<(Option<String>, Option<String>)> {
        self.cookie_manager
            .get()
            .map(|manager| manager.subscriptions_snapshot())
            .unwrap_or_default()
    }

    /// Does this registration have an active worker?
    pub(crate) fn is_active(&self) -> bool {
        self.active.get().is_some()
    }

    pub(crate) fn accept_snapshot(&self, revision: u64) -> bool {
        if self
            .revision
            .get()
            .is_some_and(|current| current >= revision)
        {
            return false;
        }
        self.revision.set(Some(revision));
        true
    }

    pub(crate) fn set_update_via_cache(&self, mode: ServiceWorkerUpdateCache) {
        let mode = match mode {
            ServiceWorkerUpdateCache::Imports => ServiceWorkerUpdateViaCache::Imports,
            ServiceWorkerUpdateCache::All => ServiceWorkerUpdateViaCache::All,
            ServiceWorkerUpdateCache::None => ServiceWorkerUpdateViaCache::None,
        };
        self.update_via_cache.set(mode);
    }

    pub(crate) fn set_workers(
        &self,
        installing: Option<&ServiceWorker>,
        waiting: Option<&ServiceWorker>,
        active: Option<&ServiceWorker>,
    ) {
        self.installing.set(installing);
        self.waiting.set(waiting);
        self.active.set(active);
    }

    pub(crate) fn notify_update_found(&self, cx: &mut JSContext, revision: u64) {
        if self.revision.get() == Some(revision) &&
            self.last_update_found.replace(Some(revision)) != Some(revision)
        {
            self.upcast::<EventTarget>()
                .fire_event(cx, "updatefound".into());
        }
    }

    pub(crate) fn get_navigation_preload_header_value(&self) -> ByteString {
        self.navigation_preload_header_value.borrow().clone()
    }

    pub(crate) fn set_navigation_preload_header_value(&self, value: ByteString) {
        let mut header_value = self.navigation_preload_header_value.borrow_mut();
        *header_value = value;
    }

    pub(crate) fn get_navigation_preload_enabled(&self) -> bool {
        self.navigation_preload_enabled.get()
    }

    pub(crate) fn set_navigation_preload_enabled(&self, flag: bool) {
        self.navigation_preload_enabled.set(flag)
    }

    pub(crate) fn create_scope_things(global: &GlobalScope, script_url: ServoUrl) -> ScopeThings {
        let worker_load_origin = WorkerScriptLoadOrigin {
            referrer_url: match global.get_referrer() {
                Referrer::Client(url) => Some(url),
                Referrer::ReferrerUrl(url) => Some(url),
                _ => None,
            },
            referrer_policy: global.get_referrer_policy(),
            pipeline_id: global.pipeline_id(),
        };

        #[cfg(feature = "webgl")]
        let webgl_chan = global
            .downcast::<Window>()
            .and_then(|window| window.webgl_chan());
        let worker_id = WorkerId(Uuid::new_v4());
        #[cfg(feature = "devtools")]
        let devtools_chan = global.devtools_chan().cloned();
        let init = prepare_workerscope_init(
            global,
            #[cfg(feature = "devtools")]
            None,
            Some(worker_id),
            #[cfg(feature = "webgl")]
            webgl_chan,
        );
        let browsing_context_id = global
            .downcast::<Window>()
            .map(|w: &Window| w.window_proxy().browsing_context_id())
            .expect("Service worker must be registered from a Window global");
        let webview_id = global
            .webview_id()
            .expect("Service worker must have a WebViewId");
        ScopeThings {
            script_url,
            script_type: ServiceWorkerScriptType::Classic,
            init,
            worker_load_origin,
            #[cfg(feature = "devtools")]
            devtools_chan,
            #[cfg(feature = "devtools")]
            worker_id,
            browsing_context_id,
            webview_id,
        }
    }

    fn schedule_job(
        &self,
        cx: &mut JSContext,
        promise: &RootedPromise,
        job_type: JobType,
        script_url: ServoUrl,
        scope_things: Option<ScopeThings>,
    ) {
        let global = self.global();
        let mut pending = Some(TrustedPromise::from(promise));
        let task_source = global
            .task_manager()
            .dom_manipulation_task_source()
            .to_sendable();
        let target = Trusted::new(&*global);
        let Ok(callback) = GenericCallback::new(move |result| {
            let target = target.clone();
            if let Ok(ServiceWorkerAlgorithmResult::LifecycleUpdate(update)) = result {
                task_source.queue(task!(service_worker_registration_lifecycle: move |cx| {
                    target.root().update_service_worker_lifecycle(cx, &update);
                }));
            } else if let Some(promise) = pending.take() {
                task_source.queue(task!(service_worker_registration_job: move |cx| {
                    let promise = promise.root(cx);
                    match result {
                        Ok(ServiceWorkerAlgorithmResult::Job(JobResult::ResolvePromise(
                            JobResultValue::Unregister(removed),
                        ))) => promise.resolve_native(cx, &removed),
                        Ok(ServiceWorkerAlgorithmResult::Job(JobResult::ResolvePromise(
                            JobResultValue::Register(info),
                        ))) => {
                            let registration = target.root().get_serviceworker_registration(cx, &info);
                            promise.resolve_native(cx, &*registration);
                        },
                        Ok(ServiceWorkerAlgorithmResult::Job(JobResult::RejectPromise(error))) => {
                            let error = match error {
                                JobError::TypeError => Error::Type(c"Service Worker update failed".to_owned()),
                                JobError::SecurityError => Error::Security(Some("The Service Worker update was blocked for security reasons".into())),
                            };
                            promise.reject_error(cx, error);
                        },
                        _ => promise.reject_error(cx, Error::Operation(Some("The Service Worker update did not complete".into()))),
                    }
                }));
            }
        }) else {
            promise.reject_error(
                cx,
                Error::Operation(Some("Could not schedule the Service Worker update".into())),
            );
            return;
        };

        let is_update = matches!(job_type, JobType::Update(_));
        let job = Job::create_job(
            job_type,
            self.scope.clone(),
            script_url,
            Some(callback),
            global.creation_url(),
            scope_things,
            self.scope.origin(),
        );
        let algorithm = if is_update {
            ServiceWorkerAlgorithm::Update(job)
        } else {
            ServiceWorkerAlgorithm::Unregister(job)
        };
        let scheduled = if let Some(worker) = global.downcast::<ServiceWorkerGlobalScope>() {
            worker.schedule_algorithm(algorithm)
        } else {
            global
                .script_to_constellation_chan()
                .send(ScriptToConstellationMessage::ServiceWorkerAlgorithm(
                    algorithm,
                ))
                .is_ok()
        };
        if !scheduled {
            promise.reject_error(
                cx,
                Error::Operation(Some("Could not schedule the Service Worker job".into())),
            );
        }
    }
}

pub(crate) fn longest_prefix_match(stored_scope: &ServoUrl, potential_match: &ServoUrl) -> bool {
    if stored_scope.origin() != potential_match.origin() {
        return false;
    }
    let scope_chars = stored_scope.path().chars();
    let matching_chars = potential_match.path().chars();
    if scope_chars.count() > matching_chars.count() {
        return false;
    }

    stored_scope
        .path()
        .chars()
        .zip(potential_match.path().chars())
        .all(|(scope, matched)| scope == matched)
}

impl ServiceWorkerRegistrationMethods<crate::DomTypeHolder> for ServiceWorkerRegistration {
    event_handler!(updatefound, GetOnupdatefound, SetOnupdatefound);

    /// <https://w3c.github.io/ServiceWorker/#service-worker-registration-installing-attribute>
    fn GetInstalling(&self) -> Option<DomRoot<ServiceWorker>> {
        self.installing.get()
    }

    /// <https://w3c.github.io/ServiceWorker/#dom-serviceworkerregistration-update>
    fn Update(&self, cx: &mut JSContext) -> RootedPromise {
        let global = self.global();
        let promise = Promise::new(cx, &global);
        let Some(newest) = self
            .installing
            .get()
            .or_else(|| self.waiting.get())
            .or_else(|| self.active.get())
        else {
            promise.reject_error(
                cx,
                Error::InvalidState(Some(
                    "The registration has no Service Worker to update".into(),
                )),
            );
            return promise;
        };
        if let Some(worker) = global.downcast::<ServiceWorkerGlobalScope>() &&
            worker.ServiceWorker(cx).State() == ServiceWorkerState::Installing
        {
            promise.reject_error(
                cx,
                Error::InvalidState(Some(
                    "An installing Service Worker cannot update its own registration".into(),
                )),
            );
            return promise;
        }
        let script_url = newest.get_script_url();
        let scope_things = global
            .is::<Window>()
            .then(|| Self::create_scope_things(&global, script_url.clone()));
        self.schedule_job(
            cx,
            &promise,
            JobType::Update(self.registration_id),
            script_url,
            scope_things,
        );
        promise
    }

    /// <https://w3c.github.io/ServiceWorker/#dom-serviceworkerregistration-unregister>
    fn Unregister(&self, cx: &mut JSContext) -> RootedPromise {
        let promise = Promise::new(cx, &self.global());
        self.schedule_job(cx, &promise, JobType::Unregister, self.scope.clone(), None);
        promise
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-registration-active-attribute>
    fn GetActive(&self) -> Option<DomRoot<ServiceWorker>> {
        self.active.get()
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-registration-waiting-attribute>
    fn GetWaiting(&self) -> Option<DomRoot<ServiceWorker>> {
        self.waiting.get()
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-registration-scope-attribute>
    fn Scope(&self) -> USVString {
        USVString(self.scope.as_str().to_owned())
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-registration-updateviacache>
    fn UpdateViaCache(&self) -> ServiceWorkerUpdateViaCache {
        self.update_via_cache.get()
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-registration-navigationpreload>
    fn NavigationPreload(&self, cx: &mut JSContext) -> DomRoot<NavigationPreloadManager> {
        self.navigation_preload
            .or_init(|| NavigationPreloadManager::new(cx, &self.global(), self))
    }

    /// <https://cookiestore.spec.whatwg.org/#dom-serviceworkerregistration-cookies>
    fn Cookies(&self, cx: &mut JSContext) -> DomRoot<CookieStoreManager> {
        // The cookies getter steps are to return this's associated
        // CookieStoreManager object.
        self.cookie_manager
            .or_init(|| CookieStoreManager::new(cx, &self.global(), self))
    }
}

pub(crate) fn service_worker_update_cache(
    mode: ServiceWorkerUpdateViaCache,
) -> ServiceWorkerUpdateCache {
    match mode {
        ServiceWorkerUpdateViaCache::Imports => ServiceWorkerUpdateCache::Imports,
        ServiceWorkerUpdateViaCache::All => ServiceWorkerUpdateCache::All,
        ServiceWorkerUpdateViaCache::None => ServiceWorkerUpdateCache::None,
    }
}
