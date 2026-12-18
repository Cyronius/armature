/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::{HandleObject, MutableHandleValue};
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

use crate::dom::bindings::codegen::Bindings::CookieStoreBinding::ExtendableCookieChangeEvent_Binding::ExtendableCookieChangeEventMethods;
use crate::dom::bindings::codegen::Bindings::CookieStoreBinding::{
    CookieList, ExtendableCookieChangeEventInit,
};
use crate::dom::bindings::codegen::Bindings::ExtendableEventBinding::ExtendableEventMethods;
use crate::dom::bindings::frozenarray::CachedFrozenArray;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::extendableevent::ExtendableEvent;
use crate::dom::globalscope::GlobalScope;
use crate::dom::serviceworkerglobalscope::ServiceWorkerGlobalScope;

/// <https://cookiestore.spec.whatwg.org/#extendablecookiechangeevent>
#[dom_struct]
pub(crate) struct ExtendableCookieChangeEvent {
    event: ExtendableEvent,
    #[ignore_malloc_size_of = "generated WebIDL dictionary"]
    changed: CookieList,
    #[ignore_malloc_size_of = "generated WebIDL dictionary"]
    deleted: CookieList,
    #[ignore_malloc_size_of = "Defined in rust-mozjs"]
    frozen_changed: CachedFrozenArray,
    #[ignore_malloc_size_of = "Defined in rust-mozjs"]
    frozen_deleted: CachedFrozenArray,
}

impl ExtendableCookieChangeEvent {
    fn new_inherited(changed: CookieList, deleted: CookieList) -> ExtendableCookieChangeEvent {
        ExtendableCookieChangeEvent {
            event: ExtendableEvent::new_inherited(),
            changed,
            deleted,
            frozen_changed: CachedFrozenArray::new(),
            frozen_deleted: CachedFrozenArray::new(),
        }
    }

    #[expect(clippy::too_many_arguments)]
    pub(crate) fn new_with_proto(
        cx: &mut JSContext,
        global: &GlobalScope,
        proto: Option<HandleObject>,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
        changed: CookieList,
        deleted: CookieList,
    ) -> DomRoot<ExtendableCookieChangeEvent> {
        let ev = reflect_dom_object_with_proto(
            cx,
            Box::new(ExtendableCookieChangeEvent::new_inherited(changed, deleted)),
            global,
            proto,
        );
        {
            let event = ev.upcast::<Event>();
            event.init_event(type_, bubbles, cancelable);
        }
        ev
    }
}

impl ExtendableCookieChangeEventMethods<crate::DomTypeHolder> for ExtendableCookieChangeEvent {
    /// <https://cookiestore.spec.whatwg.org/#dom-extendablecookiechangeevent-extendablecookiechangeevent>
    fn Constructor(
        cx: &mut JSContext,
        worker: &ServiceWorkerGlobalScope,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &ExtendableCookieChangeEventInit,
    ) -> DomRoot<ExtendableCookieChangeEvent> {
        let global = worker.upcast::<GlobalScope>();
        ExtendableCookieChangeEvent::new_with_proto(
            cx,
            global,
            proto,
            Atom::from(type_),
            init.parent.parent.bubbles,
            init.parent.parent.cancelable,
            init.changed.clone().unwrap_or_default(),
            init.deleted.clone().unwrap_or_default(),
        )
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }

    /// <https://cookiestore.spec.whatwg.org/#dom-extendablecookiechangeevent-changed>
    fn Changed(&self, cx: &mut JSContext, retval: MutableHandleValue) {
        self.frozen_changed
            .get_or_init(cx, || self.changed.clone(), retval);
    }

    /// <https://cookiestore.spec.whatwg.org/#dom-extendablecookiechangeevent-deleted>
    fn Deleted(&self, cx: &mut JSContext, retval: MutableHandleValue) {
        self.frozen_deleted
            .get_or_init(cx, || self.deleted.clone(), retval);
    }
}
