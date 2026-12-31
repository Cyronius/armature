/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg_attr(crown, allow(crown::jscontext_first_arg))]

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use bytes::Bytes;
use crossbeam_channel::{Receiver, Sender, after};
#[cfg(feature = "devtools")]
use devtools_traits::DevtoolScriptControlMsg;
use dom_struct::dom_struct;
use fonts::FontContext;
use http::header::{HeaderMap, HeaderValue};
use indexmap::IndexMap;
use js::context::{JSContext, RawJSContext};
use js::jsapi::JS_AddInterruptCallback;
use js::jsval::UndefinedValue;
use js::realm::CurrentRealm;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{
    CacheMode, CredentialsMode, Destination, InsecureRequestsPolicy, ParserMetadata, RedirectMode,
    Referrer, RequestBuilder, RequestMode, ServiceWorkersMode,
};
use net_traits::response::CacheState;
use net_traits::same_site::LoadStarter;
use net_traits::{Metadata, ReferrerPolicy};
use parking_lot::Mutex;
use rand::random;
use rustc_hash::FxHashMap;
use script_bindings::cell::DomRefCell;
use script_bindings::interfaces::HasOrigin;
use servo_base::generic_channel::{
    GenericCallback, GenericReceiver, GenericSend, GenericSender, RoutedReceiver,
};
use servo_base::id::{PipelineId, ScriptEventLoopId, ServiceWorkerId};
use servo_config::pref;
use servo_constellation_traits::{
    DOMMessage, JobError, ScopeThings, ServiceWorkerAlgorithm, ServiceWorkerClaimError,
    ServiceWorkerLifecycleUpdate, ServiceWorkerMsg, ServiceWorkerRegistrationInfo,
    ServiceWorkerScriptType, ServiceWorkerUpdateCache, ServiceWorkerWindowClient,
    WorkerGlobalScopeInit, WorkerScriptEvaluation, WorkerScriptLoadOrigin,
};
use servo_url::{ImmutableOrigin, MutableOrigin, ServoUrl};
use sha2::{Digest, Sha256};
use storage_traits::service_worker::StoredServiceWorkerScript;
use style::thread_state::{self, ThreadState};

use crate::dom::abstractworker::WorkerScriptMsg;
use crate::dom::abstractworkerglobalscope::{WorkerEventLoopMethods, run_worker_event_loop};
use crate::dom::bindings::codegen::Bindings::ServiceWorkerGlobalScopeBinding;
use crate::dom::bindings::codegen::Bindings::ServiceWorkerGlobalScopeBinding::ServiceWorkerGlobalScopeMethods;
use crate::dom::bindings::codegen::Bindings::WorkerBinding::WorkerType;
use crate::dom::bindings::codegen::UnionTypes::ClientOrServiceWorkerOrMessagePort;
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::root::{Dom, DomRoot, MutNullableDom};
use crate::dom::bindings::str::DOMString;
use crate::dom::bindings::structuredclone;
use crate::dom::bindings::trace::CustomTraceable;
use crate::dom::bindings::utils::define_all_exposed_interfaces;
use crate::dom::client::Client;
use crate::dom::clients::Clients;
use crate::dom::cookiestore::CookieStore;
use crate::dom::csp::Violation;
#[cfg(feature = "devtools")]
use crate::dom::debugger::debuggerglobalscope::DebuggerGlobalScope;
use crate::dom::dedicatedworkerglobalscope::AutoWorkerReset;
use crate::dom::extendableevent::ExtendableEvent;
use crate::dom::extendablemessageevent::ExtendableMessageEvent;
use crate::dom::fetchevent::FetchEvent;
use crate::dom::globalscope::GlobalScope;
use crate::dom::htmlscriptelement::SCRIPT_JS_MIMES;
use crate::dom::promise::{Promise, RootedPromise, TracedPromise};
use crate::dom::serviceworker::ServiceWorker;
use crate::dom::serviceworkerregistration::ServiceWorkerRegistration;
#[cfg(feature = "webgpu")]
use crate::dom::webgpu::identityhub::IdentityHub;
use crate::dom::windowclient::WindowClient;
use crate::dom::worker::TrustedWorkerAddress;
use crate::dom::workerglobalscope::{
    ImportedWorkerScript, WorkerDebuggerGlobalScope, WorkerDevtoolsControlMsg, WorkerGlobalScope,
};
use crate::fetch::fetch::{CspViolationsProcessor, load_whole_resource};
use crate::messaging::{CommonScriptMsg, ScriptEventLoopSender};
use crate::realms::enter_auto_realm;
use crate::runtime::script_runtime::{IntroductionType, Runtime, ThreadSafeJSContext};
use crate::scripting::fetching_options::ScriptFetchOptions;
use crate::scripting::script_execution::{RethrowErrors, ScriptOptions};
use crate::scripting::script_module::{ModuleTree, fetch_a_module_script_graph};
use crate::tasks::task_queue::{QueuedTask, QueuedTaskConversion, TaskQueue};

/// Messages used to control service worker event loop
#[derive(MallocSizeOf)]
pub(crate) enum ServiceWorkerScriptMsg {
    Install,
    Activate(Option<u64>),
    UpdateRegistration(Box<ServiceWorkerLifecycleUpdate>),
    ResolveSkipWaiting(u64),
    Fetch(
        Box<net_traits::ServiceWorkerFetchRequest>,
        Option<net_traits::ServiceWorkerController>,
    ),
    ClientMessage(Box<DOMMessage>, ServiceWorkerWindowClient),
    /// Message common to all workers
    CommonWorker(WorkerScriptMsg),
    /// Wake-up call from the task queue.
    WakeUp,
    /// Message to set online state on service worker
    SetNetworkOnlineState(bool),
}

