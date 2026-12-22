/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::default::Default;

use dom_struct::dom_struct;
use html5ever::{LocalName, Prefix, local_name};
use js::context::{JSContext, NoGC};
use js::rust::HandleObject;
use net_traits::blob_url_store::UrlWithBlobClaim;
use script_bindings::cell::DomRefCell;
use style::attr::AttrValue;
use stylo_atoms::Atom;
use stylo_dom::ElementState;

use crate::dom::activation::Activatable;
use crate::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::dom::bindings::codegen::Bindings::HTMLAnchorElementBinding::HTMLAnchorElementMethods;
use crate::dom::bindings::codegen::Bindings::MouseEventBinding::MouseEventMethods;
use crate::dom::bindings::codegen::Bindings::NodeBinding::NodeMethods;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::{DomRoot, MutNullableDom};
use crate::dom::bindings::str::{DOMString, USVString};
use crate::dom::document::Document;
use crate::dom::domtokenlist::DOMTokenList;
use crate::dom::element::attributes::storage::AttrRef;
use crate::dom::element::{AttributeMutation, Element, reflect_referrer_policy_attribute};
use crate::dom::event::Event;
use crate::dom::eventtarget::EventTarget;
use crate::dom::html::htmlelement::HTMLElement;
use crate::dom::html::htmlimageelement::HTMLImageElement;
use crate::dom::html::links::htmlhyperlinkelementutils::{
    HyperlinkElement, HyperlinkElementTraits,
};
use crate::dom::html::links::relations::{LinkRelations, follow_hyperlink};
use crate::dom::mouseevent::MouseEvent;
use crate::dom::node::virtualmethods::VirtualMethods;
use crate::dom::node::{Node, NodeDamage, NodeTraits};
use crate::dom::performanceresourcetiming::InitiatorType;
use crate::fetch::fetch::RequestWithGlobalScope;

#[dom_struct]
pub(crate) struct HTMLAnchorElement {
    htmlelement: HTMLElement,
    rel_list: MutNullableDom<DOMTokenList>,
    #[no_trace]
    relations: Cell<LinkRelations>,
    #[no_trace]
    url: DomRefCell<Option<UrlWithBlobClaim>>,
}

impl HTMLAnchorElement {
    /// Give feedback on this particular link. Never query the history database,
    /// or decorate arbitrary URLs supplied by script. Explicit tab recovery
    /// matches the original document and anchor before restoring this cue.
    pub(crate) fn mark_followed(&self, no_gc: &NoGC) {
        let element = self.upcast::<Element>();
        if element.state().contains(ElementState::VISITED) ||
            !self
                .full_href_url_for_user_interface()
                .is_some_and(|url| matches!(url.scheme(), "http" | "https" | "file"))
        {
            return;
        }
        self.owner_document().note_followed_link();
        element.set_state(no_gc, ElementState::UNVISITED, false);
        element.set_state(no_gc, ElementState::VISITED, true);
        element.restyle(no_gc, NodeDamage::Other);
    }

    fn reset_link_state(&self, no_gc: &NoGC, has_href: bool) {
        let element = self.upcast::<Element>();
        let followed = element.state().contains(ElementState::VISITED);
        // The link can name the very document that is displaying it. The
        // resolved URL is already available here. Compare it exactly, including
        // the fragment, without consulting or populating browsing history.
        let current = has_href &&
            self.url.borrow().as_ref().is_some_and(|url| {
                matches!(url.scheme(), "http" | "https" | "file") &&
                    url.as_str() == self.owner_document().url().as_str()
            });
        element.set_state(no_gc, ElementState::VISITED, current);
        element.set_state(no_gc, ElementState::UNVISITED, has_href && !current);
        if followed != current && self.upcast::<Node>().is_connected() {
            element.restyle(no_gc, NodeDamage::Other);
        }
    }

