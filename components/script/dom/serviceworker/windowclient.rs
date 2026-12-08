/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::codegen::GenericBindings::WindowClientBinding::WindowClientMethods;
use script_bindings::reflector::reflect_dom_object;
use script_bindings::root::DomRoot;
use script_bindings::str::USVString;
use servo_base::generic_channel::GenericSender;
use servo_base::id::ServiceWorkerId;
use servo_constellation_traits::{ServiceWorkerMsg, ServiceWorkerWindowClient};
use servo_url::ServoUrl;

use crate::dom::bindings::codegen::Bindings::DocumentBinding::DocumentVisibilityState;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::client::Client;
use crate::dom::globalscope::GlobalScope;
use crate::dom::promise::{Promise, RootedPromise};

#[dom_struct]
pub(crate) struct WindowClient {
    client: Client,
    visible: bool,
    focused: bool,
}

impl WindowClient {
    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        sender: GenericSender<ServiceWorkerMsg>,
        scope: ServoUrl,
        worker: ServiceWorkerId,
        info: ServiceWorkerWindowClient,
    ) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                visible: info.visible,
                focused: info.focused,
                client: Client::new_inherited(sender, scope, info, worker),
            }),
            global,
        )
    }
}

impl WindowClientMethods<crate::DomTypeHolder> for WindowClient {
    fn VisibilityState(&self) -> DocumentVisibilityState {
        if self.visible {
            DocumentVisibilityState::Visible
        } else {
            DocumentVisibilityState::Hidden
        }
    }

    fn Focused(&self) -> bool {
        self.focused
    }

    /// <https://w3c.github.io/ServiceWorker/#dom-windowclient-focus>
    fn Focus(&self, cx: &mut JSContext) -> RootedPromise {
        // TODO: Implement
        Promise::new(cx, &self.global())
    }

    /// <https://w3c.github.io/ServiceWorker/#dom-windowclient-navigate>
    fn Navigate(&self, cx: &mut JSContext, _url: USVString) -> RootedPromise {
        // TODO: Implement
        Promise::new(cx, &self.global())
    }
}