impl QueuedTaskConversion for ServiceWorkerScriptMsg {
    fn pipeline_id(&self) -> Option<PipelineId> {
        // Workers always return None, since the pipeline_id is only used to check for document activity,
        // and this check does not apply to worker event-loops.
        None
    }

    fn into_queued_task(self) -> Option<QueuedTask> {
        let script_msg = match self {
            ServiceWorkerScriptMsg::CommonWorker(WorkerScriptMsg::Common(script_msg)) => script_msg,
            _ => return None,
        };
        let (event_category, task, pipeline_id, task_source) = match script_msg {
            CommonScriptMsg::Task(category, boxed, pipeline_id, task_source) => {
                (category, boxed, pipeline_id, task_source)
            },
            _ => return None,
        };
        Some(QueuedTask {
            worker: None,
            event_category,
            task,
            pipeline_id,
            task_source,
        })
    }

    fn from_queued_task(queued_task: QueuedTask) -> Self {
        let script_msg = CommonScriptMsg::Task(
            queued_task.event_category,
            queued_task.task,
            queued_task.pipeline_id,
            queued_task.task_source,
        );
        ServiceWorkerScriptMsg::CommonWorker(WorkerScriptMsg::Common(script_msg))
    }

    fn inactive_msg() -> Self {
        // Inactive is only relevant in the context of a browsing-context event-loop.
        panic!("Workers should never receive messages marked as inactive");
    }

    fn wake_up_msg() -> Self {
        ServiceWorkerScriptMsg::WakeUp
    }

    fn is_wake_up(&self) -> bool {
        matches!(self, ServiceWorkerScriptMsg::WakeUp)
    }
}

/// Messages sent from the owning registration.
pub(crate) enum ServiceWorkerControlMsg {
    /// Shutdown.
    Exit,
}

/// Keeps the worker running until an event and any response stream it produced finish.
pub(crate) struct ServiceWorkerEventActivity {
    sender: parking_lot::Mutex<GenericSender<ServiceWorkerMsg>>,
    scope: ServoUrl,
    worker_id: ServiceWorkerId,
}

impl Drop for ServiceWorkerEventActivity {
    fn drop(&mut self) {
        let _ = self.sender.get_mut().send(ServiceWorkerMsg::EventFinished {
            scope: self.scope.clone(),
            worker_id: self.worker_id,
        });
    }
}

pub(crate) enum MixedMessage {
    ServiceWorker(ServiceWorkerScriptMsg),
    #[cfg(feature = "devtools")]
    Devtools(DevtoolScriptControlMsg),
    Control(ServiceWorkerControlMsg),
    Timer,
}

struct ServiceWorkerCspProcessor {}

impl CspViolationsProcessor for ServiceWorkerCspProcessor {
    fn process_csp_violations(&self, _cx: &mut JSContext, _violations: Vec<Violation>) {}
}

pub(crate) type ServiceWorkerImports = Arc<Mutex<IndexMap<ServoUrl, ImportedWorkerScript>>>;

pub(crate) type ServiceWorkerScripts = Arc<Mutex<IndexMap<ServoUrl, StoredServiceWorkerScript>>>;

#[dom_struct]
pub(crate) struct ServiceWorkerGlobalScope {
    workerglobalscope: WorkerGlobalScope,

    #[no_trace]
    task_queue: TaskQueue<ServiceWorkerScriptMsg>,

    own_sender: Sender<ServiceWorkerScriptMsg>,

    /// A port on which a single "time-out" message can be received,
    /// indicating the sw should stop running,
    /// while still draining the task-queue
    // and running all enqueued, and not cancelled, tasks.
    #[no_trace]
    time_out_port: Receiver<Instant>,

    #[no_trace]
    swmanager_sender: GenericSender<ServiceWorkerMsg>,

    #[no_trace]
    scope_url: ServoUrl,

    /// A receiver of control messages,
    /// currently only used to signal shutdown.
    #[no_trace]
    control_receiver: Receiver<ServiceWorkerControlMsg>,

    #[no_trace]
    worker_id: ServiceWorkerId,

    #[no_trace]
    #[conditional_malloc_size_of]
    imports: ServiceWorkerImports,
    #[no_trace]
    prefetched_imports: DomRefCell<FxHashMap<ServoUrl, Option<ImportedWorkerScript>>>,
    imports_sealed: Cell<bool>,
    #[no_trace]
    update_via_cache: ServiceWorkerUpdateCache,
    bypass_cache: bool,
    checked_network: Cell<bool>,
    #[no_trace]
    #[conditional_malloc_size_of]
    scripts: ServiceWorkerScripts,
    restored: bool,
    #[no_trace]
    module_error: Cell<Option<JobError>>,

    extendable_events: DomRefCell<Vec<Dom<ExtendableEvent>>>,
    clients: MutNullableDom<Clients>,
    registration: MutNullableDom<ServiceWorkerRegistration>,
    cookie_store: MutNullableDom<CookieStore>,
    skip_waiting_requests: DomRefCell<FxHashMap<u64, TracedPromise>>,
    next_skip_waiting_request: Cell<u64>,
}

impl WorkerEventLoopMethods for ServiceWorkerGlobalScope {
    type WorkerMsg = ServiceWorkerScriptMsg;
    type ControlMsg = ServiceWorkerControlMsg;
    type Event = MixedMessage;

    fn task_queue(&self) -> &TaskQueue<ServiceWorkerScriptMsg> {
        &self.task_queue
    }

