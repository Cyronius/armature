/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};

use dom_struct::dom_struct;
use js::context::JSContext;
use js::realm::CurrentRealm;
use js::rust::{HandleObject, HandleValue};
use script_bindings::cell::DomRefCell;
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::dom::bindings::codegen::Bindings::ExtendableEventBinding::{
    ExtendableEventInit, ExtendableEventMethods,
};
use crate::dom::bindings::error::{Error, ErrorResult, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::eventtarget::EventTarget;
use crate::dom::promise::{Promise, TracedPromise};
use crate::dom::promisenativehandler::{Callback, PromiseNativeHandler};
use crate::dom::serviceworkerglobalscope::ServiceWorkerGlobalScope;
use crate::runtime::job_queue::MicrotaskRunnable;

#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, expect(crown::unrooted_must_root))]
struct LifetimePromiseReaction {
    event: Dom<ExtendableEvent>,
    rejected: bool,
}

impl Callback for LifetimePromiseReaction {
    fn callback(&self, cx: &mut CurrentRealm, _: HandleValue) {
        self.event.global().enqueue_microtask(
            cx,
            Box::new(Self {
                event: self.event.clone(),
                rejected: self.rejected,
            }),
        );
    }
}

impl MicrotaskRunnable for LifetimePromiseReaction {
    fn handler(&self, _: &mut JSContext) {
        let event = &self.event;
        event.rejected.set(event.rejected.get() || self.rejected);
        event.pending_count.set(event.pending_count.get() - 1);
        event.finish_if_inactive();
    }
}

type EventCompletion = Box<dyn FnOnce(bool)>;

// https://w3c.github.io/ServiceWorker/#extendable-event
#[dom_struct]
pub(crate) struct ExtendableEvent {
    event: Event,
    lifetime_promises: DomRefCell<Vec<TracedPromise>>,
    pending_count: Cell<usize>,
    rejected: Cell<bool>,
    #[no_trace]
    #[ignore_malloc_size_of = "Callback sends a lifecycle notification"]
    completion: RefCell<Option<EventCompletion>>,
}

impl ExtendableEvent {
    pub(crate) fn new_inherited() -> ExtendableEvent {
        ExtendableEvent {
            event: Event::new_inherited(),
            lifetime_promises: DomRefCell::new(Vec::new()),
            pending_count: Cell::new(0),
            rejected: Cell::new(false),
            completion: RefCell::new(None),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        worker: &ServiceWorkerGlobalScope,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
    ) -> DomRoot<ExtendableEvent> {
        Self::new_with_proto(cx, worker, None, type_, bubbles, cancelable)
    }

    pub(crate) fn fire(&self, cx: &mut JSContext, target: &EventTarget) {
        self.event.fire(cx, target);
        self.finish_if_inactive();
    }

    pub(crate) fn fire_with_lifetime(
        &self,
        cx: &mut JSContext,
        target: &EventTarget,
        completion: impl FnOnce(bool) + 'static,
    ) {
        *self.completion.borrow_mut() = Some(Box::new(completion));
        self.fire(cx, target);
    }

    fn finish_if_inactive(&self) {
        if self.pending_count.get() != 0 || self.event.dispatching() {
            return;
        }
        if !self.lifetime_promises.borrow().is_empty() {
            self.lifetime_promises.borrow_mut().clear();
            if let Some(worker) = self.global().downcast::<ServiceWorkerGlobalScope>() {
                worker.remove_extendable_event(self);
            }
        }
        if let Some(complete) = self.completion.borrow_mut().take() {
            complete(!self.rejected.get());
        }
    }

    fn new_with_proto(
        cx: &mut JSContext,
        worker: &ServiceWorkerGlobalScope,
        proto: Option<HandleObject>,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
    ) -> DomRoot<ExtendableEvent> {
        let ev = reflect_dom_object_with_proto(
            cx,
            Box::new(ExtendableEvent::new_inherited()),
            worker,
            proto,
        );
        {
            let event = ev.upcast::<Event>();
            event.init_event(type_, bubbles, cancelable);
        }
        ev
    }
}

impl ExtendableEventMethods<crate::DomTypeHolder> for ExtendableEvent {
    /// <https://w3c.github.io/ServiceWorker/#dom-extendableevent-extendableevent>
    fn Constructor(
        cx: &mut JSContext,
        worker: &ServiceWorkerGlobalScope,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &ExtendableEventInit,
    ) -> Fallible<DomRoot<ExtendableEvent>> {
        Ok(ExtendableEvent::new_with_proto(
            cx,
            worker,
            proto,
            Atom::from(type_),
            init.parent.bubbles,
            init.parent.cancelable,
        ))
    }

    /// <https://w3c.github.io/ServiceWorker/#wait-until-method>
    fn WaitUntil(&self, cx: &mut CurrentRealm, promise: &Promise) -> ErrorResult {
        if !self.event.IsTrusted() || (self.pending_count.get() == 0 && !self.event.dispatching()) {
            return Err(Error::InvalidState(None));
        }

        let global = self.global();
        let mut promises = self.lifetime_promises.borrow_mut();
        if promises.is_empty() &&
            let Some(worker) = global.downcast::<ServiceWorkerGlobalScope>()
        {
            worker.add_extendable_event(self);
        }
        promises.push(promise.duplicate(cx).to_traced());
        drop(promises);
        self.pending_count.set(self.pending_count.get() + 1);

        let handler = PromiseNativeHandler::new(
            cx,
            &global,
            Some(Box::new(LifetimePromiseReaction {
                event: Dom::from_ref(self),
                rejected: false,
            })),
            Some(Box::new(LifetimePromiseReaction {
                event: Dom::from_ref(self),
                rejected: true,
            })),
        );
        promise.append_native_handler(cx, &handler);
        Ok(())
    }

    /// <https://dom.spec.whatwg.org/#dom-event-istrusted>
    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