    /// <https://html.spec.whatwg.org/multipage/#downloading-hyperlinks>
    ///
    /// The response is fetched but not kept, as there is no place to save it to.
    fn download_the_hyperlink(&self, element: &Element) {
        let document = element.upcast::<Node>().owner_doc();
        // A sandboxed document without `allow-downloads` cannot download.
        if document
            .creation_sandboxing_flag_set_considering_parent_iframe()
            .contains(content_security_policy::sandboxing_directive::SandboxingFlagSet::SANDBOXED_DOWNLOADS_BROWSING_CONTEXT_FLAG)
        {
            return;
        }
        let Some(href) = element.get_attribute_string_value(&local_name!("href")) else {
            return;
        };
        let Ok(url) = document.encoding_parse_a_url(&href) else {
            return;
        };
        let global = element.upcast::<Node>().owner_global();
        let request = net_traits::request::RequestBuilder::new(
            None,
            net_traits::blob_url_store::UrlWithBlobClaim::from_url_without_having_claimed_blob(
                url.clone(),
            ),
            global.get_referrer(),
        )
        .mode(net_traits::request::RequestMode::NoCors)
        .destination(net_traits::request::Destination::None)
        .with_global_scope(&global)
        .credentials_mode(net_traits::request::CredentialsMode::Include);
        global.fetch(
            request,
            crate::dom::navigator::BeaconFetchListener {
                url,
                initiator_type: InitiatorType::Beacon,
            },
            global.task_manager().networking_task_source().into(),
        );
    }

    fn new_inherited(
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
    ) -> HTMLAnchorElement {
        HTMLAnchorElement {
            htmlelement: HTMLElement::new_inherited(local_name, prefix, document),
            rel_list: Default::default(),
            relations: Cell::new(LinkRelations::empty()),
            url: DomRefCell::new(None),
        }
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
        proto: Option<HandleObject>,
    ) -> DomRoot<HTMLAnchorElement> {
        Node::reflect_node_with_proto(
            cx,
            Box::new(HTMLAnchorElement::new_inherited(
                local_name, prefix, document,
            )),
            document,
            proto,
        )
    }
}

impl HyperlinkElement for HTMLAnchorElement {
    fn get_url(&self) -> &DomRefCell<Option<UrlWithBlobClaim>> {
        &self.url
    }
}

impl VirtualMethods for HTMLAnchorElement {
    fn super_type(&self) -> Option<&dyn VirtualMethods> {
        Some(self.upcast::<HTMLElement>() as &dyn VirtualMethods)
    }

    fn parse_plain_attribute(&self, name: &LocalName, value: DOMString) -> AttrValue {
        match name {
            &local_name!("rel") => AttrValue::from_serialized_tokenlist(value.into()),
            _ => self
                .super_type()
                .unwrap()
                .parse_plain_attribute(name, value),
        }
    }

    fn adopting_steps(&self, cx: &mut JSContext, old_doc: &Document) {
        self.super_type().unwrap().adopting_steps(cx, old_doc);
        self.set_url(cx.no_gc());
        self.reset_link_state(
            cx.no_gc(),
            self.upcast::<Element>().has_attribute(&local_name!("href")),
        );
    }

    fn attribute_mutated(
        &self,
        cx: &mut js::context::JSContext,
        attr: AttrRef<'_>,
        mutation: AttributeMutation,
    ) {
        self.super_type()
            .unwrap()
            .attribute_mutated(cx, attr, mutation);

        self.attribute_mutated_for_hyperlinks(cx.no_gc(), attr, mutation);

        // https://html.spec.whatwg.org/multipage/#introduction-2
        // > Similarly, for a and area elements with an href attribute and a rel attribute,
        // > links must be created for the keywords of the rel attribute
        // > as defined for those keywords in the link types section.
        match *attr.local_name() {
            local_name!("href") => self.reset_link_state(cx.no_gc(), !mutation.is_removal()),
            local_name!("rel") | local_name!("rev") => {
                self.relations
                    .set(LinkRelations::for_element(self.upcast()));
            },
            _ => {},
        }
    }
}

impl HTMLAnchorElementMethods<crate::DomTypeHolder> for HTMLAnchorElement {
    // <https://html.spec.whatwg.org/multipage/#dom-a-download>
    make_getter!(Download, "download");

    // <https://html.spec.whatwg.org/multipage/#dom-a-download>
    make_setter!(SetDownload, "download");

