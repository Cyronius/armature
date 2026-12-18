/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::reflector::{Reflector, reflect_dom_object};
use script_bindings::root::DomRoot;
use storage_traits::cache_storage::{CacheName, CacheOperation};

use crate::dom::bindings::codegen::Bindings::CacheStorageBinding::{
    CacheStorageMethods, MultiCacheQueryOptions,
};
use crate::dom::bindings::codegen::UnionTypes::RequestOrUSVString;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::str::DOMString;
use crate::dom::globalscope::GlobalScope;
use crate::dom::serviceworker::cache::{cache_query, cache_request, send_operation};
use crate::dom::{Promise, RootedPromise};

#[dom_struct]
pub(crate) struct CacheStorage {
    reflector_: Reflector,
}

impl CacheStorage {
    pub(crate) fn new(cx: &mut JSContext, global: &GlobalScope) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                reflector_: Reflector::new(),
            }),
            global,
        )
    }

    fn named_operation(
        &self,
        cx: &mut JSContext,
        name: DOMString,
        operation: impl FnOnce(CacheName) -> CacheOperation,
    ) -> RootedPromise {
        let global = self.global();
        let promise = Promise::new(cx, &global);
        let name = name.to_utf16(cx.no_gc());
        send_operation(cx, &global, &promise, operation(name), false);
        promise
    }
}

impl CacheStorageMethods<crate::DomTypeHolder> for CacheStorage {
    fn Has(&self, cx: &mut JSContext, cache_name: DOMString) -> RootedPromise {
        let global = self.global();
        let promise = Promise::new(cx, &global);
        let cache_name = cache_name.to_utf16(cx.no_gc());
        send_operation(
            cx,
            &global,
            &promise,
            CacheOperation::Has(cache_name),
            false,
        );
        promise
    }

    fn Open(&self, cx: &mut JSContext, cache_name: DOMString) -> RootedPromise {
        self.named_operation(cx, cache_name, CacheOperation::Open)
    }

    fn Delete(&self, cx: &mut JSContext, cache_name: DOMString) -> RootedPromise {
        self.named_operation(cx, cache_name, CacheOperation::DeleteCache)
    }

    fn Keys(&self, cx: &mut JSContext) -> RootedPromise {
        let global = self.global();
        let promise = Promise::new(cx, &global);
        send_operation(cx, &global, &promise, CacheOperation::Names, false);
        promise
    }

    fn Match(
        &self,
        cx: &mut JSContext,
        request: RequestOrUSVString,
        options: &MultiCacheQueryOptions,
    ) -> RootedPromise {
        let global = self.global();
        let promise = Promise::new(cx, &global);
        let name = options
            .cacheName
            .as_ref()
            .map(|name| name.to_utf16(cx.no_gc()));
        match cache_request(cx, &global, request) {
            Ok(request) => send_operation(
                cx,
                &global,
                &promise,
                CacheOperation::MatchStorage {
                    name,
                    request,
                    options: cache_query(&options.parent),
                },
                true,
            ),
            Err(error) => promise.reject_error(cx, error),
        }
        promise
    }
}