    fn handle_event(&self, event: MixedMessage, cx: &mut JSContext) -> bool {
        self.handle_mixed_message(event, cx)
    }

    fn handle_worker_post_event(
        &self,
        _worker: &TrustedWorkerAddress,
    ) -> Option<AutoWorkerReset<'_>> {
        None
    }

    fn from_control_msg(msg: ServiceWorkerControlMsg) -> MixedMessage {
        MixedMessage::Control(msg)
    }

    fn from_worker_msg(msg: ServiceWorkerScriptMsg) -> MixedMessage {
        MixedMessage::ServiceWorker(msg)
    }

    #[cfg(feature = "devtools")]
    fn from_devtools_msg(msg: DevtoolScriptControlMsg) -> MixedMessage {
        MixedMessage::Devtools(msg)
    }

    fn from_timer_msg() -> MixedMessage {
        MixedMessage::Timer
    }

    fn control_receiver(&self) -> &Receiver<ServiceWorkerControlMsg> {
        &self.control_receiver
    }
}

impl ServiceWorkerGlobalScope {
    #[allow(clippy::too_many_arguments)]
    fn new_inherited(
        init: WorkerGlobalScopeInit,
        worker_url: ServoUrl,
        script_type: ServiceWorkerScriptType,
        from_devtools_receiver: Option<RoutedReceiver<WorkerDevtoolsControlMsg>>,
        runtime: Runtime,
        own_sender: Sender<ServiceWorkerScriptMsg>,
        receiver: Receiver<ServiceWorkerScriptMsg>,
        time_out_port: Receiver<Instant>,
        swmanager_sender: GenericSender<ServiceWorkerMsg>,
        scope_url: ServoUrl,
        control_receiver: Receiver<ServiceWorkerControlMsg>,
        closing: Arc<AtomicBool>,
        font_context: Arc<FontContext>,
        worker_id: ServiceWorkerId,
        imports: ServiceWorkerImports,
        scripts: ServiceWorkerScripts,
        restored: bool,
        update_via_cache: ServiceWorkerUpdateCache,
        bypass_cache: bool,
    ) -> ServiceWorkerGlobalScope {
        ServiceWorkerGlobalScope {
            workerglobalscope: WorkerGlobalScope::new_inherited(
                init,
                DOMString::new(),
                match script_type {
                    ServiceWorkerScriptType::Classic => WorkerType::Classic,
                    ServiceWorkerScriptType::Module => WorkerType::Module,
                },
                worker_url,
                runtime,
                from_devtools_receiver,
                closing,
                #[cfg(feature = "webgpu")]
                Arc::new(IdentityHub::default()),
                // FIXME: investigate what environment this value comes from for service workers.
                InsecureRequestsPolicy::DoNotUpgrade,
                font_context,
                Some(ScriptEventLoopSender::ServiceWorker(own_sender.clone())),
            ),
            task_queue: TaskQueue::new(receiver),
            own_sender,
            time_out_port,
            swmanager_sender,
            scope_url,
            control_receiver,
            worker_id,
            imports,
            prefetched_imports: DomRefCell::default(),
            imports_sealed: Cell::new(restored),
            update_via_cache,
            bypass_cache,
            checked_network: Cell::new(false),
            scripts,
            restored,
            module_error: Cell::new(None),
            extendable_events: DomRefCell::new(Vec::new()),
            clients: MutNullableDom::new(None),
            registration: MutNullableDom::new(None),
            cookie_store: MutNullableDom::new(None),
            skip_waiting_requests: DomRefCell::new(FxHashMap::default()),
            next_skip_waiting_request: Cell::new(0),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        init: WorkerGlobalScopeInit,
        worker_url: ServoUrl,
        script_type: ServiceWorkerScriptType,
        from_devtools_receiver: Option<RoutedReceiver<WorkerDevtoolsControlMsg>>,
        runtime: Runtime,
        own_sender: Sender<ServiceWorkerScriptMsg>,
        receiver: Receiver<ServiceWorkerScriptMsg>,
        time_out_port: Receiver<Instant>,
        swmanager_sender: GenericSender<ServiceWorkerMsg>,
        scope_url: ServoUrl,
        control_receiver: Receiver<ServiceWorkerControlMsg>,
        closing: Arc<AtomicBool>,
        font_context: Arc<FontContext>,
        debugger_global: Option<&WorkerDebuggerGlobalScope>,
        worker_id: ServiceWorkerId,
        imports: ServiceWorkerImports,
        scripts: ServiceWorkerScripts,
        restored: bool,
        update_via_cache: ServiceWorkerUpdateCache,
        bypass_cache: bool,
        cx: &mut JSContext,
    ) -> DomRoot<ServiceWorkerGlobalScope> {
        let scope = Box::new(ServiceWorkerGlobalScope::new_inherited(
            init,
            worker_url,
            script_type,
            from_devtools_receiver,
            runtime,
            own_sender,
            receiver,
            time_out_port,
            swmanager_sender,
            scope_url,
            control_receiver,
            closing,
            font_context,
            worker_id,
            imports,
            scripts,
            restored,
            update_via_cache,
            bypass_cache,
        ));
        let scope = ServiceWorkerGlobalScopeBinding::Wrap::<crate::DomTypeHolder>(
            cx,
            &scope.origin(),
            scope,
        );
        #[cfg(feature = "devtools")]
        scope
            .upcast::<WorkerGlobalScope>()
            .init_debugger_global(debugger_global, cx);

        scope
    }

    /// <https://w3c.github.io/ServiceWorker/#run-service-worker-algorithm>
    #[expect(unsafe_code)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_serviceworker_scope(
        scope_things: ScopeThings,
        own_sender: Sender<ServiceWorkerScriptMsg>,
        receiver: Receiver<ServiceWorkerScriptMsg>,
        devtools_receiver: Option<GenericReceiver<WorkerDevtoolsControlMsg>>,
        swmanager_sender: GenericSender<ServiceWorkerMsg>,
        registration_info: ServiceWorkerRegistrationInfo,
        previous_scripts: Option<([u8; 32], ServiceWorkerImports)>,
        update_via_cache: ServiceWorkerUpdateCache,
        bypass_cache: bool,
        imports: ServiceWorkerImports,
        scripts: ServiceWorkerScripts,
        restored: bool,
        control_receiver: Receiver<ServiceWorkerControlMsg>,
        context_sender: Sender<ThreadSafeJSContext>,
        closing: Arc<AtomicBool>,
        font_context: Arc<FontContext>,
        worker_id: ServiceWorkerId,
    ) -> std::io::Result<JoinHandle<()>> {
        let ScopeThings {
            script_url,
            script_type,
            init,
            worker_load_origin,
            ..
        } = scope_things;

        let serialized_worker_url = script_url.to_string();
        let origin = registration_info.scope_url.origin();
        thread::Builder::new()
            .name(format!("SW:{}", script_url.debug_compact()))
            .spawn(move || {
                thread_state::initialize(ThreadState::SCRIPT | ThreadState::IN_WORKER);
                ScriptEventLoopId::install(ScriptEventLoopId::new());
                let runtime = Runtime::new(None);
                // SAFETY: We are in a new thread, so this first cx.
                // It is OK to have it separated of runtime here,
                // because it will never outlive it (runtime destruction happens at the end of this function
                let mut cx = unsafe { runtime.cx() };
                let cx = &mut cx;
                let context_for_interrupt = runtime.thread_safe_js_context();
                let _ = context_sender.send(context_for_interrupt);

                let WorkerScriptLoadOrigin {
                    referrer_url,
                    referrer_policy,
                    pipeline_id,
                } = worker_load_origin;

                #[cfg(feature = "devtools")]
                let debugger_global = DebuggerGlobalScope::new(
                    pipeline_id,
                    init.to_devtools_sender.clone(),
                    init.from_devtools_sender
                        .clone()
                        .expect("Guaranteed by update_serviceworker"),
                    init.mem_profiler_chan.clone(),
                    init.time_profiler_chan.clone(),
                    init.script_to_constellation_chan.clone(),
                    init.script_to_embedder_chan.clone(),
                    init.resource_threads.clone(),
                    init.storage_threads.clone(),
                    #[cfg(feature = "webgpu")]
                    Arc::new(IdentityHub::default()),
                    cx,
                );
                #[cfg(feature = "devtools")]
                debugger_global.execute(cx);

                // Service workers are time limited
                // https://w3c.github.io/ServiceWorker/#service-worker-lifetime
                let sw_lifetime_timeout = pref!(dom_serviceworker_timeout_seconds) as u64;
                let time_out_port = after(Duration::new(sw_lifetime_timeout, 0));

                #[cfg(feature = "devtools")]
                let devtools_mpsc_port =
                    devtools_receiver.map(|receiver| receiver.route_preserving_errors());
                #[cfg(not(feature = "devtools"))]
                let devtools_mpsc_port = None;
                #[cfg(feature = "devtools")]
                let debugger_global_for_scope = Some(&*debugger_global);
                #[cfg(not(feature = "devtools"))]
                let debugger_global_for_scope: Option<&WorkerDebuggerGlobalScope> = None;

                #[cfg(feature = "devtools")]
                let devtools_enabled = init.to_devtools_sender.is_some();
                let service_worker_global_scope = ServiceWorkerGlobalScope::new(
                    init,
                    script_url.clone(),
                    script_type,
                    devtools_mpsc_port,
                    runtime,
                    own_sender,
                    receiver,
                    time_out_port,
                    swmanager_sender,
                    registration_info.scope_url.clone(),
                    control_receiver,
                    closing,
                    font_context,
                    debugger_global_for_scope,
                    worker_id,
                    imports,
                    scripts,
                    restored,
                    update_via_cache,
                    bypass_cache,
                    cx,
                );

                let worker_global_scope = service_worker_global_scope.upcast::<WorkerGlobalScope>();
                let global_scope = service_worker_global_scope.upcast::<GlobalScope>();

                #[cfg(feature = "devtools")]
                if devtools_enabled {
                    debugger_global.fire_add_debuggee(
                        cx,
                        global_scope,
                        pipeline_id,
                        Some(worker_global_scope.worker_id()),
                    );
                }

                let referrer = referrer_url
                    .map(Referrer::ReferrerUrl)
                    .unwrap_or_else(|| global_scope.get_referrer());

                unsafe {
                    JS_AddInterruptCallback(cx.raw_cx(), Some(interrupt_callback));
                }

                let script_url = UrlWithBlobClaim::from_url_without_having_claimed_blob(script_url);
                match script_type {
                    ServiceWorkerScriptType::Classic => {
                        let result = service_worker_global_scope.load_classic_script(
                            cx,
                            script_url,
                            referrer,
                            referrer_policy,
                            origin,
                            previous_scripts,
                            &registration_info,
                        );
                        if let Err(error) = &result {
                            warn!("Cannot load service worker script {serialized_worker_url}: {error:?}");
                        }
                        let start_event_loop = matches!(result, Ok(WorkerScriptEvaluation::Evaluated(_)));
                        service_worker_global_scope.notify_script_evaluated(result);
                        if !start_event_loop {
                            global_scope.tear_down();
                            worker_global_scope.clear_js_runtime();
                            return;
                        }
                    },
                    ServiceWorkerScriptType::Module => {
                        let worker = service_worker_global_scope.clone();
                        let fetch_client = global_scope.request_client(None);
                        fetch_a_module_script_graph(
                            cx,
                            global_scope,
                            script_url,
                            fetch_client,
                            Destination::ServiceWorker,
                            referrer,
                            CredentialsMode::CredentialsSameOrigin,
                            Some(IntroductionType::WORKER),
                            move |cx, module| {
                                let previous_digest = previous_scripts.as_ref().map(|(digest, _)| *digest);
                                worker.finish_module_script(
                                    cx, module, previous_digest, &registration_info,
                                );
                            },
                        );
                    },
                }

                let reporter_name = format!("service-worker-reporter-{}", random::<u64>());
                global_scope.mem_profiler_chan().run_with_memory_reporting(
                    || {
                        // Step 18, Run the responsible event loop specified
                        // by inside settings until it is destroyed.
                        // The worker processing model remains on this step
                        // until the event loop is destroyed,
                        // which happens after the closing flag is set to true,
                        // or until the worker has run beyond its allocated time.
                        while !worker_global_scope.is_closing() &&
                            !service_worker_global_scope.has_timed_out()
                        {
                            run_worker_event_loop(&*service_worker_global_scope, None, cx);
                        }
                    },
                    reporter_name,
                    service_worker_global_scope.event_loop_sender(),
                    CommonScriptMsg::CollectReports,
                );

                global_scope.tear_down();
                worker_global_scope.clear_js_runtime();
            })
    }

