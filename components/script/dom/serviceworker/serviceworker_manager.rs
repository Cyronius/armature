/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Coordinates registrations, running workers, and registration jobs for an origin.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use crossbeam_channel::{Sender, select, unbounded};
use fonts::FontContext;
use indexmap::IndexMap;
use net_traits::pub_domains::{Site, StoragePartition, TopLevelPartition};
use net_traits::request::RequestMode;
use net_traits::response::CacheState;
use net_traits::{
    NetworkError, ServiceWorkerController, ServiceWorkerFetchRequest, ServiceWorkerFetchResult,
};
use servo_base::generic_channel::{self, GenericCallback, GenericSender, RoutedReceiver};
use servo_base::id::{
    PipelineId, PipelineNamespace, ServiceWorkerId, ServiceWorkerRegistrationId, WorkerId,
};
use servo_config::pref;
use servo_constellation_traits::{
    DOMMessage, Job, JobError, JobResult, JobResultValue, JobType, SWManagerSenders, ScopeThings,
    ServiceWorkerAlgorithm, ServiceWorkerAlgorithmResult, ServiceWorkerClaimError,
    ServiceWorkerClientMessage, ServiceWorkerDescriptor, ServiceWorkerLifecycleUpdate,
    ServiceWorkerManagerFactory, ServiceWorkerManagerMsg, ServiceWorkerMsg,
    ServiceWorkerNavigation, ServiceWorkerRegistrationInfo, ServiceWorkerState,
    ServiceWorkerUpdateCache, ServiceWorkerWindowClient, WorkerScriptEvaluation,
};
use servo_url::{ImmutableOrigin, ServoUrl};
use storage_traits::client_storage::ClientStorageThreadHandle;
use storage_traits::service_worker::{
    StoredServiceWorker, StoredServiceWorkerRegistration, StoredServiceWorkerScript,
};
use uuid::Uuid;

use crate::dom::serviceworkerglobalscope::{
    ServiceWorkerControlMsg, ServiceWorkerGlobalScope, ServiceWorkerImports,
    ServiceWorkerScriptMsg, ServiceWorkerScripts,
};
use crate::dom::workerglobalscope::ImportedWorkerScript;
use crate::runtime::script_runtime::ThreadSafeJSContext;

enum Message {
    Fetch(Box<ServiceWorkerFetchRequest>),
    FromConstellation(Box<ServiceWorkerMsg>),
}

/// <https://w3c.github.io/ServiceWorker/#dfn-service-worker>
#[derive(Clone)]
pub(crate) struct ServiceWorker {
    /// A unique identifer.
    pub(crate) id: ServiceWorkerId,
    /// <https://w3c.github.io/ServiceWorker/#dfn-script-url>
    pub(crate) script_url: ServoUrl,
    /// A sender to the running service worker scope.
    pub(crate) sender: Sender<ServiceWorkerScriptMsg>,
    /// <https://w3c.github.io/ServiceWorker/#dfn-state>
    pub(crate) state: ServiceWorkerState,
}

impl ServiceWorker {
    fn new(
        script_url: ServoUrl,
        sender: Sender<ServiceWorkerScriptMsg>,
        id: ServiceWorkerId,
    ) -> ServiceWorker {
        ServiceWorker {
            id,
            script_url,
            sender,
            state: ServiceWorkerState::Parsed,
        }
    }

    /// Forward a DOM message to the running service worker scope.
    fn forward_dom_message(&self, msg: DOMMessage, client: ServiceWorkerWindowClient) -> bool {
        self.send_message(ServiceWorkerScriptMsg::ClientMessage(Box::new(msg), client))
    }

    /// Send a message to the running service worker scope.
    fn send_message(&self, msg: ServiceWorkerScriptMsg) -> bool {
        self.sender.send(msg).is_ok()
    }

    fn descriptor(&self) -> ServiceWorkerDescriptor {
        ServiceWorkerDescriptor {
            id: self.id,
            script_url: self.script_url.clone(),
            state: self.state,
        }
    }
}

struct WorkerRuntime {
    scope_things: ScopeThings,
    script_digest: Option<[u8; 32]>,
    imports: ServiceWorkerImports,
    scripts: ServiceWorkerScripts,
    control_sender: Sender<ServiceWorkerControlMsg>,
    join_handle: Option<JoinHandle<()>>,
    context: ThreadSafeJSContext,
    closing: Arc<AtomicBool>,
    skip_waiting: bool,
    pending_events: usize,
    restoring: bool,
    deferred_messages: Vec<(DOMMessage, ServiceWorkerWindowClient)>,
}

struct PendingRegistrationJob {
    primary: Job,
    equivalent_clients: Vec<GenericCallback<ServiceWorkerAlgorithmResult>>,
}

impl PendingRegistrationJob {
    fn new(job: Job) -> Self {
        Self {
            primary: job,
            equivalent_clients: Vec::new(),
        }
    }

    fn settle(&self, result: JobResult) {
        for client in self.primary.client.iter().chain(&self.equivalent_clients) {
            let _ = client.send(ServiceWorkerAlgorithmResult::Job(result.clone()));
        }
    }
}

impl Drop for WorkerRuntime {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::SeqCst);
        let _ = self.control_sender.send(ServiceWorkerControlMsg::Exit);
        self.context.request_interrupt_callback();
        if let Some(handle) = self.join_handle.take() &&
            handle.join().is_err()
        {
            warn!("Failed to join the service worker thread.");
        }
    }
}

/// <https://w3c.github.io/ServiceWorker/#service-worker-registration-concept>
struct ServiceWorkerRegistration {
    /// A unique identifer.
    id: ServiceWorkerRegistrationId,
    /// <https://w3c.github.io/ServiceWorker/#dfn-active-worker>
    active_worker: Option<ServiceWorker>,
    /// <https://w3c.github.io/ServiceWorker/#dfn-waiting-worker>
    waiting_worker: Option<ServiceWorker>,
    /// <https://w3c.github.io/ServiceWorker/#dfn-installing-worker>
    installing_worker: Option<ServiceWorker>,
    startup: Option<(ServiceWorker, PendingRegistrationJob)>,
    update_via_cache: ServiceWorkerUpdateCache,
    last_update_check: Option<Instant>,
    revision: u64,
    runtimes: HashMap<ServiceWorkerId, WorkerRuntime>,
    /// <https://w3c.github.io/ServiceWorker/#serviceworkercontainer-service-worker-client>
    /// The client of the container to which this registration belongs.
    client: Option<GenericCallback<ServiceWorkerAlgorithmResult>>,
    registering_pipeline: PipelineId,
}

impl ServiceWorkerRegistration {
    fn info(&self, scope_url: &ServoUrl) -> Option<ServiceWorkerRegistrationInfo> {
        self.get_newest_worker()?;
        Some(self.snapshot(scope_url))
    }

    fn snapshot(&self, scope_url: &ServoUrl) -> ServiceWorkerRegistrationInfo {
        ServiceWorkerRegistrationInfo {
            id: self.id,
            update_via_cache: self.update_via_cache,
            scope_url: scope_url.clone(),
            storage_key: scope_url.origin(),
            installing_worker: self
                .installing_worker
                .as_ref()
                .map(ServiceWorker::descriptor),
            waiting_worker: self.waiting_worker.as_ref().map(ServiceWorker::descriptor),
            active_worker: self.active_worker.as_ref().map(ServiceWorker::descriptor),
            revision: self.revision,
        }
    }

