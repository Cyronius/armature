/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Isolated worlds: scripts that share the DOM with a page, but no JavaScript object.
//!
//! See `docs/armature/isolated-worlds.md`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::Mutex;

use js::context::{JSContext, RawJSContext};
use js::gc::{HandleObject, MutableHandleObject};
use js::glue::{GetCrossCompartmentWrapper, WrapperNew};
use js::jsapi::{
    Compartment, GCContext, HandleObject as RawHandleObject, Heap, IsSystemCompartment,
    IsWindowProxy, JS_GetCompartmentPrivate, JS_SetCompartmentPrivate, JSClass, JSClassOps,
    JSObject, JSTracer, JSWrapObjectCallbacks, MutableHandleObject as RawMutableHandleObject,
    ToWindowIfWindowProxy,
};
use js::jsval::{ObjectValue, UndefinedValue};
use js::panic::wrap_panic;
use js::realm::AutoRealm;
use js::rooted;
use js::rust::wrappers2::{
    GetArrayLength, IsArrayObject, JS_ClearPendingException, JS_GetElement, JS_IsExceptionPending,
    JS_NewDeadWrapper, JS_SetElement, JS_SetWrapObjectCallbacks, JS_StructuredClone, JS_WrapValue,
    NewArrayObject1,
};
use js::rust::{
    HandleValue, MutableHandleValue, get_context_realm, get_object_realm, try_to_outerize_object,
};

use crate::codegen::PrototypeList;
use crate::conversions::{get_dom_class, private_from_object};
use crate::finalize::do_finalize_global;
use crate::trace::trace_object;
use crate::utils::DOMJSClass;

/// Identifies one world of one window. The page itself is in world 0.
pub type WorldKey = usize;

pub const PAGE_WORLD: WorldKey = 0;

pub(crate) type WrapInWorld =
    unsafe fn(&mut JSContext, HandleObject, *const c_void, MutableHandleObject);

/// The JavaScript objects that stand for one DOM object.
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
struct Reflectors {
    primary: Box<Heap<*mut JSObject>>,
    others: Vec<(WorldKey, Box<Heap<*mut JSObject>>)>,
}

thread_local! {
    /// Whether this thread ever had a world, so that pages without one do not pay for a lookup.
    static IN_USE: Cell<bool> = const { Cell::new(false) };
    static LAST_KEY: Cell<WorldKey> = const { Cell::new(PAGE_WORLD) };
    static REFLECTORS: RefCell<HashMap<*const c_void, Reflectors>> = RefCell::default();
}

static WRAP_CALLBACKS: JSWrapObjectCallbacks = JSWrapObjectCallbacks {
    wrap: Some(wrap_across_compartments),
    preWrap: Some(pre_wrap),
};

pub fn init_wrap_callbacks(cx: &JSContext) {
    unsafe { JS_SetWrapObjectCallbacks(cx, &WRAP_CALLBACKS) };
}

unsafe fn compartment_of(object: *mut JSObject) -> *mut Compartment {
    // A realm starts with a pointer to its compartment (JS::shadow::Realm).
    unsafe { *(get_object_realm(object) as *const *mut Compartment) }
}

unsafe fn world_of_compartment(compartment: *mut Compartment) -> WorldKey {
    unsafe { JS_GetCompartmentPrivate(compartment) as WorldKey }
}

pub(crate) unsafe fn is_world_compartment(compartment: *mut Compartment) -> bool {
    unsafe { world_of_compartment(compartment) != PAGE_WORLD }
}

pub(crate) unsafe fn world_of_object(object: *mut JSObject) -> WorldKey {
    unsafe { world_of_compartment(compartment_of(object)) }
}

/// Whether the current realm belongs to an isolated world.
pub fn in_isolated_world(cx: &JSContext) -> bool {
    if !IN_USE.get() {
        return false;
    }
    let realm = unsafe { get_context_realm(cx.raw_cx_no_gc()) };
    !realm.is_null() && unsafe { is_world_compartment(*(realm as *const *mut Compartment)) }
}

/// # Safety
/// `object` must point to a valid object.
pub unsafe fn is_in_current_compartment(cx: &JSContext, object: *mut JSObject) -> bool {
    unsafe {
        let realm = get_context_realm(cx.raw_cx_no_gc());
        *(realm as *const *mut Compartment) == compartment_of(object)
    }
}

/// The key for a world that [`mark_world`] and [`remember`] will make known.
pub(crate) fn next_key() -> WorldKey {
    IN_USE.set(true);
    LAST_KEY.set(LAST_KEY.get() + 1);
    LAST_KEY.get()
}

pub(crate) unsafe fn mark_world(global: *mut JSObject, key: WorldKey) {
    unsafe { JS_SetCompartmentPrivate(compartment_of(global), key as *mut c_void) };
}