    fn handle_mixed_message(&self, msg: MixedMessage, cx: &mut JSContext) -> bool {
        match msg {
            #[cfg(feature = "devtools")]
            MixedMessage::Devtools(msg) => self
                .upcast::<WorkerGlobalScope>()
                .handle_devtools_message(msg, cx),
            MixedMessage::ServiceWorker(msg) => {
                self.handle_script_event(msg, cx);
            },
            MixedMessage::Control(ServiceWorkerControlMsg::Exit) => {
                return false;
            },
            MixedMessage::Timer => {},
        }
        true
    }

    fn has_timed_out(&self) -> bool {
        // TODO: https://w3c.github.io/ServiceWorker/#service-worker-lifetime
        false
    }

    fn handle_script_event(&self, msg: ServiceWorkerScriptMsg, cx: &mut JSContext) {
        use self::ServiceWorkerScriptMsg::*;

        match msg {
            Install => self.dispatch_lifecycle_event(cx, true),
            Activate(skip_waiting_request) => {
                self.dispatch_lifecycle_event(cx, false);
                // Let promise reactions run before processing the next registration update.
                if let Some(request) = skip_waiting_request {
                    self.resolve_skip_waiting(cx, request);
                }
            },
            UpdateRegistration(update) => {
                let mut realm = enter_auto_realm(cx, self);
                self.upcast::<GlobalScope>()
                    .update_service_worker_lifecycle(&mut realm.current_realm(), &update);
            },
            ResolveSkipWaiting(request) => self.resolve_skip_waiting(cx, request),
            Fetch(fetch, controller) => FetchEvent::dispatch(cx, self, *fetch, controller),
            ClientMessage(msg, info) => {
                let scope = self.upcast::<WorkerGlobalScope>();
                let target = self.upcast();

                let mut realm = enter_auto_realm(cx, scope);
                let cx = &mut realm.current_realm();

                rooted!(&in(cx) let mut message = UndefinedValue());
                let window_client = self.window_client(cx, info);
                let client = DomRoot::from_ref(window_client.upcast::<Client>());
                let origin = DOMString::from(msg.origin.ascii_serialization().as_ref());
                if let Ok(ports) =
                    structuredclone::read(cx, scope.upcast(), msg.data, message.handle_mut())
                {
                    ExtendableMessageEvent::dispatch_jsval(
                        cx,
                        target,
                        scope.upcast(),
                        message.handle(),
                        origin,
                        Some(&ClientOrServiceWorkerOrMessagePort::Client(client)),
                        ports,
                        self.event_completion(),
                    );
                } else {
                    ExtendableMessageEvent::dispatch_error(
                        cx,
                        target,
                        scope.upcast(),
                        origin,
                        Some(&ClientOrServiceWorkerOrMessagePort::Client(client)),
                        self.event_completion(),
                    );
                }
            },
            CommonWorker(WorkerScriptMsg::DOMMessage(_)) => {},
            CommonWorker(WorkerScriptMsg::Common(msg)) => {
                self.upcast::<WorkerGlobalScope>().process_event(msg, cx);
            },
            WakeUp => {},
            SetNetworkOnlineState(online) => {
                self.upcast::<WorkerGlobalScope>()
                    .set_network_online_state(online);
            },
        }
    }