    fn stored_worker(&self, worker: &ServiceWorker) -> Option<StoredServiceWorker> {
        let runtime = self.runtimes.get(&worker.id)?;
        let digest = runtime.script_digest?;
        let mut resources: Vec<_> = runtime
            .scripts
            .lock()
            .iter()
            .map(|(url, script)| (url.clone(), script.clone()))
            .collect();
        resources.extend(
            runtime
                .imports
                .lock()
                .iter()
                .map(|(requested_url, script)| {
                    (
                        requested_url.clone(),
                        StoredServiceWorkerScript {
                            final_url: script.url.clone(),
                            headers: None,
                            bytes: script.bytes.clone(),
                            muted_errors: script.muted_errors,
                        },
                    )
                }),
        );
        Some(StoredServiceWorker {
            script_url: worker.script_url.clone(),
            script_type: runtime.scope_things.script_type,
            digest,
            resources,
        })
    }

    fn worker(&self, id: ServiceWorkerId) -> Option<&ServiceWorker> {
        [
            &self.active_worker,
            &self.waiting_worker,
            &self.installing_worker,
        ]
        .into_iter()
        .flatten()
        .chain(self.startup.as_ref().map(|(worker, _)| worker))
        .find(|worker| worker.id == id)
    }

    fn is_processing_job(&self) -> bool {
        self.startup.is_some() || self.installing_worker.is_some() || self.is_restoring()
    }

    fn is_restoring(&self) -> bool {
        self.runtimes.values().any(|runtime| runtime.restoring)
    }

    fn is_stale(&self) -> bool {
        self.last_update_check.is_some_and(|last| {
            pref!(dom_serviceworker_test_update_over_one_day) ||
                last.elapsed() > Duration::from_secs(24 * 60 * 60)
        })
    }

    pub(crate) fn new(
        client: Option<GenericCallback<ServiceWorkerAlgorithmResult>>,
        registering_pipeline: PipelineId,
    ) -> ServiceWorkerRegistration {
        ServiceWorkerRegistration {
            id: ServiceWorkerRegistrationId::new(),
            active_worker: None,
            waiting_worker: None,
            installing_worker: None,
            startup: None,
            update_via_cache: ServiceWorkerUpdateCache::Imports,
            last_update_check: None,
            revision: 0,
            runtimes: HashMap::new(),
            client,
            registering_pipeline,
        }
    }

    /// <https://w3c.github.io/ServiceWorker/#get-newest-worker>
    fn get_newest_worker(&self) -> Option<&ServiceWorker> {
        self.installing_worker
            .as_ref()
            .or(self.waiting_worker.as_ref())
            .or(self.active_worker.as_ref())
    }
}

/// A structure managing all registrations and workers for a given origin.
pub struct ServiceWorkerManager {
    /// <https://w3c.github.io/ServiceWorker/#dfn-scope-to-registration-map>
    registrations: IndexMap<ServoUrl, ServiceWorkerRegistration>,
    deferred_jobs: HashMap<ServoUrl, VecDeque<PendingRegistrationJob>>,
    waiting_fetches: HashMap<ServiceWorkerId, Vec<ServiceWorkerFetchRequest>>,
    controlled_clients: HashMap<PipelineId, ServiceWorkerId>,
    reserved_clients: HashMap<PipelineId, (ServiceWorkerNavigation, ServiceWorkerId)>,
    unregistered_workers: HashMap<ServiceWorkerId, (ServoUrl, ServiceWorkerRegistration)>,
    // own sender to send messages here
    own_sender: GenericSender<ServiceWorkerMsg>,
    /// Sender of messages to the constellation.
    constellation_sender: GenericSender<ServiceWorkerManagerMsg>,
    top_level_partition: TopLevelPartition,
    private: bool,
    registration_storage: Option<ClientStorageThreadHandle>,
    // receiver to receive messages from constellation
    own_port: RoutedReceiver<ServiceWorkerMsg>,
    // to receive resource messages
    resource_receiver: RoutedReceiver<ServiceWorkerFetchRequest>,
    /// A shared [`FontContext`] to use for all service workers spawned by this [`ServiceWorkerManager`].
    font_context: Arc<FontContext>,
}

impl ServiceWorkerManager {
    fn new(
        own_sender: GenericSender<ServiceWorkerMsg>,
        constellation_sender: GenericSender<ServiceWorkerManagerMsg>,
        from_constellation_receiver: RoutedReceiver<ServiceWorkerMsg>,
        resource_port: RoutedReceiver<ServiceWorkerFetchRequest>,
        font_context: Arc<FontContext>,
        top_level_partition: TopLevelPartition,
        private: bool,
        registration_storage: Option<ClientStorageThreadHandle>,
        restore_context: Option<ScopeThings>,
    ) -> ServiceWorkerManager {
        // Install a pipeline-namespace in the current thread.
        PipelineNamespace::auto_install();

        let registration_storage =
            registration_storage.filter(|_| !matches!(top_level_partition.site, Site::Opaque(_)));
        let mut manager = ServiceWorkerManager {
            registrations: IndexMap::new(),
            deferred_jobs: HashMap::new(),
            waiting_fetches: HashMap::new(),
            controlled_clients: HashMap::new(),
            reserved_clients: HashMap::new(),
            unregistered_workers: HashMap::new(),
            own_sender,
            constellation_sender,
            top_level_partition,
            private,
            registration_storage,
            own_port: from_constellation_receiver,
            resource_receiver: resource_port,
            font_context,
        };
        if let Some(context) = restore_context {
            manager.restore_registrations(context);
        }
        manager
    }

    fn restore_registrations(&mut self, context: ScopeThings) {
        let Some(storage) = &self.registration_storage else {
            return;
        };
        let partition = self.registration_partition(&context.script_url);
        let records = match storage
            .service_worker_registrations(partition)
            .recv()
            .map_err(|error| error.to_string())
            .and_then(|result| result)
        {
            Ok(records) => records,
            Err(error) => {
                warn!("Failed to load Service Worker registrations: {error}");
                return;
            },
        };
        for record in records {
            let scope = record.scope_url;
            let mut registration = ServiceWorkerRegistration::new(None, context.init.pipeline_id);
            registration.update_via_cache = record.update_via_cache;
            registration.last_update_check = record
                .last_update_check
                .and_then(|timestamp| timestamp.elapsed().ok())
                .and_then(|age| Instant::now().checked_sub(age));

            let workers = [
                (record.active, ServiceWorkerState::Activated),
                (record.waiting, ServiceWorkerState::Installed),
            ]
            .map(|(stored, state)| {
                stored.map(|stored| {
                    let descriptor = ServiceWorkerDescriptor {
                        id: ServiceWorkerId::new(),
                        script_url: stored.script_url.clone(),
                        state,
                    };
                    (stored, descriptor)
                })
            });
            let mut info = registration.snapshot(&scope);
            info.active_worker = workers[0]
                .as_ref()
                .map(|(_, descriptor)| descriptor.clone());
            info.waiting_worker = workers[1]
                .as_ref()
                .map(|(_, descriptor)| descriptor.clone());
            for (stored, descriptor) in workers.into_iter().flatten() {
                let mut scope_things = context.clone();
                scope_things.script_url = descriptor.script_url.clone();
                scope_things.script_type = stored.script_type;
                let id = WorkerId(Uuid::new_v4());
                scope_things.init.worker_id = id;
                #[cfg(feature = "devtools")]
                {
                    scope_things.worker_id = id;
                }
                if let Some((mut worker, runtime)) = update_serviceworker(
                    self.own_sender.clone(),
                    info.clone(),
                    scope_things,
                    descriptor.id,
                    None,
                    registration.update_via_cache,
                    false,
                    self.font_context.clone(),
                    Some(stored),
                ) {
                    worker.state = descriptor.state;
                    registration.runtimes.insert(worker.id, runtime);
                    if worker.state == ServiceWorkerState::Activated {
                        registration.active_worker = Some(worker);
                    } else {
                        registration.waiting_worker = Some(worker);
                    }
                }
            }
            if !registration.runtimes.is_empty() {
                self.registrations.insert(scope, registration);
            }
        }
    }

