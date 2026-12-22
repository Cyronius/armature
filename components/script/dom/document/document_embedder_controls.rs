/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg_attr(crown, allow(crown::jscontext_first_arg))]

use std::cell::Cell;
use std::time::Duration;

use embedder_traits::{
    ClipboardAction, ContextMenuAction, ContextMenuElementInformation,
    ContextMenuElementInformationFlags, ContextMenuItem, ContextMenuRequest, EditingAction,
    EmbedderControlId, EmbedderControlRequest, EmbedderControlResponse, EmbedderMsg, WebAuthnError,
    WebAuthnRequest, WebAuthnResponse,
};
use euclid::{Point2D, Rect, Size2D};
use js::context::JSContext;
use js::rust::HandleValue;
use net_traits::CoreResourceMsg;
use net_traits::filemanager_thread::FileManagerThreadMsg;
use rustc_hash::FxHashMap;
use script_bindings::cell::DomRefCell;
use script_bindings::codegen::GenericBindings::HTMLAnchorElementBinding::HTMLAnchorElementMethods;
use script_bindings::codegen::GenericBindings::HTMLImageElementBinding::HTMLImageElementMethods;
use script_bindings::codegen::GenericBindings::HistoryBinding::HistoryMethods;
use script_bindings::codegen::GenericBindings::WindowBinding::WindowMethods;
use script_bindings::inheritance::Castable;
use script_bindings::root::{Dom, DomRoot};
use servo_base::Epoch;
use servo_base::generic_channel::GenericSend;
use servo_url::ServoUrl;
use webrender_api::units::{DeviceIntRect, DevicePoint};

use crate::dom::abort::abortsignal::{AbortAlgorithm, AbortSignal};
use crate::dom::activation::Activatable;
use crate::dom::bindings::trace::NoTrace;
use crate::dom::credentialmanagement::webauthn;
use crate::dom::inputevent::HitTestResult;
use crate::dom::iterators::ShadowIncluding;
use crate::dom::links::htmlhyperlinkelementutils::HyperlinkElementTraits;
use crate::dom::node::{Node, NodeTraits};
use crate::dom::promise::{RootedPromise, TracedPromise};
use crate::dom::types::{
    Element, HTMLAnchorElement, HTMLElement, HTMLImageElement, HTMLInputElement, HTMLSelectElement,
    Window,
};
use crate::event_loop::timers::{OneshotTimerCallback, OneshotTimerHandle};
use crate::messaging::MainThreadScriptMsg;

#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) enum ControlElement {
    Select(Dom<HTMLSelectElement>),
    ColorInput(Dom<HTMLInputElement>),
    FileInput(Dom<HTMLInputElement>),
    Ime(Dom<HTMLElement>),
    ContextMenu(ContextMenuNodes),
}

impl ControlElement {
    fn node(&self) -> &Node {
        match self {
            ControlElement::Select(element) => element.upcast::<Node>(),
            ControlElement::ColorInput(element) => element.upcast::<Node>(),
            ControlElement::FileInput(element) => element.upcast::<Node>(),
            ControlElement::Ime(element) => element.upcast::<Node>(),
            ControlElement::ContextMenu(context_menu_nodes) => &context_menu_nodes.node,
        }
    }
}

impl js::gc::Rootable for ControlElement {}

#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
struct PendingWebAuthn {
    #[no_trace]
    #[ignore_malloc_size_of = "A control identifier"]
    id: EmbedderControlId,
    timer: Option<OneshotTimerHandle>,
    promise: TracedPromise,
    signal: Option<Dom<AbortSignal>>,
    client_data_json: Vec<u8>,
    cred_props: bool,
}

impl js::gc::Rootable for PendingWebAuthn {}

#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) struct DocumentEmbedderControls {
    /// The [`Window`] element for this [`DocumentUserInterfaceElements`].
    window: Dom<Window>,
    /// The id of the next user interface element that the `Document` requests that the
    /// embedder show. This is used to track user interface elements in the API.
    #[no_trace]
    user_interface_element_index: Cell<Epoch>,
    /// A map of visible user interface elements.
    visible_elements: DomRefCell<FxHashMap<NoTrace<Epoch>, ControlElement>>,
    pending_webauthn: DomRefCell<Option<PendingWebAuthn>>,
    #[no_trace]
    #[ignore_malloc_size_of = "A control identifier"]
    passkey_settings: Cell<Option<EmbedderControlId>>,
}

impl DocumentEmbedderControls {
    pub fn new(window: &Window) -> Self {
        Self {
            window: Dom::from_ref(window),
            user_interface_element_index: Default::default(),
            visible_elements: Default::default(),
            pending_webauthn: Default::default(),
            passkey_settings: Cell::new(None),
        }
    }