    pub(crate) fn event_loop_sender(&self) -> ScriptEventLoopSender {
        ScriptEventLoopSender::ServiceWorker(self.own_sender.clone())
    }

    pub(crate) fn query_window_clients(
        &self,
        include_uncontrolled: bool,
        reply: GenericCallback<Vec<ServiceWorkerWindowClient>>,
    ) -> bool {
        self.swmanager_sender
            .send(ServiceWorkerMsg::QueryWindowClients {
                scope: self.scope_url.clone(),
                worker: self.worker_id,
                include_uncontrolled,
                reply,
            })
            .is_ok()
    }

    pub(crate) fn claim_clients(
        &self,
        reply: GenericCallback<Result<(), ServiceWorkerClaimError>>,
    ) -> bool {
        self.swmanager_sender
            .send(ServiceWorkerMsg::ClaimClients {
                scope: self.scope_url.clone(),
                worker: self.worker_id,
                reply,
            })
            .is_ok()
    }

    pub(crate) fn window_client(
        &self,
        cx: &mut JSContext,
        info: ServiceWorkerWindowClient,
    ) -> DomRoot<WindowClient> {
        WindowClient::new(
            cx,
            self.upcast(),
            self.swmanager_sender.clone(),
            self.scope_url.clone(),
            self.worker_id,
            info,
        )
    }