    fn registration_partition(&self, scope: &ServoUrl) -> StoragePartition {
        StoragePartition {
            origin: scope.origin(),
            top_level_partition: self.top_level_partition.clone(),
        }
    }

    fn persist_registration(&self, scope: &ServoUrl) {
        let Some(storage) = &self.registration_storage else {
            return;
        };
        let Some(registration) = self.registrations.get(scope) else {
            return;
        };
        // Keep the previous durable state until the activate event has finished.
        if registration
            .active_worker
            .as_ref()
            .is_some_and(|worker| worker.state == ServiceWorkerState::Activating)
        {
            return;
        }
        let active = registration
            .active_worker
            .as_ref()
            .and_then(|worker| registration.stored_worker(worker));
        let waiting = registration
            .waiting_worker
            .as_ref()
            .and_then(|worker| registration.stored_worker(worker));
        if active.is_none() && waiting.is_none() {
            return;
        }
        let record = StoredServiceWorkerRegistration {
            scope_url: scope.clone(),
            update_via_cache: registration.update_via_cache,
            last_update_check: registration
                .last_update_check
                .and_then(|time| SystemTime::now().checked_sub(time.elapsed())),
            active,
            waiting,
        };
        if let Err(error) = storage
            .store_service_worker_registration(self.registration_partition(scope), record)
            .recv()
            .map_err(|error| error.to_string())
            .and_then(|result| result)
        {
            warn!("Failed to save Service Worker registration: {error}");
        }
    }

    fn claim_clients(
        &self,
        scope: ServoUrl,
        worker: ServiceWorkerId,
        reply: GenericCallback<Result<(), ServiceWorkerClaimError>>,
    ) {
        let Some(active) = self
            .registration_for_worker(&scope, worker)
            .and_then(|registration| registration.active_worker.as_ref())
            .filter(|active| active.id == worker)
        else {
            let _ = reply.send(Err(ServiceWorkerClaimError::Inactive));
            return;
        };
        if !self.registrations.contains_key(&scope) ||
            self.unregistered_workers.contains_key(&worker)
        {
            let _ = reply.send(Ok(()));
            return;
        }

        // A client belongs to the longest matching registration, including one
        // that is still installing. Only scopes beneath ours can override the match.
        let longer_scopes = self
            .registrations
            .keys()
            .filter(|candidate| {
                **candidate != scope && candidate.as_str().starts_with(scope.as_str())
            })
            .cloned()
            .collect();
        let controller = ServiceWorkerController {
            worker_id: worker,
            script_url: active.script_url.clone(),
            scope_url: scope,
            top_level_partition: self.top_level_partition.clone(),
        };
        if self
            .constellation_sender
            .send(ServiceWorkerManagerMsg::ClaimClients {
                controller,
                state: active.state,
                longer_scopes,
                private: self.private,
                reply: reply.clone(),
            })
            .is_err()
        {
            let _ = reply.send(Err(ServiceWorkerClaimError::Operation));
        }
    }

    /// <https://w3c.github.io/ServiceWorker/#match-service-worker-registration>
    fn matching_registration(
        &self,
        storage_key: &ImmutableOrigin,
        client_url: &ServoUrl,
    ) -> Option<(&ServoUrl, &ServiceWorkerRegistration)> {
        self.registrations
            .iter()
            .filter(|(scope, _)| {
                &scope.origin() == storage_key && client_url.as_str().starts_with(scope.as_str())
            })
            .max_by_key(|(scope, _)| scope.as_str().len())
    }

    fn handle_message(&mut self) {
        while let Ok(message) = self.receive_message() {
            let should_continue = match message {
                Message::FromConstellation(msg) => self.handle_message_from_constellation(*msg),
                Message::Fetch(request) => {
                    self.handle_fetch(*request);
                    true
                },
            };
            if !should_continue {
                for registration in self.registrations.drain(..) {
                    // Signal shut-down, and join on the thread.
                    drop(registration);
                }
                break;
            }
        }
    }

    fn handle_fetch(&mut self, mut fetch: ServiceWorkerFetchRequest) {
        let navigation = fetch.request.mode == RequestMode::Navigate;
        let matched = if navigation {
            let mut url = fetch.request.current_url();
            url.set_fragment(None);
            self.matching_registration(&url.origin(), &url)
                .and_then(|(scope, registration)| {
                    let worker = registration
                        .waiting_worker
                        .as_ref()
                        .filter(|_| registration.is_restoring())
                        .or(registration.active_worker.as_ref())?;
                    Some((scope, worker))
                })
        } else {
            fetch.request.pipeline_id.and_then(|pipeline_id| {
                let id = self.controlled_clients.get(&pipeline_id).or_else(|| {
                    self.reserved_clients
                        .get(&pipeline_id)
                        .map(|(_, worker)| worker)
                })?;
                if let Some((scope, registration)) = self.unregistered_workers.get(id) {
                    return registration.worker(*id).map(|worker| (scope, worker));
                }
                self.registrations.iter().find_map(|(scope, registration)| {
                    registration.worker(*id).map(|worker| (scope, worker))
                })
            })
        };
        let Some((scope, worker)) = matched else {
            let _ = fetch.response_chan.send(ServiceWorkerFetchResult {
                controller: None,
                response: Ok(None),
            });
            return;
        };
        if worker.state == ServiceWorkerState::Activating ||
            self.registrations
                .get(scope)
                .is_some_and(ServiceWorkerRegistration::is_restoring)
        {
            self.waiting_fetches
                .entry(worker.id)
                .or_default()
                .push(fetch);
            return;
        }
        let scope = scope.clone();
        let worker = worker.clone();
        let controller = (navigation && worker.state == ServiceWorkerState::Activated).then(|| {
            ServiceWorkerController {
                worker_id: worker.id,
                script_url: worker.script_url.clone(),
                scope_url: scope.clone(),
                top_level_partition: self.top_level_partition.clone(),
            }
        });
        let reserved_navigation =
            controller
                .as_ref()
                .zip(fetch.request.pipeline_id)
                .map(|(controller, pipeline_id)| {
                    let navigation = ServiceWorkerNavigation {
                        pipeline_id,
                        request: fetch.request.id,
                        redirect_count: fetch.request.redirect_count,
                    };
                    self.reserve_navigation(navigation, controller);
                    navigation
                });
        if let Some(registration) = self.registrations.get(&scope) &&
            registration.worker(worker.id).is_some() &&
            (navigation || registration.is_stale())
        {
            let scope = scope.clone();
            let registration_id = registration.id;
            let sender = self.own_sender.clone();
            let response_chan = fetch.response_chan.clone();
            if let Ok(callback) =
                GenericCallback::new(move |result: Result<ServiceWorkerFetchResult, _>| {
                    let result = result.unwrap_or(ServiceWorkerFetchResult {
                        controller: None,
                        response: Err(NetworkError::ConnectionFailure),
                    });
                    let failed = result.response.is_err();
                    let delivered = response_chan.send(result).is_ok();
                    if let Some(navigation) = reserved_navigation.filter(|_| failed || !delivered) {
                        let _ =
                            sender.send(ServiceWorkerMsg::ReleaseNavigationController(navigation));
                    }
                    let _ = sender.send(ServiceWorkerMsg::SoftUpdate {
                        scope: scope.clone(),
                        registration_id,
                    });
                })
            {
                fetch.response_chan = callback;
            }
        }
        let fallback = fetch.response_chan.clone();
        let worker_id = worker.id;
        if worker.state == ServiceWorkerState::Activated &&
            !fetch
                .request
                .body
                .as_ref()
                .is_some_and(|body| body.in_memory_bytes().is_none() && !body.source_is_null())
        {
            if worker.send_message(ServiceWorkerScriptMsg::Fetch(
                Box::new(fetch),
                controller.clone(),
            )) {
                if let Some(runtime) = self.runtime_mut(&scope, worker_id) {
                    runtime.pending_events += 1;
                }
                return;
            }
        }
        let _ = fallback.send(ServiceWorkerFetchResult {
            controller,
            response: Ok(None),
        });
    }