    /// Generate the next unused [`EmbedderControlId`]. This method is only needed for some older
    /// types of controls that are still being migrated, and it will eventually be removed.
    pub(crate) fn next_control_id(&self) -> EmbedderControlId {
        let index = self.user_interface_element_index.get();
        self.user_interface_element_index.set(index.next());
        EmbedderControlId {
            webview_id: self.window.webview_id(),
            pipeline_id: self.window.pipeline_id(),
            index,
        }
    }

    pub(crate) fn show_webauthn(
        &self,
        cx: &mut JSContext,
        promise: &RootedPromise,
        request: WebAuthnRequest,
        client_data_json: Vec<u8>,
        cred_props: bool,
        signal: Option<&AbortSignal>,
    ) {
        self.cancel_pending_webauthn(cx);
        let id = self.next_control_id();
        if let Some(signal) = signal {
            signal.add(&AbortAlgorithm::WebAuthn {
                document: Dom::from_ref(&*self.window.Document()),
                id,
            });
        }
        let timer = match &request {
            WebAuthnRequest::Credential { timeout_ms, .. } => {
                Some(self.window.as_global_scope().schedule_callback(
                    OneshotTimerCallback::WebAuthnTimeout(id),
                    Duration::from_millis(u64::from(*timeout_ms)),
                ))
            },
            WebAuthnRequest::Setup => None,
        };
        self.pending_webauthn.borrow_mut().replace(PendingWebAuthn {
            id,
            timer,
            promise: promise.to_traced(),
            signal: signal.map(Dom::from_ref),
            client_data_json,
            cred_props,
        });
        self.send_embedder_control_request(
            EmbedderControlRequest::WebAuthn(request),
            id,
            DeviceIntRect::zero(),
        );
    }

    pub(crate) fn show_passkey_settings(&self) {
        if self.passkey_settings.get().is_some() {
            return;
        }
        let id = self.next_control_id();
        self.passkey_settings.set(Some(id));
        self.send_embedder_control_request(
            EmbedderControlRequest::WebAuthn(WebAuthnRequest::Setup),
            id,
            DeviceIntRect::zero(),
        );
    }

    pub(crate) fn abort_webauthn(
        &self,
        cx: &mut JSContext,
        id: EmbedderControlId,
        reason: HandleValue,
    ) {
        self.finish_webauthn(cx, id, Err(WebAuthnError::NotAllowed), Some(reason));
    }

    pub(crate) fn cancel_pending_webauthn(&self, cx: &mut JSContext) {
        if let Some(id) = self.passkey_settings.take() {
            self.window
                .send_to_embedder(EmbedderMsg::HideEmbedderControl(id));
        }
        let id = self
            .pending_webauthn
            .borrow()
            .as_ref()
            .map(|pending| pending.id);
        if let Some(id) = id {
            self.finish_webauthn(cx, id, Err(WebAuthnError::NotAllowed), None);
        }
    }

    pub(crate) fn timeout_webauthn(&self, cx: &mut JSContext, id: EmbedderControlId) {
        self.finish_webauthn(cx, id, Err(WebAuthnError::NotAllowed), None);
    }

    fn finish_webauthn(
        &self,
        cx: &mut JSContext,
        id: EmbedderControlId,
        result: Result<WebAuthnResponse, WebAuthnError>,
        abort_reason: Option<HandleValue>,
    ) {
        if !self
            .pending_webauthn
            .borrow()
            .as_ref()
            .is_some_and(|pending| pending.id == id)
        {
            return;
        }
        rooted!(&in(cx) let pending = self.pending_webauthn.borrow_mut().take());
        let pending = (&*pending)
            .as_ref()
            .expect("matched pending WebAuthn operation");
        if let Some(timer) = pending.timer {
            self.window.as_global_scope().unschedule_callback(timer);
        }
        self.window
            .send_to_embedder(EmbedderMsg::HideEmbedderControl(id));
        let promise = pending.promise.root(cx);
        if let Some(reason) = abort_reason {
            // An abort signal clears its algorithms once it finishes invoking them.
            promise.reject(cx, reason);
        } else {
            if let Some(signal) = &pending.signal {
                signal.remove_webauthn_algorithm(id);
            }
            webauthn::complete(
                cx,
                &self.window.Document(),
                &promise,
                &pending.client_data_json,
                pending.cred_props,
                result,
            );
        }
    }

    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    pub(crate) fn show_embedder_control(
        &self,
        cx: &mut JSContext,
        element: ControlElement,
        request: EmbedderControlRequest,
        point: Option<DevicePoint>,
    ) -> EmbedderControlId {
        let id = self.next_control_id();
        let rect = point
            .map(|point| DeviceIntRect::from_origin_and_size(point.to_i32(), Size2D::zero()))
            .unwrap_or_else(|| {
                let rect = element
                    .node()
                    .upcast::<Node>()
                    .border_box(cx)
                    .unwrap_or_default();

                let rect = Rect::new(
                    Point2D::new(rect.origin.x.to_px(), rect.origin.y.to_px()),
                    Size2D::new(rect.size.width.to_px(), rect.size.height.to_px()),
                );

                // FIXME: This is a CSS pixel rect relative to this frame, we need a DevicePixel rectangle
                // relative to the entire WebView!
                DeviceIntRect::from_untyped(&rect.to_box2d())
            });

        self.visible_elements
            .borrow_mut()
            .insert(id.index.into(), element);

        self.send_embedder_control_request(request, id, rect);
        id
    }