    /// The cookie change subscriptions of this worker's registration, as
    /// (name, url) pairs, for matching against cookie changes when dispatching
    /// "cookiechange" events.
    pub(crate) fn cookie_change_subscriptions(&self) -> Vec<(Option<String>, Option<String>)> {
        self.registration
            .get()
            .map(|registration| registration.cookie_change_subscriptions())
            .unwrap_or_default()
    }

    pub(crate) fn add_extendable_event(&self, event: &ExtendableEvent) {
        self.extendable_events
            .borrow_mut()
            .push(Dom::from_ref(event));
    }

    pub(crate) fn event_completion(&self) -> impl FnOnce(bool) + use<> {
        let activity = self.event_activity();
        let port_queue = self
            .upcast::<GlobalScope>()
            .task_manager()
            .port_message_queue()
            .to_sendable();
        // The manager can retire this worker when the event finishes. Route any replies
        // already queued by the event before releasing its last activity reference.
        move |_| {
            port_queue.queue(task!(finish_service_worker_message: move |_cx| {
                drop(activity);
            }));
        }
    }

    pub(crate) fn event_activity(&self) -> Arc<ServiceWorkerEventActivity> {
        Arc::new(ServiceWorkerEventActivity {
            sender: parking_lot::Mutex::new(self.swmanager_sender.clone()),
            scope: self.scope_url.clone(),
            worker_id: self.worker_id,
        })
    }

    pub(crate) fn remove_extendable_event(&self, event: &ExtendableEvent) {
        self.extendable_events
            .borrow_mut()
            .retain(|pending| !std::ptr::eq(&**pending, event));
    }

    pub(crate) fn schedule_algorithm(&self, algorithm: ServiceWorkerAlgorithm) -> bool {
        self.swmanager_sender
            .send(ServiceWorkerMsg::HandleAlgorithm(algorithm))
            .is_ok()
    }

    fn initialize_script_global(&self, cx: &mut JSContext, info: &ServiceWorkerRegistrationInfo) {
        let global = self.upcast::<GlobalScope>();
        let mut realm = enter_auto_realm(cx, self);
        let cx = &mut realm.current_realm();
        define_all_exposed_interfaces(cx, global);
        let registration = global.get_serviceworker_registration(cx, info);
        self.registration.set(Some(&registration));
        self.workerglobalscope.set_execution_ready();
    }