    fn receive_message(&mut self) -> generic_channel::ReceiveResult<Message> {
        select! {
            recv(self.own_port) -> result_msg => generic_channel::to_receive_result::<ServiceWorkerMsg>(result_msg).map(|msg| Message::FromConstellation(Box::new(msg))),
            recv(self.resource_receiver) -> result_msg => generic_channel::to_receive_result::<ServiceWorkerFetchRequest>(result_msg).map(|request| Message::Fetch(Box::new(request))),
        }
    }

    fn registration_for_worker(
        &self,
        scope: &ServoUrl,
        id: ServiceWorkerId,
    ) -> Option<&ServiceWorkerRegistration> {
        self.registrations
            .get(scope)
            .filter(|registration| registration.worker(id).is_some())
            .or_else(|| {
                self.unregistered_workers
                    .get(&id)
                    .filter(|(worker_scope, _)| worker_scope == scope)
                    .map(|(_, registration)| registration)
            })
    }

    fn remove_controlled_client(&mut self, pipeline_id: PipelineId) {
        let Some(id) = self.controlled_clients.remove(&pipeline_id) else {
            return;
        };
        self.client_removed(id);
    }

    fn reserve_navigation(
        &mut self,
        navigation: ServiceWorkerNavigation,
        controller: &ServiceWorkerController,
    ) {
        let previous = self
            .reserved_clients
            .insert(navigation.pipeline_id, (navigation, controller.worker_id));
        if let Some((_, previous)) = previous.filter(|(_, id)| *id != controller.worker_id) {
            self.client_removed(previous);
        }
        if self
            .constellation_sender
            .send(ServiceWorkerManagerMsg::ReserveNavigationController {
                navigation,
                controller: controller.clone(),
                private: self.private,
            })
            .is_err()
        {
            self.release_navigation(navigation);
        }
    }

    fn release_navigation(&mut self, navigation: ServiceWorkerNavigation) {
        if let Some((current, id)) = self.reserved_clients.get(&navigation.pipeline_id).copied() &&
            current == navigation
        {
            self.reserved_clients.remove(&navigation.pipeline_id);
            self.client_removed(id);
        }
    }

    fn worker_has_clients(&self, id: ServiceWorkerId) -> bool {
        self.controlled_clients.values().any(|worker| *worker == id) ||
            self.reserved_clients
                .values()
                .any(|(_, worker)| *worker == id)
    }

    fn client_removed(&mut self, id: ServiceWorkerId) {
        if self.worker_has_clients(id) {
            return;
        }
        if self.unregistered_workers.contains_key(&id) {
            self.try_clear_unregistered(id);
        } else if let Some(scope) = self.registrations.iter().find_map(|(scope, registration)| {
            registration
                .active_worker
                .as_ref()
                .is_some_and(|worker| worker.id == id)
                .then(|| scope.clone())
        }) {
            self.try_activate(&scope, None);
        }
    }

    fn try_clear_unregistered(&mut self, id: ServiceWorkerId) {
        if self.worker_has_clients(id) {
            return;
        }
        if self
            .unregistered_workers
            .get(&id)
            .is_some_and(|(_, registration)| {
                registration
                    .active_worker
                    .as_ref()
                    .is_none_or(|worker| worker.state != ServiceWorkerState::Activating) &&
                    registration
                        .runtimes
                        .values()
                        .all(|runtime| runtime.pending_events == 0)
            })
        {
            let (scope, registration) = self.unregistered_workers.remove(&id).unwrap();
            self.clear_registration(&scope, registration);
        }
    }

    fn clear_registration(&self, scope: &ServoUrl, mut registration: ServiceWorkerRegistration) {
        let workers = [
            registration.installing_worker.take(),
            registration.waiting_worker.take(),
            registration.active_worker.take(),
        ];
        for mut worker in workers.into_iter().flatten() {
            worker.state = ServiceWorkerState::Redundant;
            registration.revision += 1;
            self.send_lifecycle(&registration, scope, &worker);
        }
    }

    fn runtime_mut(&mut self, scope: &ServoUrl, id: ServiceWorkerId) -> Option<&mut WorkerRuntime> {
        self.registrations
            .get_mut(scope)
            .and_then(|reg| reg.runtimes.get_mut(&id))
            .or_else(|| {
                self.unregistered_workers
                    .values_mut()
                    .find_map(|(_, registration)| registration.runtimes.get_mut(&id))
            })
    }

