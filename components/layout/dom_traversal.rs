/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::borrow::Cow;
use std::ops::Deref;

use atomic_refcell::AtomicRef;
use layout_api::{
    LayoutElement, LayoutElementType, LayoutNode, LayoutNodeType, PseudoElementChain,
};
use script::layout_dom::ServoLayoutNode;
use servo_arc::Arc as ServoArc;
use style::computed_values::float::T as Float;
use style::dom::NodeInfo;
use style::properties::ComputedValues;
use style::properties::longhands::content_visibility::computed_value::T as ContentVisibility;
use style::selector_parser::PseudoElement;
use style::values::generics::counters::{Content, ContentItem};
use style::values::specified::box_::{
    DisplayInside as StyloDisplayInside, DisplayOutside as StyloDisplayOutside,
};
use web_atoms::{LocalName, local_name};

use crate::context::LayoutContext;
use crate::dom::{BoxSlot, LayoutBox, NodeExt};
use crate::flow::inline::SharedInlineStyles;
use crate::lists::generate_counter_representation;
use crate::replaced::ReplacedContents;
use crate::style_ext::{Display, DisplayGeneratingBox, DisplayInside, DisplayOutside};

/// A data structure used to pass and store related layout information together to
/// avoid having to repeat the same arguments in argument lists.
#[derive(Clone)]
pub(crate) struct NodeAndStyleInfo<'dom> {
    pub node: ServoLayoutNode<'dom>,
    pub style: ServoArc<ComputedValues>,
}

impl<'dom> NodeAndStyleInfo<'dom> {
    pub(crate) fn new(node: ServoLayoutNode<'dom>, style: ServoArc<ComputedValues>) -> Self {
        Self { node, style }
    }

    pub(crate) fn pseudo_element_chain(&self) -> PseudoElementChain {
        self.node.pseudo_element_chain()
    }

    pub(crate) fn with_pseudo_element(
        &self,
        context: &LayoutContext,
        pseudo_element_type: PseudoElement,
    ) -> Option<Self> {
        let element = self.node.as_element()?.with_pseudo(pseudo_element_type)?;
        let style = element.style(&context.style_context);
        Some(NodeAndStyleInfo {
            node: element.as_node(),
            style,
        })
    }
}

#[derive(Debug)]
pub(super) enum Contents {
    /// Any kind of content that is not replaced nor a widget, including the contents of pseudo-elements.
    NonReplaced(NonReplacedContents),
    /// A widget with native appearance. This has several behavior in common with replaced elements,
    /// but isn't fully replaced (see discussion in <https://github.com/w3c/csswg-drafts/issues/12876>).
    /// Examples: `<input>`, `<textarea>`, `<select>`...
    /// <https://drafts.csswg.org/css-ui/#widget>
    Widget(NonReplacedContents),
    /// Example: an `<img src=…>` element.
    /// <https://drafts.csswg.org/css2/conform.html#replaced-element>
    Replaced(ReplacedContents),
}

#[derive(Debug)]
pub(super) enum NonReplacedContents {
    /// Refers to a DOM subtree, plus `::before` and `::after` pseudo-elements.
    OfElement,
    /// Content of a `::before` or `::after` pseudo-element that is being generated.
    /// <https://drafts.csswg.org/css2/generate.html#content>
    OfPseudoElement(Vec<PseudoElementContentItem>),
}

#[derive(Debug)]
pub(super) enum PseudoElementContentItem {
    Text(String),
    Replaced(ReplacedContents),
}

/// A reference to a string encountered during box tree construction. This
/// can either be a reference to a borrowed DOM string, a `&str` or an owned
/// `String`.
pub(crate) enum BoxTreeString<'a> {
    /// Text borrowed in its entirety from a DOM node.
    Ref(AtomicRef<'a, str>),
    /// Text that exists independent of a particular DOM node.
    Cow(Cow<'a, str>),
}

impl<'a> From<AtomicRef<'a, str>> for BoxTreeString<'a> {
    fn from(text: AtomicRef<'a, str>) -> BoxTreeString<'a> {
        BoxTreeString::Ref(text)
    }
}

impl<'a> From<Cow<'a, str>> for BoxTreeString<'a> {
    fn from(text: Cow<'a, str>) -> BoxTreeString<'a> {
        BoxTreeString::Cow(text)
    }
}

impl From<String> for BoxTreeString<'_> {
    fn from(text: String) -> BoxTreeString<'static> {
        BoxTreeString::Cow(text.into())
    }
}