    fn send_embedder_control_request(
        &self,
        request: EmbedderControlRequest,
        id: EmbedderControlId,
        rect: DeviceIntRect,
    ) {
        match request {
            EmbedderControlRequest::SelectElement(..) |
            EmbedderControlRequest::ColorPicker(..) |
            EmbedderControlRequest::InputMethod(..) |
            EmbedderControlRequest::ContextMenu(..) |
            EmbedderControlRequest::WebAuthn(..) => self
                .window
                .send_to_embedder(EmbedderMsg::ShowEmbedderControl(id, rect, request)),
            EmbedderControlRequest::FilePicker(file_picker_request) => {
                let main_thread_sender = self.window.main_thread_script_chan().clone();
                let callback =
                    profile_traits::generic_callback::GenericCallback::new(move |result| {
                        let Ok(embedder_control_response) = result else {
                            return;
                        };
                        if let Err(error) = main_thread_sender.send(
                            MainThreadScriptMsg::ForwardEmbedderControlResponseFromFileManager(
                                id,
                                embedder_control_response,
                            ),
                        ) {
                            warn!("Could not send FileManager response to main thread: {error}")
                        }
                    })
                    .expect("Could not create callback");
                self.window
                    .as_global_scope()
                    .resource_threads()
                    .sender()
                    .send(CoreResourceMsg::ToFileManager(
                        FileManagerThreadMsg::SelectFiles(id, file_picker_request, callback),
                    ))
                    .unwrap();
            },
        }
    }

    pub(crate) fn hide_embedder_control(&self, element: &Element) {
        self.visible_elements
            .borrow_mut()
            .retain(|index, control_element| {
                if control_element.node() != element.upcast() {
                    return true;
                }
                let id = EmbedderControlId {
                    webview_id: self.window.webview_id(),
                    pipeline_id: self.window.pipeline_id(),
                    index: index.0,
                };
                self.window
                    .send_to_embedder(EmbedderMsg::HideEmbedderControl(id));
                false
            });
    }

    pub(crate) fn handle_embedder_control_response(
        &self,
        cx: &mut JSContext,
        id: EmbedderControlId,
        response: EmbedderControlResponse,
    ) {
        assert_eq!(self.window.pipeline_id(), id.pipeline_id);
        assert_eq!(self.window.webview_id(), id.webview_id);

        if let EmbedderControlResponse::WebAuthn(result) = response {
            if self.passkey_settings.get() == Some(id) {
                self.passkey_settings.set(None);
            } else if self.window.Document().is_fully_active() {
                self.finish_webauthn(cx, id, result, None);
            } else {
                self.timeout_webauthn(cx, id);
            }
            return;
        }

        rooted!(&in(cx) let visible_element = self.visible_elements.borrow_mut().remove(&id.index.into()));

        let Some(element) = &*visible_element else {
            return;
        };

        // Never process embedder responses on inactive `Document`s.
        if !element.node().owner_doc().is_active() {
            return;
        }

        match (element, response) {
            (
                ControlElement::Select(select_element),
                EmbedderControlResponse::SelectElement(response),
            ) => {
                select_element.handle_embedder_response(cx, response);
            },
            (
                ControlElement::ColorInput(input_element),
                EmbedderControlResponse::ColorPicker(response),
            ) => {
                input_element.handle_color_picker_response(cx, response);
            },
            (
                ControlElement::FileInput(input_element),
                EmbedderControlResponse::FilePicker(response),
            ) => {
                input_element.handle_file_picker_response(cx, response);
            },
            (
                ControlElement::ContextMenu(context_menu_nodes),
                EmbedderControlResponse::ContextMenu(action),
            ) => {
                context_menu_nodes.handle_context_menu_action(action, cx);
            },
            (_, _) => unreachable!(
                "The response to a form control should always match it's originating type."
            ),
        }
    }

