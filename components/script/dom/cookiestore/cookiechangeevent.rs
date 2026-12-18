/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::{HandleObject, MutableHandleValue};
use script_bindings::reflector::reflect_dom_object_with_proto;
use stylo_atoms::Atom;

// The `changed` and `deleted` attributes are `FrozenArray<CookieListItem>` in
// the IDL, but our codegen does not support FrozenArray yet, so they are declared
// as `any` in the IDL and materialized as cached frozen arrays here, following
// the ClipboardChangeEvent pattern.
use crate::dom::bindings::codegen::Bindings::CookieStoreBinding::CookieChangeEvent_Binding::CookieChangeEventMethods;
use crate::dom::bindings::codegen::Bindings::CookieStoreBinding::{
    CookieChangeEventInit, CookieList,
};
use crate::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::dom::bindings::frozenarray::CachedFrozenArray;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::event::Event;
use crate::dom::window::Window;

/// <https://cookiestore.spec.whatwg.org/#cookiechangeevent>
#[dom_struct]
pub(crate) struct CookieChangeEvent {
    event: Event,
    #[ignore_malloc_size_of = "generated WebIDL dictionary"]
    changed: CookieList,
    #[ignore_malloc_size_of = "generated WebIDL dictionary"]
    deleted: CookieList,
    #[ignore_malloc_size_of = "Defined in rust-mozjs"]
    frozen_changed: CachedFrozenArray,
    #[ignore_malloc_size_of = "Defined in rust-mozjs"]
    frozen_deleted: CachedFrozenArray,
}

impl CookieChangeEvent {
    fn new_inherited(changed: CookieList, deleted: CookieList) -> CookieChangeEvent {
        CookieChangeEvent {
            event: Event::new_inherited(),
            changed,
            deleted,
            frozen_changed: CachedFrozenArray::new(),
            frozen_deleted: CachedFrozenArray::new(),
        }
    }

    #[expect(clippy::too_many_arguments)]
    pub(crate) fn new_with_proto(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
        changed: CookieList,
        deleted: CookieList,
    ) -> DomRoot<CookieChangeEvent> {
        let ev = reflect_dom_object_with_proto(
            cx,
            Box::new(CookieChangeEvent::new_inherited(changed, deleted)),
            window,
            proto,
        );
        {
            let event = ev.upcast::<Event>();
            event.init_event(type_, bubbles, cancelable);
        }
        ev
    }
}

impl CookieChangeEventMethods<crate::DomTypeHolder> for CookieChangeEvent {
    /// <https://cookiestore.spec.whatwg.org/#dom-cookiechangeevent-cookiechangeevent>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &CookieChangeEventInit,
    ) -> DomRoot<CookieChangeEvent> {
        CookieChangeEvent::new_with_proto(
            cx,
            window,
            proto,
            Atom::from(type_),
            init.parent.bubbles,
            init.parent.cancelable,
            init.changed.clone().unwrap_or_default(),
            init.deleted.clone().unwrap_or_default(),
        )
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }

    /// <https://cookiestore.spec.whatwg.org/#dom-cookiechangeevent-changed>
    fn Changed(&self, cx: &mut JSContext, retval: MutableHandleValue) {
        self.frozen_changed
            .get_or_init(cx, || self.changed.clone(), retval);
    }

    /// <https://cookiestore.spec.whatwg.org/#dom-cookiechangeevent-deleted>
    fn Deleted(&self, cx: &mut JSContext, retval: MutableHandleValue) {
        self.frozen_deleted
            .get_or_init(cx, || self.deleted.clone(), retval);
    }
}