    fn handle_message_from_constellation(&mut self, msg: ServiceWorkerMsg) -> bool {
        match msg {
            ServiceWorkerMsg::ScriptEvaluated {
                scope,
                worker_id,
                result,
                checked_network,
            } => {
                self.handle_script_evaluated(&scope, worker_id, result, checked_network);
            },
            ServiceWorkerMsg::SoftUpdate {
                scope,
                registration_id,
            } => {
                self.soft_update(scope, registration_id);
            },
            ServiceWorkerMsg::InstallFinished {
                scope,
                worker_id,
                succeeded,
            } => {
                self.finish_install(&scope, worker_id, succeeded);
            },
            ServiceWorkerMsg::ActivateFinished { scope, worker_id } => {
                self.finish_activate(&scope, worker_id);
            },
            ServiceWorkerMsg::SkipWaiting {
                scope,
                worker_id,
                request,
            } => {
                if let Some(runtime) = self.runtime_mut(&scope, worker_id) {
                    runtime.skip_waiting = true;
                }
                if !self.try_activate(&scope, Some((worker_id, request))) &&
                    let Some(worker) = self
                        .registration_for_worker(&scope, worker_id)
                        .and_then(|reg| reg.worker(worker_id))
                {
                    worker.send_message(ServiceWorkerScriptMsg::ResolveSkipWaiting(request));
                }
            },
            ServiceWorkerMsg::EventFinished { scope, worker_id } => {
                if let Some(runtime) = self.runtime_mut(&scope, worker_id) {
                    debug_assert!(runtime.pending_events > 0);
                    runtime.pending_events = runtime.pending_events.saturating_sub(1);
                }
                if let Some(id) =
                    self.unregistered_workers
                        .iter()
                        .find_map(|(id, (_, registration))| {
                            registration
                                .runtimes
                                .contains_key(&worker_id)
                                .then_some(*id)
                        })
                {
                    self.try_clear_unregistered(id);
                } else {
                    self.try_activate(&scope, None);
                }
            },
            ServiceWorkerMsg::Timeout(_scope) => {
                // TODO: https://w3c.github.io/ServiceWorker/#terminate-service-worker
            },
            ServiceWorkerMsg::ClientControlled {
                pipeline_id,
                controller,
            } => {
                if self
                    .registration_for_worker(&controller.scope_url, controller.worker_id)
                    .is_some() &&
                    self.controlled_clients.get(&pipeline_id) != Some(&controller.worker_id)
                {
                    self.remove_controlled_client(pipeline_id);
                    self.controlled_clients
                        .insert(pipeline_id, controller.worker_id);
                }
            },
            ServiceWorkerMsg::ClientClosed(pipeline_id) => {
                self.remove_controlled_client(pipeline_id);
            },
            ServiceWorkerMsg::ReleaseNavigationController(navigation) => {
                self.release_navigation(navigation);
            },
            ServiceWorkerMsg::ForwardDOMMessage(msg, client, scope, id) => {
                if let Some(runtime) = self.runtime_mut(&scope, id) &&
                    runtime.restoring
                {
                    runtime.deferred_messages.push((msg, client));
                    return true;
                }
                if let Some(worker) = self
                    .registration_for_worker(&scope, id)
                    .and_then(|registration| registration.worker(id)) &&
                    worker.forward_dom_message(msg, client) &&
                    let Some(runtime) = self.runtime_mut(&scope, id)
                {
                    runtime.pending_events += 1;
                }
            },
            ServiceWorkerMsg::QueryWindowClients {
                scope,
                worker,
                include_uncontrolled,
                reply,
            } => {
                if self.registration_for_worker(&scope, worker).is_none() {
                    let _ = reply.send(Vec::new());
                } else if self
                    .constellation_sender
                    .send(ServiceWorkerManagerMsg::QueryWindowClients {
                        partition: StoragePartition {
                            origin: scope.origin(),
                            top_level_partition: self.top_level_partition.clone(),
                        },
                        private: self.private,
                        controller: (!include_uncontrolled).then_some(worker),
                        reply: reply.clone(),
                    })
                    .is_err()
                {
                    let _ = reply.send(Vec::new());
                }
            },
            ServiceWorkerMsg::ClaimClients {
                scope,
                worker,
                reply,
            } => {
                self.claim_clients(scope, worker, reply);
            },
            ServiceWorkerMsg::ClaimClientsApplied {
                controller,
                state,
                clients,
                reply,
            } => {
                // The activation event can finish while the constellation selects clients.
                let state = self
                    .registration_for_worker(&controller.scope_url, controller.worker_id)
                    .and_then(|registration| registration.worker(controller.worker_id))
                    .map_or(state, |worker| worker.state);
                if self
                    .constellation_sender
                    .send(ServiceWorkerManagerMsg::NotifyClaimedClients {
                        controller,
                        state,
                        clients,
                        reply: reply.clone(),
                    })
                    .is_err()
                {
                    let _ = reply.send(Err(ServiceWorkerClaimError::Operation));
                }
            },
            ServiceWorkerMsg::ForwardWorkerMessage {
                data,
                url,
                source,
                origin,
                target,
            } => {
                let Some(registration) = self.registration_for_worker(&url, source) else {
                    return true;
                };
                let Some(worker) = registration.worker(source) else {
                    return true;
                };
                let _ =
                    self.constellation_sender
                        .send(ServiceWorkerManagerMsg::PostClientMessage {
                            pipeline_id: target,
                            top_level_partition: self.top_level_partition.clone(),
                            private: self.private,
                            message: Box::new(ServiceWorkerClientMessage {
                                data,
                                source,
                                scope_url: url,
                                script_url: worker.script_url.clone(),
                                origin,
                                state: worker.state,
                            }),
                        });
            },
            ServiceWorkerMsg::HandleAlgorithm(algorithm) => match algorithm {
                ServiceWorkerAlgorithm::StartRegister(job) |
                ServiceWorkerAlgorithm::Update(job) |
                ServiceWorkerAlgorithm::Unregister(job) => {
                    self.schedule_job(PendingRegistrationJob::new(job));
                },
                ServiceWorkerAlgorithm::MatchServiceWorkerRegistration {
                    storage_key,
                    client_url,
                    result_handler,
                } => {
                    self.handle_match_registration(storage_key, client_url, result_handler);
                },
                ServiceWorkerAlgorithm::GetRegistrations {
                    storage_key,
                    result_handler,
                } => {
                    let registrations = self
                        .registrations
                        .iter()
                        .filter(|(scope, _)| scope.origin() == storage_key)
                        .filter_map(|(scope, registration)| registration.info(scope))
                        .collect();
                    if result_handler.send(registrations).is_err() {
                        warn!("Failed to send ServiceWorker registrations to script.");
                    }
                },
            },
            ServiceWorkerMsg::Exit => return false,
            ServiceWorkerMsg::SetNetworkOnlineState(online) => {
                for registration in self.registrations.values() {
                    for worker in [
                        &registration.active_worker,
                        &registration.waiting_worker,
                        &registration.installing_worker,
                    ] {
                        let Some(worker) = worker else { continue };
                        worker.send_message(ServiceWorkerScriptMsg::SetNetworkOnlineState(online));
                    }
                }
            },
        }
        true
    }

    fn schedule_job(&mut self, mut job: PendingRegistrationJob) {
        let scope = &job.primary.scope_url;
        if let Some(registration) = self.registrations.get_mut(scope) &&
            registration.is_processing_job()
        {
            let queue = self.deferred_jobs.entry(scope.clone()).or_default();
            if matches!(job.primary.job_type, JobType::Update(_)) &&
                let Some(previous) = queue
                    .back_mut()
                    .or_else(|| registration.startup.as_mut().map(|(_, pending)| pending)) &&
                previous.primary == job.primary
            {
                previous.equivalent_clients.extend(job.primary.client);
                previous
                    .equivalent_clients
                    .append(&mut job.equivalent_clients);
            } else {
                queue.push_back(job);
            }
        } else if job.primary.job_type == JobType::Unregister {
            self.handle_unregister_job(job.primary);
        } else {
            self.handle_register_job(job);
        }
    }

    fn resume_jobs(&mut self, scope: &ServoUrl) {
        while !self
            .registrations
            .get(scope)
            .is_some_and(ServiceWorkerRegistration::is_processing_job)
        {
            let Some(job) = self
                .deferred_jobs
                .get_mut(scope)
                .and_then(VecDeque::pop_front)
            else {
                self.deferred_jobs.remove(scope);
                break;
            };
            self.schedule_job(job);
        }
    }

    /// <https://w3c.github.io/ServiceWorker/#soft-update>
    fn soft_update(&mut self, scope: ServoUrl, registration_id: ServiceWorkerRegistrationId) {
        let Some(worker) = self
            .registrations
            .get(&scope)
            .filter(|registration| registration.id == registration_id)
            .and_then(ServiceWorkerRegistration::get_newest_worker)
        else {
            return;
        };
        let job = Job::create_job(
            JobType::Update(registration_id),
            scope.clone(),
            worker.script_url.clone(),
            None,
            scope.clone(),
            None,
            scope.origin(),
        );
        self.schedule_job(PendingRegistrationJob::new(job));
    }