impl Deref for BoxTreeString<'_> {
    type Target = str;
    fn deref(&self) -> &str {
        match self {
            Self::Ref(ref_) => ref_,
            Self::Cow(cow) => cow,
        }
    }
}

pub(super) trait TraversalHandler<'dom> {
    fn handle_text(&mut self, info: &NodeAndStyleInfo<'dom>, text: BoxTreeString<'dom>);

    /// Or pseudo-element
    fn handle_element(
        &mut self,
        info: &NodeAndStyleInfo<'dom>,
        display: DisplayGeneratingBox,
        contents: Contents,
        box_slot: BoxSlot<'dom>,
    );

    /// Notify the handler that we are about to recurse into a `display: contents` element.
    fn enter_display_contents(&mut self, _: SharedInlineStyles);

    /// Notify the handler that we have finished a `display: contents` element.
    fn leave_display_contents(&mut self);
}

fn traverse_children_of<'dom>(
    parent_element_info: &NodeAndStyleInfo<'dom>,
    context: &LayoutContext,
    handler: &mut impl TraversalHandler<'dom>,
) {
    parent_element_info
        .node
        .set_uses_content_attribute_with_attr(false);

    let is_element = parent_element_info.pseudo_element_chain().is_empty();

    // <https://drafts.csswg.org/css-contain-2/#content-visibility>
    // The contents of an element with `content-visibility: hidden` are skipped: they
    // generate no boxes at all (so they are neither laid out nor painted).
    // It doesn't apply to `display: contents`, nor to non-atomic inlines.
    if is_element &&
        parent_element_info.style.get_box().content_visibility == ContentVisibility::Hidden
    {
        let display = parent_element_info.style.get_box().display;
        let non_atomic_inline = display.outside() == StyloDisplayOutside::Inline &&
            display.inside() == StyloDisplayInside::Flow;
        if !display.is_contents() && !non_atomic_inline {
            return;
        }
    }

    if is_element {
        traverse_eager_pseudo_element(PseudoElement::Before, parent_element_info, context, handler);
    }

    // <https://html.spec.whatwg.org/multipage/#rendered-legend>
    // The first `legend` child of a `fieldset`, as long as it is in flow, is its rendered legend.
    let mut legend_candidate = is_element &&
        parent_element_info
            .node
            .as_element()
            .is_some_and(|element| is_html_element_named(&element, &local_name!("fieldset")));

    for child in parent_element_info.node.flat_tree_children() {
        if child.is_text_node() {
            let info = NodeAndStyleInfo::new(child, child.style(&context.style_context));
            handler.handle_text(&info, child.text_content().into());
        } else if child.is_element() {
            let mut is_rendered_legend = false;
            if legend_candidate &&
                child.as_element().is_some_and(|element| {
                    is_html_element_named(&element, &local_name!("legend"))
                })
            {
                legend_candidate = false;
                let style = child.style(&context.style_context);
                is_rendered_legend = style.get_box().float == Float::None &&
                    !style.get_box().position.is_absolutely_positioned();
            }
            traverse_element(child, is_rendered_legend, context, handler);
        }
    }

    if is_element {
        traverse_eager_pseudo_element(PseudoElement::After, parent_element_info, context, handler);
    }
}

fn is_html_element_named<'dom>(element: &impl LayoutElement<'dom>, name: &LocalName) -> bool {
    element.is_html_element_in_html_document() && element.local_name() == name
}

/// The used value of `display` for a `fieldset`: it only ever lays out as a block-level or
/// inline-level block container.
/// <https://html.spec.whatwg.org/multipage/#the-fieldset-and-legend-elements>
fn fieldset_used_display(display: DisplayGeneratingBox) -> DisplayGeneratingBox {
    match display {
        DisplayGeneratingBox::LayoutInternal(_) => DisplayGeneratingBox::OutsideInside {
            outside: DisplayOutside::Block,
            inside: DisplayInside::Flow {
                is_list_item: false,
            },
        },
        DisplayGeneratingBox::OutsideInside {
            outside,
            inside: DisplayInside::Table,
        } => DisplayGeneratingBox::OutsideInside {
            outside,
            inside: DisplayInside::FlowRoot {
                is_list_item: false,
            },
        },
        display => display,
    }
}

/// The used value of `display` for a rendered legend, which is always block-level.
/// <https://html.spec.whatwg.org/multipage/#rendered-legend>
fn rendered_legend_used_display(display: DisplayGeneratingBox) -> DisplayGeneratingBox {
    let inside = match display.display_inside() {
        DisplayInside::Table => DisplayInside::FlowRoot {
            is_list_item: false,
        },
        inside => inside,
    };
    let inside = match display {
        DisplayGeneratingBox::LayoutInternal(_) => DisplayInside::Flow {
            is_list_item: false,
        },
        _ => inside,
    };
    DisplayGeneratingBox::OutsideInside {
        outside: DisplayOutside::Block,
        inside,
    }
}