    pub(crate) fn show_context_menu(&self, cx: &mut JSContext, hit_test_result: &HitTestResult) {
        {
            let mut visible_elements = self.visible_elements.borrow_mut();
            visible_elements.retain(|index, control_element| {
                if matches!(control_element, ControlElement::ContextMenu(..)) {
                    let id = EmbedderControlId {
                        webview_id: self.window.webview_id(),
                        pipeline_id: self.window.pipeline_id(),
                        index: index.0,
                    };
                    self.window
                        .send_to_embedder(EmbedderMsg::HideEmbedderControl(id));
                    false
                } else {
                    true
                }
            });
        }

        let mut anchor_element = None;
        let mut image_element = None;
        for node in hit_test_result
            .node
            .inclusive_ancestors(ShadowIncluding::Yes)
        {
            if anchor_element.is_none() &&
                let Some(candidate_anchor_element) = node.downcast::<HTMLAnchorElement>() &&
                candidate_anchor_element.is_instance_activatable()
            {
                anchor_element = Some(DomRoot::from_ref(candidate_anchor_element));
            }

            if image_element.is_none() &&
                let Some(candidate_image_element) = node.downcast::<HTMLImageElement>()
            {
                image_element = Some(DomRoot::from_ref(candidate_image_element))
            }
        }

        let mut info = ContextMenuElementInformation::default();
        let mut items = Vec::new();
        if let Some(anchor_element) = anchor_element.as_ref() {
            info.flags.insert(ContextMenuElementInformationFlags::Link);
            info.link_url = anchor_element
                .full_href_url_for_user_interface()
                .map(ServoUrl::into_url);

            items.extend(vec![
                ContextMenuItem::Item {
                    label: "Open Link in New View".into(),
                    action: ContextMenuAction::OpenLinkInNewWebView,
                    enabled: true,
                },
                ContextMenuItem::Item {
                    label: "Copy Link".into(),
                    action: ContextMenuAction::CopyLink,
                    enabled: true,
                },
                ContextMenuItem::Separator,
            ]);
        }

        if let Some(image_element) = image_element.as_ref() {
            info.flags.insert(ContextMenuElementInformationFlags::Image);
            info.image_url = image_element
                .full_image_url_for_user_interface()
                .map(ServoUrl::into_url);

            items.extend(vec![
                ContextMenuItem::Item {
                    label: "Open Image in New View".into(),
                    action: ContextMenuAction::OpenImageInNewView,
                    enabled: true,
                },
                ContextMenuItem::Item {
                    label: "Copy Image Link".into(),
                    action: ContextMenuAction::CopyImageLink,
                    enabled: true,
                },
                ContextMenuItem::Separator,
            ]);
        }

        let document = self.window.Document();
        let editing_context = document.editing_context(cx.no_gc(), &hit_test_result.node);

        let has_selection = editing_context.has_uncollapsed_selection();
        if has_selection {
            info.flags
                .insert(ContextMenuElementInformationFlags::Selection);
        }

        let can_cut = has_selection && editing_context.cutting_enabled();
        let can_copy = has_selection && editing_context.copying_enabled();
        let can_paste = editing_context.pasting_enabled();
        if can_paste {
            info.flags
                .insert(ContextMenuElementInformationFlags::EditableText);
            items.extend([
                ContextMenuItem::Item {
                    label: "Undo".into(),
                    action: ContextMenuAction::Undo,
                    enabled: editing_context.history_enabled(EditingAction::Undo),
                },
                ContextMenuItem::Item {
                    label: "Redo".into(),
                    action: ContextMenuAction::Redo,
                    enabled: editing_context.history_enabled(EditingAction::Redo),
                },
                ContextMenuItem::Separator,
            ]);
        }
        items.extend(vec![
            ContextMenuItem::Item {
                label: "Cut".into(),
                action: ContextMenuAction::Cut,
                enabled: can_cut,
            },
            ContextMenuItem::Item {
                label: "Copy".into(),
                action: ContextMenuAction::Copy,
                enabled: can_copy,
            },
            ContextMenuItem::Item {
                label: "Paste".into(),
                action: ContextMenuAction::Paste,
                enabled: can_paste,
            },
            ContextMenuItem::Item {
                label: "Select All".into(),
                action: ContextMenuAction::SelectAll,
                enabled: editing_context.has_selectable_text(),
            },
            ContextMenuItem::Separator,
        ]);

        items.extend(vec![
            ContextMenuItem::Item {
                label: "Back".into(),
                action: ContextMenuAction::GoBack,
                enabled: true,
            },
            ContextMenuItem::Item {
                label: "Forward".into(),
                action: ContextMenuAction::GoForward,
                enabled: true,
            },
            ContextMenuItem::Item {
                label: "Reload".into(),
                action: ContextMenuAction::Reload,
                enabled: true,
            },
        ]);

        self.show_embedder_control(
            cx,
            ControlElement::ContextMenu(ContextMenuNodes {
                node: hit_test_result.node.as_traced(),
                anchor_element: anchor_element.map(|element| element.as_traced()),
                image_element: image_element.map(|element| element.as_traced()),
            }),
            EmbedderControlRequest::ContextMenu(ContextMenuRequest {
                element_info: info,
                items,
            }),
            Some(hit_test_result.point_in_frame.cast_unit()),
        );
    }
}