    /// <https://w3c.github.io/ServiceWorker/#unregister>
    fn handle_unregister_job(&mut self, job: Job) {
        let scope = &job.scope_url;
        if self.registrations.contains_key(scope) &&
            let Some(storage) = &self.registration_storage &&
            let Err(error) = storage
                .delete_service_worker_registration(
                    self.registration_partition(scope),
                    scope.clone(),
                )
                .recv()
                .map_err(|error| error.to_string())
                .and_then(|result| result)
        {
            warn!("Failed to delete Service Worker registration: {error}");
            PendingRegistrationJob::new(job).settle(JobResult::RejectPromise(JobError::TypeError));
            return;
        }
        let registration = self.registrations.shift_remove(scope);
        if let Some(client) = job.client {
            let _ = client.send(ServiceWorkerAlgorithmResult::Job(
                JobResult::ResolvePromise(JobResultValue::Unregister(registration.is_some())),
            ));
        }
        if let Some(registration) = registration {
            if let Some(id) = registration.active_worker.as_ref().map(|worker| worker.id) {
                self.unregistered_workers
                    .insert(id, (scope.clone(), registration));
                self.try_clear_unregistered(id);
            } else {
                self.clear_registration(scope, registration);
            }
        }
    }

    /// <https://w3c.github.io/ServiceWorker/#match-service-worker-registration>
    fn handle_match_registration(
        &self,
        storage_key: ImmutableOrigin,
        client_url: ServoUrl,
        result_handler: GenericCallback<ServiceWorkerAlgorithmResult>,
    ) {
        let info = self
            .matching_registration(&storage_key, &client_url)
            .and_then(|(scope, registration)| registration.info(scope));
        if result_handler
            .send(ServiceWorkerAlgorithmResult::MatchServiceWorkerRegistration(info))
            .is_err()
        {
            warn!("Failed to send match registration result to script.");
        }
    }

    /// <https://w3c.github.io/ServiceWorker/#register-algorithm>
    fn handle_register_job(&mut self, pending: PendingRegistrationJob) {
        let job = &pending.primary;
        // Step 1: If the result of running potentially trustworthy origin with the origin of job’s script url as the argument is Not Trusted, then:
        if !job.script_url.origin().is_potentially_trustworthy() {
            pending.settle(JobResult::RejectPromise(JobError::SecurityError));
            return;
        }

        // Step 2: If job’s script url’s origin and job’s referrer’s origin are not same origin, then:
        // Step 3: If job’s scope url’s origin and job’s referrer’s origin are not same origin, then:
        // Note: both steps done in one conditional.
        if job.script_url.origin() != job.referrer.origin() ||
            job.scope_url.origin() != job.referrer.origin()
        {
            pending.settle(JobResult::RejectPromise(JobError::SecurityError));
            return;
        }

        let existing = self.registrations.get(&job.scope_url);
        let newest = existing.and_then(ServiceWorkerRegistration::get_newest_worker);
        let requested_type = if matches!(job.job_type, JobType::Register(_)) {
            job.scope_things.as_ref().map(|scope| scope.script_type)
        } else {
            None
        };
        let matching_worker = newest.filter(|worker| {
            worker.script_url == job.script_url &&
                requested_type.is_none_or(|requested| {
                    existing.is_some_and(|registration| {
                        registration.runtimes[&worker.id].scope_things.script_type == requested
                    })
                })
        });
        let update_via_cache = match job.job_type {
            JobType::Update(id) => {
                let Some((registration, _)) = existing
                    .filter(|registration| registration.id == id)
                    .zip(matching_worker)
                else {
                    pending.settle(JobResult::RejectPromise(JobError::TypeError));
                    return;
                };
                registration.update_via_cache
            },
            JobType::Register(mode) => mode,
            JobType::Unregister => unreachable!(),
        };
        if matches!(job.job_type, JobType::Register(_)) &&
            let Some(registration) = existing &&
            matching_worker.is_some() &&
            registration.update_via_cache == update_via_cache
        {
            let info = registration.snapshot(&job.scope_url);
            pending.settle(JobResult::ResolvePromise(JobResultValue::Register(info)));
            return;
        }

        let previous_runtime = existing
            .zip(matching_worker)
            .and_then(|(registration, worker)| registration.runtimes.get(&worker.id));
        let scope_things = job.scope_things.clone().or_else(|| {
            let mut scope_things = previous_runtime?.scope_things.clone();
            scope_things.worker_load_origin.referrer_url = Some(job.referrer.clone());
            let worker_id = WorkerId(Uuid::new_v4());
            scope_things.init.worker_id = worker_id;
            #[cfg(feature = "devtools")]
            {
                scope_things.worker_id = worker_id;
            }
            Some(scope_things)
        });
        let Some(mut scope_things) = scope_things else {
            pending.settle(JobResult::RejectPromise(JobError::TypeError));
            return;
        };
        if let Some(runtime) = previous_runtime {
            scope_things.script_type = runtime.scope_things.script_type;
        }
        let previous_scripts = previous_runtime.and_then(|runtime| {
            runtime
                .script_digest
                .map(|digest| (digest, runtime.imports.clone()))
        });
        let bypass_cache = existing.is_some_and(ServiceWorkerRegistration::is_stale);
        let registering_pipeline = scope_things.worker_load_origin.pipeline_id;
        let scope = job.scope_url.clone();
        let info = self
            .registrations
            .entry(scope.clone())
            .or_insert_with(|| {
                let client = job
                    .client
                    .clone()
                    .expect("only register creates a registration");
                let mut registration =
                    ServiceWorkerRegistration::new(Some(client), registering_pipeline);
                registration.update_via_cache = update_via_cache;
                registration
            })
            .snapshot(&scope);
        let Some((worker, runtime)) = update_serviceworker(
            self.own_sender.clone(),
            info,
            scope_things,
            ServiceWorkerId::new(),
            previous_scripts,
            update_via_cache,
            bypass_cache,
            self.font_context.clone(),
            None,
        ) else {
            pending.settle(JobResult::RejectPromise(JobError::TypeError));
            if self.registrations[&scope].get_newest_worker().is_none() {
                self.registrations.shift_remove(&scope);
            }
            return;
        };

        let registration = self.registrations.get_mut(&scope).unwrap();
        registration.runtimes.insert(worker.id, runtime);
        registration.startup = Some((worker, pending));
    }