pub(crate) fn remember(
    raw: *const c_void,
    primary: *mut JSObject,
    key: WorldKey,
    object: *mut JSObject,
) {
    REFLECTORS.with_borrow_mut(|reflectors| {
        reflectors
            .entry(raw)
            .or_insert_with(|| Reflectors {
                primary: Heap::boxed(primary),
                others: Vec::new(),
            })
            .others
            .push((key, Heap::boxed(object)));
    });
}

/// The object that stands for a DOM object in a world, or null.
pub fn reflector_in_world(raw: *const c_void, key: WorldKey) -> *mut JSObject {
    REFLECTORS.with_borrow(|reflectors| {
        let Some(known) = reflectors.get(&raw) else {
            return ptr::null_mut();
        };
        if key == PAGE_WORLD {
            return known.primary.get();
        }
        known
            .others
            .iter()
            .find(|(world, _)| *world == key)
            .map_or(ptr::null_mut(), |(_, object)| object.get())
    })
}

/// All objects of one DOM object live as long as any of them.
pub(crate) unsafe fn trace_reflectors(tracer: *mut JSTracer, raw: *const c_void) {
    if !IN_USE.get() {
        return;
    }
    REFLECTORS.with_borrow(|reflectors| {
        let Some(known) = reflectors.get(&raw) else {
            return;
        };
        unsafe {
            trace_object(tracer, "page reflector", &known.primary);
            for (_, object) in &known.others {
                trace_object(tracer, "world reflector", object);
            }
        }
    });
}

/// Called when the page's object of a DOM object is finalized, which also frees the DOM object.
pub(crate) fn forget_reflectors(raw: *const c_void) {
    if IN_USE.get() {
        REFLECTORS.with_borrow_mut(|reflectors| reflectors.remove(&raw));
    }
}

pub(crate) unsafe fn finalize_world_global(object: *mut JSObject) {
    unsafe { do_finalize_global(object) };
}

/// A copy of a class for objects that do not own their DOM object.
pub(crate) fn world_class(
    class: &'static DOMJSClass,
    finalize: unsafe extern "C" fn(*mut GCContext, *mut JSObject),
) -> &'static JSClass {
    static CLASSES: Mutex<Option<HashMap<usize, &'static DOMJSClass>>> = Mutex::new(None);
    let mut classes = CLASSES.lock().unwrap();
    let copy = classes
        .get_or_insert_default()
        .entry(class as *const DOMJSClass as usize)
        .or_insert_with(|| {
            let mut copy = *class;
            let hooks = JSClassOps {
                finalize: Some(finalize),
                ..unsafe { *class.base.cOps }
            };
            copy.base.cOps = Box::leak(Box::new(hooks));
            Box::leak(Box::new(copy))
        });
    &copy.base
}

/// The class for DOM objects in the realm of a global object.
pub(crate) unsafe fn class_for(
    global: HandleObject,
    class: &'static DOMJSClass,
    finalize: unsafe extern "C" fn(*mut GCContext, *mut JSObject),
) -> *const JSClass {
    if unsafe { world_of_object(global.get()) } == PAGE_WORLD {
        &class.base
    } else {
        world_class(class, finalize)
    }
}

/// The same as [`world_class`] for DOM objects that are proxies.
pub(crate) fn world_proxy_handler(
    class: *const c_void,
    create: impl FnOnce() -> *const c_void,
) -> *const c_void {
    static HANDLERS: Mutex<Option<HashMap<usize, usize>>> = Mutex::new(None);
    let mut handlers = HANDLERS.lock().unwrap();
    *handlers
        .get_or_insert_default()
        .entry(class as usize)
        .or_insert_with(|| create() as usize) as *const c_void
}

unsafe extern "C" fn wrap_across_compartments(
    cx: *mut RawJSContext,
    _existing: RawHandleObject,
    object: RawHandleObject,
) -> *mut JSObject {
    unsafe { WrapperNew(cx, object, GetCrossCompartmentWrapper(), ptr::null()) }
}

/// Every object that goes to another compartment passes here first. An object that leaves or
/// enters a world is replaced by one of the target's own, so no wrapper ever joins two worlds.
unsafe extern "C" fn pre_wrap(
    cx: *mut RawJSContext,
    scope: RawHandleObject,
    _original: RawHandleObject,
    object: RawHandleObject,
    _passed: RawHandleObject,
    result: RawMutableHandleObject,
) {
    if !IN_USE.get() {
        result.set(object.get());
        return;
    }
    wrap_panic(&mut || unsafe {
        let mut cx = JSContext::from_ptr(NonNull::new(cx).unwrap());
        let cx = &mut cx;
        let scope = HandleObject::from_raw(scope);
        // The engine passes one location as both the object and the result.
        rooted!(&in(cx) let object = object.get());
        let object = object.handle();
        let mut result = MutableHandleObject::from_raw(result);
        let source = world_of_object(object.get());
        let target = world_of_object(scope.get());
        // The debugger's own compartment may look at everything.
        if source == target ||
            (target == PAGE_WORLD && IsSystemCompartment(compartment_of(scope.get())))
        {
            result.set(object.get());
            return;
        }
        if translate(cx, scope, object, target, result.reborrow()) {
            return;
        }
        // A page gets no data of a world, except through functions such as postMessage.
        if source != PAGE_WORLD || !clone_data(cx, object, result.reborrow()) {
            result.set(JS_NewDeadWrapper(cx, ptr::null_mut()));
        }
    })
}