fn traverse_element<'dom>(
    element: ServoLayoutNode<'dom>,
    is_rendered_legend: bool,
    context: &LayoutContext,
    handler: &mut impl TraversalHandler<'dom>,
) {
    let style = element.style(&context.style_context);
    let info = NodeAndStyleInfo::new(element, style);

    // An element in the top layer has a `::backdrop` box just before its own box.
    if !matches!(Display::from(info.style.get_box().display), Display::None) {
        traverse_backdrop(&info, context, handler);
    }

    match Display::from(info.style.get_box().display) {
        Display::None => {},
        Display::Contents => {
            let shared_inline_styles = SharedInlineStyles::from_info_and_context(&info, context);
            element
                .box_slot()
                .set(LayoutBox::DisplayContents(shared_inline_styles.clone()));

            handler.enter_display_contents(shared_inline_styles);
            traverse_children_of(&info, context, handler);
            handler.leave_display_contents();
        },
        Display::GeneratingBox(display) => {
            let contents = Contents::for_element(element, context);
            let mut display = display.used_value_for_contents(&contents, &info);
            if is_rendered_legend {
                display = rendered_legend_used_display(display);
            } else if element
                .as_element()
                .is_some_and(|element| is_html_element_named(&element, &local_name!("fieldset")))
            {
                display = fieldset_used_display(display);
            }
            let box_slot = element.box_slot();
            handler.handle_element(&info, display, contents, box_slot);
        },
    }
}

/// <https://drafts.csswg.org/css-position-4/#backdrop>
fn traverse_backdrop<'dom>(
    node_info: &NodeAndStyleInfo<'dom>,
    context: &LayoutContext,
    handler: &mut impl TraversalHandler<'dom>,
) {
    let Some(backdrop_info) = node_info.with_pseudo_element(context, PseudoElement::Backdrop)
    else {
        return;
    };
    if let Display::GeneratingBox(display) = Display::from(backdrop_info.style.get_box().display) {
        let box_slot = backdrop_info.node.box_slot();
        let contents = Contents::for_pseudo_element(Vec::new());
        handler.handle_element(&backdrop_info, display, contents, box_slot);
    }
}

fn traverse_eager_pseudo_element<'dom>(
    pseudo_element_type: PseudoElement,
    node_info: &NodeAndStyleInfo<'dom>,
    context: &LayoutContext,
    handler: &mut impl TraversalHandler<'dom>,
) {
    assert!(pseudo_element_type.is_eager());

    // If this node doesn't have this eager pseudo-element, exit early. This depends on
    // the style applied to the element.
    let Some(pseudo_element_info) = node_info.with_pseudo_element(context, pseudo_element_type)
    else {
        return;
    };
    if pseudo_element_info.style.ineffective_content_property() {
        return;
    }

    match Display::from(pseudo_element_info.style.get_box().display) {
        Display::None => {},
        Display::Contents => {
            let items = generate_pseudo_element_content(&pseudo_element_info, context);
            let box_slot = pseudo_element_info.node.box_slot();
            let shared_inline_styles =
                SharedInlineStyles::from_info_and_context(&pseudo_element_info, context);
            box_slot.set(LayoutBox::DisplayContents(shared_inline_styles.clone()));

            handler.enter_display_contents(shared_inline_styles);
            traverse_pseudo_element_contents(&pseudo_element_info, context, handler, items);
            handler.leave_display_contents();
        },
        Display::GeneratingBox(display) => {
            let items = generate_pseudo_element_content(&pseudo_element_info, context);
            let box_slot = pseudo_element_info.node.box_slot();
            let contents = Contents::for_pseudo_element(items);
            handler.handle_element(&pseudo_element_info, display, contents, box_slot);
        },
    }
}