    fn handle_script_evaluated(
        &mut self,
        scope: &ServoUrl,
        id: ServiceWorkerId,
        result: Result<WorkerScriptEvaluation, JobError>,
        checked_network: bool,
    ) {
        if self
            .runtime_mut(scope, id)
            .is_some_and(|runtime| runtime.restoring)
        {
            self.finish_restoring_worker(scope, id, result);
            return;
        }
        let Some(registration) = self.registrations.get_mut(scope) else {
            return;
        };
        if !registration
            .startup
            .as_ref()
            .is_some_and(|(worker, _)| worker.id == id)
        {
            return;
        }
        let (mut worker, pending) = registration.startup.take().unwrap();
        if checked_network {
            registration.last_update_check = Some(Instant::now());
        }
        let mut mode_changed = false;
        if result.is_ok() &&
            let JobType::Register(mode) = pending.primary.job_type &&
            registration.update_via_cache != mode
        {
            registration.update_via_cache = mode;
            registration.revision += 1;
            mode_changed = true;
        }
        let script_digest = match result {
            Ok(WorkerScriptEvaluation::Evaluated(digest)) => digest,
            result => {
                let result = match result {
                    Ok(WorkerScriptEvaluation::Unchanged) => JobResult::ResolvePromise(
                        JobResultValue::Register(registration.snapshot(scope)),
                    ),
                    Err(error) => JobResult::RejectPromise(error),
                    Ok(WorkerScriptEvaluation::Evaluated(_)) => unreachable!(),
                };
                pending.settle(result);
                registration.runtimes.remove(&id);
                let newest = registration.get_newest_worker().cloned();
                if newest.is_none() {
                    self.registrations.shift_remove(scope);
                } else if mode_changed && let Some(worker) = newest {
                    self.persist_registration(scope);
                    self.publish_lifecycle(scope, &worker);
                } else if checked_network {
                    self.persist_registration(scope);
                }
                self.resume_jobs(scope);
                return;
            },
        };

        worker.state = ServiceWorkerState::Installing;
        registration.runtimes.get_mut(&id).unwrap().script_digest = Some(script_digest);
        if let Some((scope_things, client)) = pending
            .primary
            .scope_things
            .as_ref()
            .zip(pending.primary.client.as_ref())
        {
            registration.client = Some(client.clone());
            registration.registering_pipeline = scope_things.worker_load_origin.pipeline_id;
        }
        registration.installing_worker = Some(worker.clone());
        registration.revision += 1;
        let info = registration.snapshot(scope);
        pending.settle(JobResult::ResolvePromise(JobResultValue::Register(info)));
        self.publish_lifecycle(scope, &worker);
        if !worker.send_message(ServiceWorkerScriptMsg::Install) {
            self.finish_install(scope, id, false);
        }
    }

    fn finish_restoring_worker(
        &mut self,
        scope: &ServoUrl,
        id: ServiceWorkerId,
        result: Result<WorkerScriptEvaluation, JobError>,
    ) {
        let mut queued_fetches = self.waiting_fetches.remove(&id).unwrap_or_default();
        let registration = self.registrations.get_mut(scope).unwrap();
        let runtime = registration.runtimes.get_mut(&id).unwrap();
        let succeeded = matches!(result, Ok(WorkerScriptEvaluation::Evaluated(digest))
            if Some(digest) == runtime.script_digest);
        runtime.restoring = false;
        let messages = std::mem::take(&mut runtime.deferred_messages);
        if !succeeded {
            if registration
                .active_worker
                .as_ref()
                .is_some_and(|worker| worker.id == id)
            {
                registration.active_worker = None;
            }
            if registration
                .waiting_worker
                .as_ref()
                .is_some_and(|worker| worker.id == id)
            {
                registration.waiting_worker = None;
            }
            registration.runtimes.remove(&id);
        }
        let restoring = registration.is_restoring();
        if !restoring {
            for worker in registration.runtimes.keys() {
                queued_fetches.extend(self.waiting_fetches.remove(worker).unwrap_or_default());
            }
        }
        if registration.runtimes.is_empty() {
            self.registrations.shift_remove(scope);
        }
        if succeeded {
            for (message, client) in messages {
                self.handle_message_from_constellation(ServiceWorkerMsg::ForwardDOMMessage(
                    message,
                    client,
                    scope.clone(),
                    id,
                ));
            }
        }
        if !restoring {
            self.try_activate(scope, None);
            self.resume_jobs(scope);
        }
        for fetch in queued_fetches {
            self.handle_fetch(fetch);
        }
    }

    fn finish_install(&mut self, scope: &ServoUrl, id: ServiceWorkerId, succeeded: bool) {
        let Some(registration) = self.registrations.get_mut(scope) else {
            return;
        };
        if !registration
            .installing_worker
            .as_ref()
            .is_some_and(|worker| worker.id == id)
        {
            return;
        }
        let mut worker = registration.installing_worker.take().unwrap();
        worker.state = if succeeded {
            ServiceWorkerState::Installed
        } else {
            ServiceWorkerState::Redundant
        };
        let replaced = succeeded
            .then(|| registration.waiting_worker.replace(worker.clone()))
            .flatten();
        registration.revision += 1;
        if succeeded {
            self.persist_registration(scope);
        }
        self.publish_lifecycle(scope, &worker);

        if !succeeded {
            let registration = self.registrations.get_mut(scope).unwrap();
            registration.runtimes.remove(&id);
            if registration.get_newest_worker().is_none() {
                self.registrations.shift_remove(scope);
            }
            self.resume_jobs(scope);
            return;
        }
        if let Some(replaced) = replaced {
            self.retire_worker(scope, replaced);
        }
        self.try_activate(scope, None);
        self.resume_jobs(scope);
    }

    fn retire_worker(&mut self, scope: &ServoUrl, mut worker: ServiceWorker) {
        let registration = self.registrations.get_mut(scope).unwrap();
        registration.runtimes.remove(&worker.id);
        registration.revision += 1;
        worker.state = ServiceWorkerState::Redundant;
        self.publish_lifecycle(scope, &worker);
    }

    /// Returns whether activation took ownership of the caller's skipWaiting request.
    fn try_activate(&mut self, scope: &ServoUrl, request: Option<(ServiceWorkerId, u64)>) -> bool {
        let Some(registration) = self.registrations.get_mut(scope) else {
            return false;
        };
        if registration.is_restoring() {
            return false;
        }
        let Some(waiting) = registration.waiting_worker.as_ref() else {
            return false;
        };
        if let Some(active) = &registration.active_worker &&
            (active.state == ServiceWorkerState::Activating ||
                registration.runtimes[&active.id].pending_events > 0 ||
                (!registration.runtimes[&waiting.id].skip_waiting &&
                    (self
                        .controlled_clients
                        .values()
                        .any(|worker| *worker == active.id) ||
                        self.reserved_clients
                            .values()
                            .any(|(_, worker)| *worker == active.id))))
        {
            return false;
        }
        let mut worker = registration.waiting_worker.take().unwrap();
        let previous = registration.active_worker.take();
        if let Some(previous) = previous.clone() {
            self.retire_worker(scope, previous);
        }
        worker.state = ServiceWorkerState::Activating;
        let registration = self.registrations.get_mut(scope).unwrap();
        registration.active_worker = Some(worker.clone());
        registration.revision += 1;
        self.publish_lifecycle(scope, &worker);

        if let Some(previous) = previous {
            for controller in self.controlled_clients.values_mut() {
                if *controller == previous.id {
                    *controller = worker.id;
                }
            }
            for (_, controller) in self.reserved_clients.values_mut() {
                if *controller == previous.id {
                    *controller = worker.id;
                }
            }
            let _ =
                self.constellation_sender
                    .send(ServiceWorkerManagerMsg::ReplaceClientController {
                        previous: previous.id,
                        controller: ServiceWorkerController {
                            worker_id: worker.id,
                            script_url: worker.script_url.clone(),
                            scope_url: scope.clone(),
                            top_level_partition: self.top_level_partition.clone(),
                        },
                        private: self.private,
                    });
        }

        let reply = request
            .filter(|(id, _)| *id == worker.id)
            .map(|(_, request)| request);
        if !worker.send_message(ServiceWorkerScriptMsg::Activate(reply)) {
            self.finish_activate(scope, worker.id);
            return false;
        }
        reply.is_some()
    }