    fn check_main_script_response(&self, metadata: &Metadata) -> Result<(), JobError> {
        if !metadata.status.is_success() {
            return Err(JobError::TypeError);
        }
        if !metadata.content_type.as_ref().is_some_and(|content_type| {
            let mime: mime::Mime = content_type.clone().into_inner().into();
            SCRIPT_JS_MIMES.contains(&mime.essence_str())
        }) {
            return Err(JobError::SecurityError);
        }
        let url = &metadata.final_url;
        let allowed_scope = if let Some(value) = metadata
            .headers
            .as_ref()
            .and_then(|headers| headers.0.get("service-worker-allowed"))
        {
            url.join(value.to_str().map_err(|_| JobError::SecurityError)?)
        } else {
            url.join("./")
        }
        .map_err(|_| JobError::SecurityError)?;
        if allowed_scope.origin() != self.scope_url.origin() ||
            !self.scope_url.path().starts_with(allowed_scope.path())
        {
            return Err(JobError::SecurityError);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn load_classic_script(
        &self,
        cx: &mut JSContext,
        url: UrlWithBlobClaim,
        referrer: Referrer,
        referrer_policy: ReferrerPolicy,
        origin: ImmutableOrigin,
        previous_scripts: Option<([u8; 32], ServiceWorkerImports)>,
        info: &ServiceWorkerRegistrationInfo,
    ) -> Result<WorkerScriptEvaluation, JobError> {
        let global = self.upcast::<GlobalScope>();
        let requested_url = url.url();
        let (metadata, source) = if self.restored {
            let script = self
                .scripts
                .lock()
                .get(&requested_url)
                .cloned()
                .ok_or(JobError::TypeError)?;
            (script.response_metadata(), script.bytes)
        } else {
            let mut headers = HeaderMap::new();
            headers.insert("service-worker", HeaderValue::from_static("script"));
            let request = RequestBuilder::new(None, url, referrer)
                .destination(Destination::ServiceWorker)
                .mode(RequestMode::SameOrigin)
                .headers(headers)
                .redirect_mode(RedirectMode::Error)
                .cache_mode(self.script_cache_mode(true))
                .service_workers_mode(ServiceWorkersMode::None)
                .credentials_mode(CredentialsMode::Include)
                .parser_metadata(ParserMetadata::NotParserInserted)
                .use_url_credentials(true)
                .pipeline_id(Some(global.pipeline_id()))
                .referrer_policy(referrer_policy)
                .policy_container(global.policy_container())
                .load_starter(LoadStarter::Origin(origin.clone()))
                .origin(origin);
            let (metadata, source, _) = load_whole_resource(
                request,
                &global.resource_threads().sender(),
                global,
                &ServiceWorkerCspProcessor {},
                cx,
            )
            .map_err(|_| JobError::TypeError)?;
            (metadata, Bytes::from(source))
        };
        self.checked_network
            .set(!matches!(metadata.cache_state, CacheState::Local));
        self.check_main_script_response(&metadata)?;

        let script_digest = Sha256::digest(&source).into();
        let mut realm = enter_auto_realm(cx, self);
        let cx = &mut realm.current_realm();
        if let Some((previous_digest, imports)) = previous_scripts &&
            previous_digest == script_digest &&
            !self.prefetch_changed_imports(cx, &imports)
        {
            return Ok(WorkerScriptEvaluation::Unchanged);
        }

        self.scripts.lock().insert(
            requested_url,
            StoredServiceWorkerScript {
                final_url: metadata.final_url.clone(),
                headers: metadata.headers.clone(),
                bytes: source.clone(),
                muted_errors: false,
            },
        );
        self.workerglobalscope
            .process_response_for_workerscope(&metadata, &global.policy_container());
        self.initialize_script_global(cx, info);
        let script = global.create_a_classic_script(
            cx,
            String::from_utf8_lossy(&source),
            metadata.final_url,
            ScriptOptions::External,
            ScriptFetchOptions::default_classic_script(),
            Some(IntroductionType::WORKER),
            1,
        );
        global
            .run_a_classic_script(cx, script, RethrowErrors::No, None)
            .map_err(|_| JobError::TypeError)?;
        Ok(WorkerScriptEvaluation::Evaluated(script_digest))
    }

    pub(crate) fn restored_module_response(
        &self,
        url: &ServoUrl,
    ) -> Option<Option<StoredServiceWorkerScript>> {
        self.restored.then(|| self.scripts.lock().get(url).cloned())
    }

    pub(crate) fn record_module_response(
        &self,
        requested_url: &ServoUrl,
        metadata: &Metadata,
        bytes: &[u8],
        is_root: bool,
    ) -> bool {
        if !matches!(metadata.cache_state, CacheState::Local) {
            self.checked_network.set(true);
        }
        if is_root && let Err(error) = self.check_main_script_response(metadata) {
            self.module_error.set(Some(error));
            return false;
        }
        if self.restored {
            return true;
        }
        self.scripts.lock().insert(
            requested_url.clone(),
            StoredServiceWorkerScript {
                final_url: metadata.final_url.clone(),
                headers: metadata.headers.clone(),
                bytes: Bytes::copy_from_slice(bytes),
                muted_errors: false,
            },
        );
        true
    }

    fn finish_module_script(
        &self,
        cx: &mut JSContext,
        module: Option<Rc<ModuleTree>>,
        previous_digest: Option<[u8; 32]>,
        info: &ServiceWorkerRegistrationInfo,
    ) {
        let Some(module) = module.filter(|module| !module.has_rethrow_error()) else {
            self.notify_script_evaluated(Err(self
                .module_error
                .get()
                .unwrap_or(JobError::TypeError)));
            return;
        };
        let digest = {
            let scripts = self.scripts.lock();
            let mut resources: Vec<_> = scripts.iter().collect();
            resources.sort_unstable_by(|(a, _), (b, _)| a.as_str().cmp(b.as_str()));
            let mut hash = Sha256::new();
            for (url, script) in resources {
                hash.update((url.as_str().len() as u64).to_be_bytes());
                hash.update(url.as_str().as_bytes());
                hash.update(Sha256::digest(&script.bytes));
            }
            hash.finalize().into()
        };
        if previous_digest == Some(digest) {
            self.notify_script_evaluated(Ok(WorkerScriptEvaluation::Unchanged));
            return;
        }

        self.initialize_script_global(cx, info);
        let result = self
            .upcast::<GlobalScope>()
            .run_a_service_worker_module_script(cx, module)
            .map(|_| WorkerScriptEvaluation::Evaluated(digest))
            .map_err(|_| JobError::TypeError);
        self.notify_script_evaluated(result);
    }

    pub(crate) fn script_cache_mode(&self, is_root: bool) -> CacheMode {
        if self.bypass_cache ||
            self.update_via_cache == ServiceWorkerUpdateCache::None ||
            (is_root && self.update_via_cache == ServiceWorkerUpdateCache::Imports)
        {
            CacheMode::NoCache
        } else {
            CacheMode::Default
        }
    }

    fn prefetch_changed_imports(
        &self,
        cx: &mut JSContext,
        previous: &ServiceWorkerImports,
    ) -> bool {
        let previous = previous.lock().clone();
        let mut changed = false;
        let mut prefetched = FxHashMap::default();
        for (url, original) in previous {
            let script = self
                .workerglobalscope
                .fetch_imported_script(cx, &url, self.script_cache_mode(false))
                .ok();
            if script
                .as_ref()
                .is_some_and(|script| !matches!(script.cache_state, CacheState::Local))
            {
                self.checked_network.set(true);
            }
            // Failed responses do not indicate a byte change in an imported script.
            changed |= script
                .as_ref()
                .is_some_and(|new| new.bytes != original.bytes);
            prefetched.insert(url, script);
        }
        *self.prefetched_imports.borrow_mut() = prefetched;
        changed
    }

    pub(crate) fn load_imported_script(
        &self,
        cx: &mut JSContext,
        url: ServoUrl,
    ) -> Fallible<ImportedWorkerScript> {
        if let Some(script) = self.imports.lock().get(&url).cloned() {
            return Ok(script);
        }
        if self.imports_sealed.get() {
            return Err(Error::Network(Some(
                "Imported scripts can no longer be fetched once the worker is installed".into(),
            )));
        }
        let prefetched = self.prefetched_imports.borrow().get(&url).cloned();
        let script = match prefetched {
            Some(script) => script.ok_or(Error::Network(Some(
                "The imported script could not be fetched".into(),
            )))?,
            None => self.workerglobalscope.fetch_imported_script(
                cx,
                &url,
                self.script_cache_mode(false),
            )?,
        };
        self.imports.lock().insert(url, script.clone());
        Ok(script)
    }

    fn notify_script_evaluated(&self, result: Result<WorkerScriptEvaluation, JobError>) {
        let _ = self
            .swmanager_sender
            .send(ServiceWorkerMsg::ScriptEvaluated {
                scope: self.scope_url.clone(),
                worker_id: self.worker_id,
                result,
                checked_network: self.checked_network.get(),
            });
    }

    fn dispatch_lifecycle_event(&self, cx: &mut JSContext, install: bool) {
        let type_ = if install { "install" } else { "activate" };
        let event = ExtendableEvent::new(cx, self, type_.into(), false, false);
        let sender = self.swmanager_sender.clone();
        let scope = self.scope_url.clone();
        let worker_id = self.worker_id;
        let installing_worker = install.then(|| Trusted::new(self));
        event.fire_with_lifetime(cx, self.upcast(), move |succeeded| {
            let message = if let Some(worker) = installing_worker {
                let worker = worker.root();
                worker.imports_sealed.set(true);
                worker.prefetched_imports.borrow_mut().clear();
                ServiceWorkerMsg::InstallFinished {
                    scope,
                    worker_id,
                    succeeded,
                }
            } else {
                ServiceWorkerMsg::ActivateFinished { scope, worker_id }
            };
            let _ = sender.send(message);
        });
    }

    fn resolve_skip_waiting(&self, cx: &mut JSContext, request: u64) {
        let promise = self
            .skip_waiting_requests
            .borrow_mut()
            .remove(&request)
            .map(|promise| promise.root(cx));
        if let Some(promise) = promise {
            promise.resolve_native(cx, &());
        }
    }
}

#[expect(unsafe_code)]
unsafe extern "C" fn interrupt_callback(cx: *mut RawJSContext) -> bool {
    // SAFETY: it is safe to construct a JSContext from engine hook.
    let mut cx = unsafe { JSContext::from_ptr(std::ptr::NonNull::new(cx).unwrap()) };
    let mut realm = CurrentRealm::assert(&mut cx);

    let global = GlobalScope::from_current_realm(&mut realm);
    let worker =
        DomRoot::downcast::<WorkerGlobalScope>(global).expect("global is not a worker scope");
    assert!(worker.is::<ServiceWorkerGlobalScope>());

    // A false response causes the script to terminate
    !worker.is_closing()
}

impl ServiceWorkerGlobalScopeMethods<crate::DomTypeHolder> for ServiceWorkerGlobalScope {
    fn Clients(&self, cx: &mut JSContext) -> DomRoot<Clients> {
        self.clients.or_init(|| Clients::new(cx, self))
    }

    fn Registration(&self) -> DomRoot<ServiceWorkerRegistration> {
        self.registration
            .get()
            .expect("Service Worker registration initialized before evaluation")
    }

    fn ServiceWorker(&self, cx: &mut JSContext) -> DomRoot<ServiceWorker> {
        let global = self.upcast::<GlobalScope>();
        global.get_serviceworker(cx, &global.creation_url(), &self.scope_url, self.worker_id)
    }

    fn SkipWaiting(&self, cx: &mut JSContext) -> RootedPromise {
        let global = self.upcast::<GlobalScope>();
        let promise = Promise::new(cx, global);
        let request = self.next_skip_waiting_request.get();
        self.next_skip_waiting_request.set(request.wrapping_add(1));
        if self
            .swmanager_sender
            .send(ServiceWorkerMsg::SkipWaiting {
                scope: self.scope_url.clone(),
                worker_id: self.worker_id,
                request,
            })
            .is_ok()
        {
            self.skip_waiting_requests
                .borrow_mut()
                .insert(request, promise.to_traced());
        } else {
            promise.reject_error(
                cx,
                Error::Operation(Some(
                    "Could not ask the Service Worker manager to skip waiting".into(),
                )),
            );
        }
        promise
    }

    event_handler!(install, GetOninstall, SetOninstall);
    event_handler!(activate, GetOnactivate, SetOnactivate);
    event_handler!(fetch, GetOnfetch, SetOnfetch);

    // https://w3c.github.io/ServiceWorker/#dom-serviceworkerglobalscope-onmessage
    event_handler!(message, GetOnmessage, SetOnmessage);

    // https://w3c.github.io/ServiceWorker/#dom-serviceworkerglobalscope-onmessageerror
    event_handler!(messageerror, GetOnmessageerror, SetOnmessageerror);

    /// <https://cookiestore.spec.whatwg.org/#serviceworkerglobalscope>
    fn CookieStore(&self, cx: &mut JSContext) -> DomRoot<CookieStore> {
        self.cookie_store
            .or_init(|| CookieStore::new(cx, self.upcast::<GlobalScope>()))
    }

    event_handler!(cookiechange, GetOncookiechange, SetOncookiechange);
}

impl HasOrigin for ServiceWorkerGlobalScope {
    fn origin(&self) -> MutableOrigin {
        self.upcast::<WorkerGlobalScope>().origin()
    }
}