#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) struct ContextMenuNodes {
    /// The node that this menu was triggered on.
    node: Dom<Node>,
    /// The first inclusive ancestor of this node that is an `<a>` if one exists.
    anchor_element: Option<Dom<HTMLAnchorElement>>,
    /// The first inclusive ancestor of this node that is an `<img>` if one exists.
    image_element: Option<Dom<HTMLImageElement>>,
}

impl ContextMenuNodes {
    fn handle_context_menu_action(&self, action: Option<ContextMenuAction>, cx: &mut JSContext) {
        let Some(action) = action else {
            return;
        };

        let window = self.node.owner_window();
        let document = window.Document();
        let set_clipboard_text = |string: String| {
            if string.is_empty() {
                return;
            }
            window.send_to_embedder(EmbedderMsg::SetClipboardText(window.webview_id(), string));
        };

        match action {
            ContextMenuAction::GoBack => {
                let _ = window.History(cx).Back();
            },
            ContextMenuAction::GoForward => {
                let _ = window.History(cx).Forward();
            },
            ContextMenuAction::Reload => {
                window.Location(cx).reload_without_origin_check(cx, &window);
            },
            ContextMenuAction::CopyLink => {
                let Some(anchor_element) = &self.anchor_element else {
                    return;
                };

                let url_string = anchor_element
                    .full_href_url_for_user_interface()
                    .as_ref()
                    .map(ServoUrl::to_string)
                    .unwrap_or_else(|| String::from(anchor_element.Href(cx.no_gc())));
                set_clipboard_text(url_string);
            },
            ContextMenuAction::OpenLinkInNewWebView => {
                let Some(anchor_element) = &self.anchor_element else {
                    return;
                };
                if let Some(url) = anchor_element.full_href_url_for_user_interface() {
                    document.event_handler().open_url_in_new_webview(cx, url);
                };
            },
            ContextMenuAction::CopyImageLink => {
                let Some(image_element) = &self.image_element else {
                    return;
                };
                let url_string = image_element
                    .full_image_url_for_user_interface()
                    .as_ref()
                    .map(ServoUrl::to_string)
                    .unwrap_or_else(|| String::from(image_element.CurrentSrc()));
                set_clipboard_text(url_string);
            },
            ContextMenuAction::OpenImageInNewView => {
                let Some(image_element) = &self.image_element else {
                    return;
                };
                if let Some(url) = image_element.full_image_url_for_user_interface() {
                    document.event_handler().open_url_in_new_webview(cx, url);
                }
            },
            ContextMenuAction::Undo | ContextMenuAction::Redo => {
                let editing_context = document.editing_context(cx.no_gc(), &self.node);
                let edit = if matches!(action, ContextMenuAction::Undo) {
                    EditingAction::Undo
                } else {
                    EditingAction::Redo
                };
                editing_context.perform_editing_action(cx, edit);
            },
            ContextMenuAction::Cut => {
                let editing_context = document.editing_context(cx.no_gc(), &self.node);
                document.handle_clipboard_action(cx, &editing_context, ClipboardAction::Cut);
            },
            ContextMenuAction::Copy => {
                let editing_context = document.editing_context(cx.no_gc(), &self.node);
                document.handle_clipboard_action(cx, &editing_context, ClipboardAction::Copy);
            },
            ContextMenuAction::Paste => {
                let editing_context = document.editing_context(cx.no_gc(), &self.node);
                document.handle_clipboard_action(cx, &editing_context, ClipboardAction::Paste);
            },
            ContextMenuAction::SelectAll => {
                let editing_context = document.editing_context(cx.no_gc(), &self.node);
                editing_context.select_all(cx);
            },
        }
    }
}
