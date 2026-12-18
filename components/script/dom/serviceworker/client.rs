/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::LazyLock;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::jsapi::JSObject;
use js::rust::{CustomAutoRooterGuard, HandleValue};
use script_bindings::error::ErrorResult;
use script_bindings::reflector::Reflector;
use servo_base::generic_channel::GenericSender;
use servo_base::id::{PipelineId, ServiceWorkerId};
use servo_constellation_traits::{
    ServiceWorkerClientFrame, ServiceWorkerMsg, ServiceWorkerWindowClient,
};
use servo_url::ServoUrl;
use uuid::Uuid;

use crate::dom::bindings::codegen::Bindings::ClientBinding::{
    ClientMethods, ClientType, FrameType,
};
use crate::dom::bindings::codegen::Bindings::MessagePortBinding::StructuredSerializeOptions;
use crate::dom::bindings::error::Error;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::str::{DOMString, USVString};
use crate::dom::bindings::structuredclone;

pub(crate) fn client_id(pipeline: PipelineId) -> Uuid {
    static CLIENT_NAMESPACE: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);
    Uuid::new_v5(&CLIENT_NAMESPACE, &u64::from(pipeline).to_be_bytes())
}

#[dom_struct]
pub(crate) struct Client {
    reflector_: Reflector,

    /// <https://w3c.github.io/ServiceWorker/#dfn-service-worker-client-service-worker-client>
    /// Note: client concept implemented via messaging with the service worker manager.
    #[no_trace]
    swmanager_sender: GenericSender<ServiceWorkerMsg>,

    #[no_trace]
    url: ServoUrl,
    #[no_trace]
    scope_url: ServoUrl,
    #[no_trace]
    pipeline_id: PipelineId,

    /// <https://w3c.github.io/ServiceWorker/#dfn-service-worker-client-frame-type>
    frame_type: FrameType,

    #[no_trace]
    worker_id: ServiceWorkerId,
}

impl Client {
    pub(crate) fn new_inherited(
        swmanager_sender: GenericSender<ServiceWorkerMsg>,
        scope_url: ServoUrl,
        info: ServiceWorkerWindowClient,
        worker_id: ServiceWorkerId,
    ) -> Client {
        Client {
            reflector_: Reflector::new(),
            swmanager_sender,
            url: info.url,
            scope_url,
            pipeline_id: info.pipeline_id,
            frame_type: match info.frame {
                ServiceWorkerClientFrame::Auxiliary => FrameType::Auxiliary,
                ServiceWorkerClientFrame::TopLevel => FrameType::Top_level,
                ServiceWorkerClientFrame::Nested => FrameType::Nested,
            },
            worker_id,
        }
    }

    /// <https://w3c.github.io/ServiceWorker/#dom-client-postmessage-message-options>
    fn post_message_impl(
        &self,
        cx: &mut JSContext,
        message: HandleValue,
        transfer: CustomAutoRooterGuard<Vec<*mut JSObject>>,
    ) -> ErrorResult {
        // Step 1: Let contextObject be this.
        // Note: we're passing the worker id in the message to track contextObject.

        // Step 2: Let sourceSettings be the contextObject’s relevant settings object.
        let global = self.reflector_.global();

        // Step 4.5.1: Let origin be sourceSettings’s origin.
        // Note: done here and passing origin along in the message.
        let origin = global.origin();

        let data = structuredclone::write(cx, message, Some(transfer))?;
        self.swmanager_sender
            .send(ServiceWorkerMsg::ForwardWorkerMessage {
                data,
                source: self.worker_id,
                url: self.scope_url.clone(),
                origin: origin.immutable().clone(),
                target: self.pipeline_id,
            })
            .map_err(|_| {
                Error::Type(c"Failed to send message to service worker manager".to_owned())
            })
    }
}

impl ClientMethods<crate::DomTypeHolder> for Client {
    /// <https://w3c.github.io/ServiceWorker/#dom-client-postmessage>
    fn PostMessage(
        &self,
        cx: &mut JSContext,
        message: HandleValue,
        transfer: CustomAutoRooterGuard<Vec<*mut JSObject>>,
    ) -> ErrorResult {
        self.post_message_impl(cx, message, transfer)
    }

    /// <https://w3c.github.io/ServiceWorker/#dom-client-postmessage-message-options>
    fn PostMessage_(
        &self,
        cx: &mut JSContext,
        message: HandleValue,
        options: &StructuredSerializeOptions,
    ) -> ErrorResult {
        auto_root!(&in(cx) let guard =
            options
                .transfer
                .iter()
                .map(|js| js.get())
                .collect::<Vec<_>>());
        self.post_message_impl(cx, message, guard)
    }

    /// <https://w3c.github.io/ServiceWorker/#client-url-attribute>
    fn Url(&self) -> USVString {
        USVString(self.url.as_str().to_owned())
    }

    /// <https://w3c.github.io/ServiceWorker/#client-frametype>
    fn FrameType(&self) -> FrameType {
        self.frame_type
    }

    /// <https://w3c.github.io/ServiceWorker/#client-id>
    fn Id(&self) -> DOMString {
        client_id(self.pipeline_id).to_string().into()
    }

    fn Type(&self) -> ClientType {
        ClientType::Window
    }
}