/// Find or make the object for the same DOM object in the target world.
unsafe fn translate(
    cx: &mut JSContext,
    scope: HandleObject,
    object: HandleObject,
    target: WorldKey,
    mut result: MutableHandleObject,
) -> bool {
    unsafe {
        if IsWindowProxy(object.get()) {
            // A world knows only its own window.
            let window = ToWindowIfWindowProxy(object.get());
            if get_dom_class(window).is_err() ||
                private_from_object(window) != private_from_object(scope.get())
            {
                return false;
            }
            result.set(scope.get());
            return true;
        }
        let Ok(class) = get_dom_class(object.get()) else {
            return false;
        };
        let raw = private_from_object(object.get());
        if raw.is_null() {
            return false;
        }
        result.set(reflector_in_world(raw, target));
        if !result.is_null() {
            if target == PAGE_WORLD {
                try_to_outerize_object(result);
            }
            return true;
        }
        // The page would run the constructors that a world registers.
        if class.interface_chain[class.depth as usize] == PrototypeList::ID::CustomElementRegistry {
            return false;
        }
        let Some(wrap) = class.wrap_in_world else {
            return false;
        };
        let source = world_of_object(object.get());
        wrap(cx, scope, raw, result.reborrow());
        let primary = if source == PAGE_WORLD {
            object.get()
        } else {
            reflector_in_world(raw, PAGE_WORLD)
        };
        remember(raw, primary, target, result.get());
        true
    }
}

unsafe fn stands_for_dom_object(object: *mut JSObject) -> bool {
    unsafe { IsWindowProxy(object) || get_dom_class(object).is_ok() }
}

/// Copy plain data of the page, such as `event.data`, to the current realm. Functions and other
/// objects that only work in their own world make this fail.
unsafe fn clone_data(
    cx: &mut JSContext,
    object: HandleObject,
    mut result: MutableHandleObject,
) -> bool {
    unsafe {
        if stands_for_dom_object(object.get()) || JS_IsExceptionPending(cx) {
            return false;
        }
        rooted!(&in(cx) let value = ObjectValue(object.get()));
        rooted!(&in(cx) let mut copy = UndefinedValue());
        if structured_clone(cx, value.handle(), copy.handle_mut()) {
            result.set(copy.to_object());
            return true;
        }
        copy_array(cx, value.handle(), result)
    }
}

unsafe fn structured_clone(
    cx: &mut JSContext,
    value: HandleValue,
    copy: MutableHandleValue,
) -> bool {
    unsafe {
        let cloned = JS_StructuredClone(cx, value, copy, ptr::null(), ptr::null_mut());
        if !cloned {
            JS_ClearPendingException(cx);
        }
        cloned
    }
}

/// Copy an array whose items are not all plain data, such as the DOM objects of `event.ports`.
unsafe fn copy_array(
    cx: &mut JSContext,
    value: HandleValue,
    mut result: MutableHandleObject,
) -> bool {
    const MOST_ITEMS: u32 = 10_000;
    unsafe {
        rooted!(&in(cx) let array = value.to_object());
        let (mut is_array, mut length) = (false, 0);
        {
            let mut realm = AutoRealm::new_from_handle(cx, array.handle());
            if !IsArrayObject(&mut realm, value, &mut is_array) ||
                !is_array ||
                !GetArrayLength(&mut realm, array.handle(), &mut length) ||
                length > MOST_ITEMS
            {
                JS_ClearPendingException(&realm);
                return false;
            }
        }
        rooted!(&in(cx) let copy = NewArrayObject1(cx, length as usize));
        if copy.is_null() {
            return false;
        }
        rooted!(&in(cx) let mut item = UndefinedValue());
        for index in 0..length {
            let read = {
                let mut realm = AutoRealm::new_from_handle(cx, array.handle());
                JS_GetElement(&mut realm, array.handle(), index, item.handle_mut())
            };
            // Only one level is taken apart, as nested arrays could cost exponential time.
            rooted!(&in(cx) let mut new_item = item.get());
            let copied = read &&
                if item.is_object() && !stands_for_dom_object(item.to_object()) {
                    structured_clone(cx, item.handle(), new_item.handle_mut())
                } else {
                    JS_WrapValue(cx, new_item.handle_mut())
                };
            if !copied || !JS_SetElement(cx, copy.handle(), index, new_item.handle()) {
                JS_ClearPendingException(cx);
                return false;
            }
        }
        result.set(copy.get());
        true
    }
}
