/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use embedder_traits::EmbedderMsg;
use embedder_traits::user_contents::{UserScriptDocument, UserScriptSource};
use js::context::JSContext;
use js::conversions::ToJSValConvertible;
use js::jsval::UndefinedValue;
use script_bindings::codegen::GenericBindings::UserScriptPortBinding::UserScriptPortMethods;
use script_bindings::codegen::GenericBindings::WindowBinding::WindowMethods;
use script_bindings::reflector::reflect_dom_object;

use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::eventtarget::EventTarget;
use crate::dom::messageevent::MessageEvent;
use crate::dom::window::Window;

/// Connects a user script with the embedder. Only the script itself gets this object.
#[dom_struct]
pub(crate) struct UserScriptPort {
    eventtarget: EventTarget,
    /// The isolated world of the script, or nothing for the page's own world.
    world: Option<String>,
}

impl UserScriptPort {
    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        world: Option<&str>,
    ) -> DomRoot<UserScriptPort> {
        let port = Box::new(UserScriptPort {
            eventtarget: EventTarget::new_inherited(),
            world: world.map(str::to_owned),
        });
        reflect_dom_object(cx, port, window)
    }

    pub(crate) fn world(&self) -> Option<&str> {
        self.world.as_deref()
    }

    pub(crate) fn receive(&self, cx: &mut JSContext, message: String) {
        let global = self.global();
        rooted!(&in(cx) let mut value = UndefinedValue());
        DOMString::from(message).to_jsval(cx, value.handle_mut());
        let target = self.upcast::<EventTarget>();
        MessageEvent::dispatch_jsval(cx, target, &global, value.handle(), None, None, vec![]);
    }
}

impl UserScriptPortMethods<crate::DomTypeHolder> for UserScriptPort {
    fn PostMessage(&self, message: DOMString) {
        let global = self.global();
        let window = global
            .downcast::<Window>()
            .expect("Exposed on windows only");
        let document = window.Document();
        window.send_to_embedder(EmbedderMsg::UserScriptMessage(
            window.webview_id(),
            UserScriptSource {
                document: UserScriptDocument(window.pipeline_id()),
                world: self.world.clone(),
                url: document.url().into_url(),
                origin: document
                    .origin()
                    .immutable()
                    .ascii_serialization()
                    .into_owned(),
                is_top_level: window.is_top_level(),
            },
            message.to_string(),
        ));
    }

    event_handler!(message, GetOnmessage, SetOnmessage);
}