    // <https://html.spec.whatwg.org/multipage/#dom-a-ping>
    make_usv_getter!(Ping, "ping");

    // <https://html.spec.whatwg.org/multipage/#dom-a-ping>
    make_usv_setter!(SetPing, "ping");

    /// <https://html.spec.whatwg.org/multipage/#dom-a-text>
    fn Text(&self) -> DOMString {
        self.upcast::<Node>().GetTextContent().unwrap()
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-a-text>
    fn SetText(&self, cx: &mut JSContext, value: DOMString) {
        self.upcast::<Node>()
            .set_text_content_for_element(cx, Some(value))
    }

    // https://html.spec.whatwg.org/multipage/#dom-a-rel
    make_getter!(Rel, "rel");

    /// <https://html.spec.whatwg.org/multipage/#dom-a-rel>
    fn SetRel(&self, cx: &mut JSContext, rel: DOMString) {
        self.upcast::<Element>()
            .set_tokenlist_attribute(cx, &local_name!("rel"), rel);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-a-rellist>
    fn RelList(&self, cx: &mut JSContext) -> DomRoot<DOMTokenList> {
        self.rel_list.or_init(|| {
            DOMTokenList::new(
                cx,
                self.upcast(),
                &local_name!("rel"),
                Some(vec![
                    Atom::from("noopener"),
                    Atom::from("noreferrer"),
                    Atom::from("opener"),
                ]),
            )
        })
    }

    // https://html.spec.whatwg.org/multipage/#dom-a-hreflang
    make_getter!(Hreflang, "hreflang");

    // https://html.spec.whatwg.org/multipage/#dom-a-hreflang
    make_setter!(SetHreflang, "hreflang");

    // https://html.spec.whatwg.org/multipage/#dom-a-type
    make_getter!(Type, "type");

    // https://html.spec.whatwg.org/multipage/#dom-a-type
    make_setter!(SetType, "type");

    // https://html.spec.whatwg.org/multipage/#dom-a-coords
    make_getter!(Coords, "coords");

    // https://html.spec.whatwg.org/multipage/#dom-a-coords
    make_setter!(SetCoords, "coords");

    // https://html.spec.whatwg.org/multipage/#dom-a-charset
    make_getter!(Charset, "charset");

    // https://html.spec.whatwg.org/multipage/#dom-a-charset
    make_setter!(SetCharset, "charset");

    // https://html.spec.whatwg.org/multipage/#dom-a-name
    make_getter!(Name, "name");

    // https://html.spec.whatwg.org/multipage/#dom-a-name
    make_atomic_setter!(SetName, "name");

    // https://html.spec.whatwg.org/multipage/#dom-a-rev
    make_getter!(Rev, "rev");

    // https://html.spec.whatwg.org/multipage/#dom-a-rev
    make_setter!(SetRev, "rev");

    // https://html.spec.whatwg.org/multipage/#dom-a-shape
    make_getter!(Shape, "shape");

    // https://html.spec.whatwg.org/multipage/#dom-a-shape
    make_setter!(SetShape, "shape");

    // https://html.spec.whatwg.org/multipage/#attr-hyperlink-target
    make_getter!(Target, "target");

    // https://html.spec.whatwg.org/multipage/#attr-hyperlink-target
    make_setter!(SetTarget, "target");

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-href>
    fn Href(&self, no_gc: &NoGC) -> USVString {
        self.get_href(no_gc)
    }

    // https://html.spec.whatwg.org/multipage/#dom-hyperlink-href
    make_url_setter!(SetHref, "href");

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-origin>
    fn Origin(&self, no_gc: &NoGC) -> USVString {
        self.get_origin(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-protocol>
    fn Protocol(&self, no_gc: &NoGC) -> USVString {
        self.get_protocol(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-protocol>
    fn SetProtocol(&self, cx: &mut JSContext, value: USVString) {
        self.set_protocol(cx, value);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-password>
    fn Password(&self, no_gc: &NoGC) -> USVString {
        self.get_password(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-password>
    fn SetPassword(&self, cx: &mut JSContext, value: USVString) {
        self.set_password(cx, value);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-hash>
    fn Hash(&self, no_gc: &NoGC) -> USVString {
        self.get_hash(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-hash>
    fn SetHash(&self, cx: &mut JSContext, value: USVString) {
        self.set_hash(cx, value);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-host>
    fn Host(&self, no_gc: &NoGC) -> USVString {
        self.get_host(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-host>
    fn SetHost(&self, cx: &mut JSContext, value: USVString) {
        self.set_host(cx, value);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-hostname>
    fn Hostname(&self, no_gc: &NoGC) -> USVString {
        self.get_hostname(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-hostname>
    fn SetHostname(&self, cx: &mut JSContext, value: USVString) {
        self.set_hostname(cx, value);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-port>
    fn Port(&self, no_gc: &NoGC) -> USVString {
        self.get_port(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-port>
    fn SetPort(&self, cx: &mut JSContext, value: USVString) {
        self.set_port(cx, value);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-pathname>
    fn Pathname(&self, no_gc: &NoGC) -> USVString {
        self.get_pathname(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-pathname>
    fn SetPathname(&self, cx: &mut JSContext, value: USVString) {
        self.set_pathname(cx, value);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-search>
    fn Search(&self, no_gc: &NoGC) -> USVString {
        self.get_search(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-search>
    fn SetSearch(&self, cx: &mut JSContext, value: USVString) {
        self.set_search(cx, value);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-username>
    fn Username(&self, no_gc: &NoGC) -> USVString {
        self.get_username(no_gc)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-hyperlink-username>
    fn SetUsername(&self, cx: &mut JSContext, value: USVString) {
        self.set_username(cx, value);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-a-referrerpolicy>
    fn ReferrerPolicy(&self) -> DOMString {
        reflect_referrer_policy_attribute(self.upcast::<Element>())
    }

    // https://html.spec.whatwg.org/multipage/#dom-script-referrerpolicy
    make_setter!(SetReferrerPolicy, "referrerpolicy");
}

impl Activatable for HTMLAnchorElement {
    fn as_element(&self) -> &Element {
        self.upcast::<Element>()
    }

    fn is_instance_activatable(&self) -> bool {
        // https://html.spec.whatwg.org/multipage/#hyperlink
        // "a [...] element[s] with an href attribute [...] must [..] create a
        // hyperlink"
        // https://html.spec.whatwg.org/multipage/#the-a-element
        // "The activation behaviour of a elements *that create hyperlinks*"
        self.as_element().has_attribute(&local_name!("href"))
    }

    /// <https://html.spec.whatwg.org/multipage/#the-a-element:activation-behaviour>
    fn activation_behavior(
        &self,
        cx: &mut js::context::JSContext,
        event: &Event,
        target: &EventTarget,
    ) {
        let element = self.as_element();
        // An editor click places the insertion point. Check at activation
        // time since mousedown can itself switch the link into editing mode.
        // Scripted click() retains its usual activation behavior.
        if event.IsTrusted() && element.upcast::<Node>().is_editable_or_editing_host() {
            return;
        }
        let mouse_event = event.downcast::<MouseEvent>().unwrap();
        let mut ismap_suffix = None;

        // Step 1: If the target of the click event is an img element with an ismap attribute
        // specified, then server-side image map processing must be performed.
        if let Some(element) = target.downcast::<Element>() &&
            target.is::<HTMLImageElement>() &&
            element.has_attribute(&local_name!("ismap"))
        {
            let target_node = element.upcast::<Node>();
            let rect = target_node.border_box(cx).unwrap_or_default();
            ismap_suffix = Some(format!(
                "?{},{}",
                *mouse_event.ClientX() as f32 - rect.origin.x.to_f32_px(),
                *mouse_event.ClientY() as f32 - rect.origin.y.to_f32_px()
            ))
        }

        // Step 2. If the element has a `download` attribute, download the hyperlink instead of
        // navigating to it.
        if element.has_attribute(&local_name!("download")) {
            self.download_the_hyperlink(element);
            return;
        }
        if event.IsTrusted() && !element.cannot_navigate() {
            self.mark_followed(cx.no_gc());
        }
        follow_hyperlink(cx, element, self.relations.get(), ismap_suffix);
    }
}