fn traverse_pseudo_element_contents<'dom>(
    info: &NodeAndStyleInfo<'dom>,
    context: &LayoutContext,
    handler: &mut impl TraversalHandler<'dom>,
    items: Vec<PseudoElementContentItem>,
) {
    let mut anonymous_info = None;
    for item in items {
        match item {
            PseudoElementContentItem::Text(text) => handler.handle_text(info, text.into()),
            PseudoElementContentItem::Replaced(contents) => {
                let anonymous_info = anonymous_info.get_or_insert_with(|| {
                    info.with_pseudo_element(context, PseudoElement::ServoAnonymousBox)
                        .unwrap_or_else(|| info.clone())
                });
                let display_inline = DisplayGeneratingBox::OutsideInside {
                    outside: DisplayOutside::Inline,
                    inside: DisplayInside::Flow {
                        is_list_item: false,
                    },
                };
                // `display` is not inherited, so we get the initial value
                debug_assert!(
                    Display::from(anonymous_info.style.get_box().display) ==
                        Display::GeneratingBox(display_inline)
                );
                handler.handle_element(
                    anonymous_info,
                    display_inline,
                    Contents::Replaced(contents),
                    anonymous_info.node.box_slot(),
                )
            },
        }
    }
}

impl Contents {
    /// Returns true iff the `try_from` impl below would return `Err(_)`
    pub fn is_replaced(&self) -> bool {
        matches!(self, Contents::Replaced(_))
    }

    pub(crate) fn for_element(node: ServoLayoutNode<'_>, context: &LayoutContext) -> Self {
        let is_widget = matches!(
            node.type_id(),
            Some(LayoutNodeType::Element(
                LayoutElementType::HTMLButtonElement |
                    LayoutElementType::HTMLInputElement |
                    LayoutElementType::HTMLMeterElement |
                    LayoutElementType::HTMLProgressElement |
                    LayoutElementType::HTMLSelectElement |
                    LayoutElementType::HTMLTextAreaElement
            ))
        );
        if is_widget {
            Self::Widget(NonReplacedContents::OfElement)
        } else if let Some(replaced) = ReplacedContents::for_element(node, context) {
            Self::Replaced(replaced)
        } else {
            Self::NonReplaced(NonReplacedContents::OfElement)
        }
    }

    pub(crate) fn for_pseudo_element(contents: Vec<PseudoElementContentItem>) -> Self {
        Self::NonReplaced(NonReplacedContents::OfPseudoElement(contents))
    }

    pub(crate) fn non_replaced_contents(self) -> Option<NonReplacedContents> {
        match self {
            Self::NonReplaced(contents) | Self::Widget(contents) => Some(contents),
            Self::Replaced(_) => None,
        }
    }
}

impl NonReplacedContents {
    pub(crate) fn traverse<'dom>(
        self,
        context: &LayoutContext,
        info: &NodeAndStyleInfo<'dom>,
        handler: &mut impl TraversalHandler<'dom>,
    ) {
        match self {
            NonReplacedContents::OfElement => traverse_children_of(info, context, handler),
            NonReplacedContents::OfPseudoElement(items) => {
                traverse_pseudo_element_contents(info, context, handler, items)
            },
        }
    }
}

/// <https://www.w3.org/TR/CSS2/generate.html#propdef-content>
pub(crate) fn generate_pseudo_element_content(
    pseudo_element_info: &NodeAndStyleInfo,
    context: &LayoutContext,
) -> Vec<PseudoElementContentItem> {
    let empty = crate::counters::CounterSnapshot::default();
    let counter_snapshot = || {
        context
            .counter_snapshot(pseudo_element_info.node)
            .unwrap_or(&empty)
    };
    match &pseudo_element_info.style.get_counters().content {
        Content::Items(items) => items
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| match item {
                ContentItem::String(s) => Some(PseudoElementContentItem::Text(s.to_string())),
                ContentItem::Image(image) => {
                    ReplacedContents::from_image(pseudo_element_info.node, context, image)
                        .map(PseudoElementContentItem::Replaced)
                },
                ContentItem::OpenQuote | ContentItem::CloseQuote => counter_snapshot()
                    .quote_text(index)
                    .map(|text| PseudoElementContentItem::Text(text.into())),
                ContentItem::Counter(name, style) => Some(PseudoElementContentItem::Text(
                    generate_counter_representation(
                        context,
                        pseudo_element_info.node,
                        style::properties::LonghandId::Content,
                        style,
                        counter_snapshot().value(&name.0),
                    ),
                )),
                ContentItem::Counters(name, separator, style) => {
                    Some(PseudoElementContentItem::Text(
                        counter_snapshot()
                            .values(&name.0)
                            .into_iter()
                            .map(|value| {
                                generate_counter_representation(
                                    context,
                                    pseudo_element_info.node,
                                    style::properties::LonghandId::Content,
                                    style,
                                    value,
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(separator),
                    ))
                },
                ContentItem::NoOpenQuote | ContentItem::NoCloseQuote => None,
            })
            .collect(),
        Content::Normal | Content::None => unreachable!(),
    }
}