    fn finish_activate(&mut self, scope: &ServoUrl, id: ServiceWorkerId) {
        let unregistered = self.unregistered_workers.contains_key(&id);
        let registration = if unregistered {
            self.unregistered_workers
                .get_mut(&id)
                .map(|(_, registration)| registration)
        } else {
            self.registrations.get_mut(scope)
        };
        let Some(registration) = registration else {
            return;
        };
        let Some(worker) = registration
            .active_worker
            .as_mut()
            .filter(|worker| worker.id == id && worker.state == ServiceWorkerState::Activating)
        else {
            return;
        };
        worker.state = ServiceWorkerState::Activated;
        let worker = worker.clone();
        registration.revision += 1;
        if !unregistered {
            self.persist_registration(scope);
        }
        let registration = self.registration_for_worker(scope, id).unwrap();
        self.send_lifecycle(registration, scope, &worker);
        if let Some(fetches) = self.waiting_fetches.remove(&id) {
            for fetch in fetches {
                self.handle_fetch(fetch);
            }
        }
        if unregistered {
            self.try_clear_unregistered(id);
        } else {
            self.try_activate(scope, None);
        }
    }

    fn publish_lifecycle(&self, scope: &ServoUrl, worker: &ServiceWorker) {
        let Some(registration) = self.registrations.get(scope) else {
            return;
        };
        self.send_lifecycle(registration, scope, worker);
    }

    fn send_lifecycle(
        &self,
        registration: &ServiceWorkerRegistration,
        scope: &ServoUrl,
        worker: &ServiceWorker,
    ) {
        let update = ServiceWorkerLifecycleUpdate {
            registration: registration.snapshot(scope),
            worker_id: worker.id,
            state: worker.state,
        };
        for recipient in [
            &registration.installing_worker,
            &registration.waiting_worker,
            &registration.active_worker,
        ]
        .into_iter()
        .flatten()
        {
            recipient.send_message(ServiceWorkerScriptMsg::UpdateRegistration(Box::new(
                update.clone(),
            )));
        }
        // Preserve order with the registration promise on the original client's callback.
        if let Some(client) = &registration.client {
            let _ = client.send(ServiceWorkerAlgorithmResult::LifecycleUpdate(
                update.clone(),
            ));
        }
        let _ = self
            .constellation_sender
            .send(ServiceWorkerManagerMsg::UpdateLifecycle {
                update,
                registering_pipeline: registration.registering_pipeline,
                top_level_partition: self.top_level_partition.clone(),
                private: self.private,
            });
    }
}

/// <https://w3c.github.io/ServiceWorker/#update-algorithm>
fn update_serviceworker(
    own_sender: GenericSender<ServiceWorkerMsg>,
    info: ServiceWorkerRegistrationInfo,
    scope_things: ScopeThings,
    worker_id: ServiceWorkerId,
    previous_scripts: Option<([u8; 32], ServiceWorkerImports)>,
    update_via_cache: ServiceWorkerUpdateCache,
    bypass_cache: bool,
    font_context: Arc<FontContext>,
    restored: Option<StoredServiceWorker>,
) -> Option<(ServiceWorker, WorkerRuntime)> {
    let (sender, receiver) = unbounded();
    #[cfg(feature = "devtools")]
    let mut scope_things = scope_things;
    #[cfg(feature = "devtools")]
    let devtools_receiver = {
        use devtools_traits::{DevtoolsPageInfo, ScriptToDevtoolsControlMsg};

        let (devtools_sender, devtools_receiver) = generic_channel::channel().unwrap();

        scope_things.init.from_devtools_sender = Some(devtools_sender);

        if let Some(ref chan) = scope_things.devtools_chan &&
            let Some(ref sender) = scope_things.init.from_devtools_sender
        {
            let page_info = DevtoolsPageInfo {
                title: format!("Service Worker for {}", scope_things.script_url),
                url: scope_things.script_url.clone(),
                is_top_level_global: false,
                is_service_worker: true,
            };
            let _ = chan.send(ScriptToDevtoolsControlMsg::NewGlobal(
                (
                    scope_things.browsing_context_id,
                    scope_things.init.pipeline_id,
                    Some(scope_things.worker_id),
                    scope_things.webview_id,
                ),
                sender.clone(),
                page_info,
            ));
        }

        Some(devtools_receiver)
    };

    #[cfg(not(feature = "devtools"))]
    let devtools_receiver = None;

    let (control_sender, control_receiver) = unbounded();
    let (context_sender, context_receiver) = unbounded();
    let closing = Arc::new(AtomicBool::new(false));
    let imports = ServiceWorkerImports::default();
    let scripts = ServiceWorkerScripts::default();
    let restoring = restored.is_some();
    let script_digest = restored.as_ref().map(|worker| worker.digest);
    if let Some(stored) = restored {
        for (url, script) in stored.resources {
            if stored.script_type == servo_constellation_traits::ServiceWorkerScriptType::Classic &&
                (url != stored.script_url || script.headers.is_none())
            {
                // An importScripts() URL can also be the main script's URL.
                // Classic import records never carry the main response's headers.
                imports.lock().insert(
                    url,
                    ImportedWorkerScript {
                        url: script.final_url,
                        bytes: script.bytes,
                        muted_errors: script.muted_errors,
                        cache_state: CacheState::Local,
                    },
                );
            } else {
                scripts.lock().insert(url, script);
            }
        }
    }

    let join_handle = ServiceWorkerGlobalScope::run_serviceworker_scope(
        scope_things.clone(),
        sender.clone(),
        receiver,
        devtools_receiver,
        own_sender,
        info,
        previous_scripts,
        update_via_cache,
        bypass_cache,
        imports.clone(),
        scripts.clone(),
        restoring,
        control_receiver,
        context_sender,
        closing.clone(),
        font_context,
        worker_id,
    )
    .ok()?;

    let Ok(context) = context_receiver.recv() else {
        let _ = join_handle.join();
        return None;
    };

    Some((
        ServiceWorker::new(scope_things.script_url.clone(), sender, worker_id),
        WorkerRuntime {
            scope_things,
            script_digest,
            imports,
            scripts,
            join_handle: Some(join_handle),
            control_sender,
            context,
            closing,
            skip_waiting: false,
            pending_events: 0,
            restoring,
            deferred_messages: Vec::new(),
        },
    ))
}

impl ServiceWorkerManagerFactory for ServiceWorkerManager {
    fn create(
        sw_senders: SWManagerSenders,
        _origin: ImmutableOrigin,
    ) -> std::io::Result<thread::JoinHandle<()>> {
        let SWManagerSenders {
            namespace_request_sender,
            registration_storage,
            restore_context,
            fetch_receiver,
            constellation_sender,
            resource_threads,
            own_sender,
            receiver,
            system_font_service_sender,
            paint_api,
            top_level_partition,
            private,
        } = sw_senders;

        let from_constellation = receiver.route_preserving_errors();
        let resource_port = fetch_receiver.route_preserving_errors();

        let font_context = Arc::new(FontContext::new(
            Arc::new(system_font_service_sender.to_proxy()),
            paint_api,
            resource_threads,
        ));

        let swmanager_thread = move || {
            PipelineNamespace::set_installer_sender(namespace_request_sender);
            ServiceWorkerManager::new(
                own_sender,
                constellation_sender,
                from_constellation,
                resource_port,
                font_context,
                top_level_partition,
                private,
                registration_storage,
                restore_context,
            )
            .handle_message()
        };
        thread::Builder::new()
            .name("SvcWorkerManager".to_owned())
            .spawn(swmanager_thread)
    }
}
