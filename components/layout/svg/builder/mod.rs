/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::OnceCell;
use std::collections::HashMap;
use std::sync::Arc;

use cssparser::{Parser, Token};
use euclid::default::{Point2D, Rect, Size2D};
use kurbo::Shape as _;
use layout_api::{LayoutElement, LayoutNode};
use log::debug;
use script::layout_dom::{ServoLayoutElement, ServoLayoutNode};
use servo_arc::Arc as ServoArc;
use servo_svg::document::{
    AspectAlign, AspectRatio, GradientDef, MeetOrSlice, SvgTree, SvgViewport, ViewBox, ViewportInfo,
};
use servo_svg::element::{Container, Shape, SvgNode, SvgTag};
use servo_svg::units::{Id, Length};
use servo_svg::{ViewportSize, shape_path};
use style::computed_value_flags::ComputedValueFlags;
use style::properties::ComputedValues;
use style::values::specified::box_::Overflow;
use url::Position;
use web_atoms::local_name;

use crate::context::LayoutContext;
use crate::svg::cache::SvgNodeKey;
use crate::svg::primitives::attrs::{from_length_percentage, get_attr, parse_length};
use crate::svg::primitives::geometry::build_shape;
use crate::svg::primitives::gradient::build_gradients;
use crate::svg::primitives::style::{node_style, requires_image_paint, transform};

struct UnsupportedSvg;

pub(crate) struct SvgTreeBuilder<'dom, 'a> {
    root_node: ServoLayoutNode<'dom>,
    context: &'a LayoutContext<'a>,
    root_width: f32,
    root_height: f32,
    gradients: OnceCell<HashMap<String, Arc<GradientDef>>>,
}

impl<'dom, 'a> SvgTreeBuilder<'dom, 'a> {
    /// `root_width` and `root_height` estimate the size of the outer `<svg>`. They are only used
    /// to resolve percentages in transforms; other percentages are resolved when painting.
    pub(crate) fn new(
        node: ServoLayoutNode<'dom>,
        context: &'a LayoutContext<'a>,
        root_width: f32,
        root_height: f32,
    ) -> Self {
        SvgTreeBuilder {
            root_node: node,
            context,
            root_width,
            root_height,
            gradients: OnceCell::new(),
        }
    }

    pub(crate) fn build(self) -> Option<Arc<SvgTree>> {
        let element = self.root_node.as_element()?;
        if has_svg_filter(&element) {
            return None;
        }
        let style = self.computed_style(self.root_node)?;
        let view_box = parse_view_box(&element);
        let aspect_ratio = parse_aspect_ratio(&element);
        let viewport = view_box
            .as_ref()
            .map_or((self.root_width, self.root_height), |view_box| {
                (view_box.width.get(), view_box.height.get())
            });
        let children = self.build_children(self.root_node, viewport).ok()?;

        let tree = SvgTree {
            root: SvgNode {
                id: extract_id(&element),
                tag: SvgTag::Container(Container::Svg),
                style: node_style(&style)?,
                transforms: Vec::new(),
                viewport: None,
                children,
            },
            viewport: ViewportInfo {
                width: Length::with_percentage(0.0, 100.0),
                height: Length::with_percentage(0.0, 100.0),
                view_box,
                overflow_visible: false,
                aspect_ratio,
            },
            gradients: self.gradients.into_inner().unwrap_or_default(),
            clip_paths: HashMap::new(), // TODO
            patterns: HashMap::new(),   // TODO
            masks: HashMap::new(),      // TODO
            filters: HashMap::new(),    // TODO
            markers: HashMap::new(),    // TODO
        };
        Some(
            self.context
                .svg_subtree_cache
                .write()
                .share_tree(self.root_node.opaque(), tree),
        )
    }

    /// Build the rendered children of `node`. `viewport` is the size of the SVG viewport that
    /// the children are in, for resolving percentages in transforms.
    fn build_children(
        &self,
        node: ServoLayoutNode<'dom>,
        viewport: (f32, f32),
    ) -> Result<Vec<Arc<SvgNode>>, UnsupportedSvg> {
        let is_switch = node
            .as_element()
            .is_some_and(|element| element.local_name() == &local_name!("switch"));
        let mut children = Vec::new();
        for child in node.dom_children() {
            if let Some(built) = self.build_node(child, viewport)? {
                children.push(built);
                // <https://svgwg.org/svg2-draft/struct.html#SwitchElement>
                if is_switch {
                    break;
                }
            }
        }
        Ok(children)
    }

    fn build_node(
        &self,
        node: ServoLayoutNode<'dom>,
        viewport: (f32, f32),
    ) -> Result<Option<Arc<SvgNode>>, UnsupportedSvg> {
        let Some(element) = node.as_element() else {
            return Ok(None);
        };
        if !element.is_svg_element() || !passes_conditional_processing(&element) {
            return Ok(None);
        }

        let local_name = element.local_name();
        if matches!(
            *local_name,
            local_name!("defs") |
                local_name!("desc") |
                local_name!("linearGradient") |
                local_name!("metadata") |
                local_name!("radialGradient") |
                local_name!("script") |
                local_name!("style") |
                local_name!("title")
        ) {
            return Ok(None);
        }

        let Some(style) = self.computed_style(node) else {
            return Ok(None);
        };
        if style.get_box().display.is_none() {
            return Ok(None);
        }
        // The serialization path applies SMIL motion to its rendering copy.
        if node.dom_children().any(|child| {
            child.as_element().is_some_and(|element| {
                element.is_svg_element() && element.local_name() == &local_name!("animateMotion")
            })
        }) {
            return Err(UnsupportedSvg);
        }
        // Stylo resolves viewport units against the document's viewport. The SVG image parser
        // can resolve them against the initial SVG viewport instead.
        if style
            .flags
            .contains(ComputedValueFlags::USES_VIEWPORT_UNITS) ||
            has_svg_filter(&element) ||
            requires_image_paint(&style, |url| {
                let document_url = self.context.document_url.as_url();
                url.url().is_some_and(|url| {
                    url[..Position::AfterQuery] == document_url[..Position::AfterQuery] &&
                        url.fragment().is_some_and(|fragment| {
                            self.gradients
                                .get_or_init(|| build_gradients(self.root_node, self.context))
                                .contains_key(fragment)
                        })
                })
            })
        {
            return Err(UnsupportedSvg);
        }

        let is_container = matches!(
            *local_name,
            local_name!("svg") | local_name!("g") | local_name!("a") | local_name!("switch")
        );
        let nested_viewport = if *local_name == local_name!("svg") {
            Some(nested_viewport(&element, &style).ok_or(UnsupportedSvg)?)
        } else {
            None
        };
        let children = if is_container {
            let child_viewport = nested_viewport.as_ref().map_or(viewport, |nested| {
                let size = |length: Length, basis: f32| length.resolve(basis);
                nested.viewport.view_box.as_ref().map_or(
                    (
                        size(nested.viewport.width, viewport.0),
                        size(nested.viewport.height, viewport.1),
                    ),
                    |view_box| (view_box.width.get(), view_box.height.get()),
                )
            });
            self.build_children(node, child_viewport)?
        } else {
            Vec::new()
        };

        let key = SvgNodeKey {
            dom_version: node.inclusive_descendants_version(),
            computed_style: Some(style.clone()),
            viewport,
        };
        if let Some(cached) =
            self.context
                .svg_subtree_cache
                .read()
                .lookup(node.opaque(), &key, &children)
        {
            debug!(target: "svg", "build_node: reuse {}", describe(&element));
            return Ok(Some(cached));
        }
        debug!(target: "svg", "build_node: build {}", describe(&element));

        let tag = if is_container {
            SvgTag::Container(match *local_name {
                local_name!("svg") => Container::Svg,
                local_name!("switch") => Container::Switch,
                _ => Container::Group,
            })
        } else {
            SvgTag::Shape(build_shape(&element, local_name, &style).ok_or(UnsupportedSvg)?)
        };
        let object_box = match &tag {
            SvgTag::Shape(shape) => Some(object_bounding_box(shape, viewport)),
            _ => None,
        };
        let built = SvgNode {
            id: extract_id(&element),
            style: node_style(&style).ok_or(UnsupportedSvg)?,
            transforms: transform(&style, object_box, viewport)
                .into_iter()
                .collect(),
            tag,
            viewport: nested_viewport,
            children,
        };
        Ok(Some(self.context.svg_subtree_cache.write().share_node(
            node.opaque(),
            key,
            built,
        )))
    }

    fn computed_style(&self, node: ServoLayoutNode<'dom>) -> Option<ServoArc<ComputedValues>> {
        let element = node.as_element()?;
        element.style_data()?;
        Some(node.style(&self.context.style_context))
    }
}

/// Stylo's Servo filter type accepts CSS filter functions but omits URL filters.
/// The image parser handles authored URL filters when building its scene.
fn has_svg_filter(element: &ServoLayoutElement) -> bool {
    if get_attr(element, &local_name!("filter")).is_some_and(|value| {
        let value = value.trim();
        !value.is_empty() && !value.eq_ignore_ascii_case("none")
    }) {
        return true;
    }
    let Some(style) = get_attr(element, &local_name!("style")) else {
        return false;
    };
    let mut parser = Parser::new(style);
    let mut declaration_start = true;
    let mut filter_declaration = false;
    while let Ok(token) = parser.next() {
        match token {
            Token::Semicolon => {
                declaration_start = true;
                filter_declaration = false;
                continue;
            },
            Token::Ident(name) if declaration_start && name.eq_ignore_ascii_case("filter") => {
                filter_declaration = parser.try_parse(Parser::expect_colon).is_ok();
            },
            Token::UnquotedUrl(_) if filter_declaration => return true,
            Token::Function(name) if filter_declaration && name.eq_ignore_ascii_case("url") => {
                return true;
            },
            _ => {},
        }
        declaration_start = false;
    }
    false
}

/// The object bounding box of a shape, for `transform-box: fill-box`.
fn object_bounding_box(shape: &Shape, viewport: (f32, f32)) -> Rect<f32> {
    let bounds = shape_path(shape, ViewportSize::new(viewport.0, viewport.1), 0.1).bounding_box();
    Rect::new(
        Point2D::new(bounds.x0 as f32, bounds.y0 as f32),
        Size2D::new(bounds.width() as f32, bounds.height() as f32),
    )
}

/// The viewport that a nested `<svg>` establishes.
///
/// <https://svgwg.org/svg2-draft/struct.html#SVGElement>
fn nested_viewport(element: &ServoLayoutElement, style: &ComputedValues) -> Option<SvgViewport> {
    // The attributes size the nested viewport; the CSS box properties apply to the outer SVG.
    let size = |attribute| {
        parse_length(element, attribute, Some(style)).unwrap_or(Length::with_percentage(0.0, 100.0))
    };
    Some(SvgViewport {
        x: from_length_percentage(&style.get_svg().x, style)?,
        y: from_length_percentage(&style.get_svg().y, style)?,
        viewport: ViewportInfo {
            width: size(&local_name!("width")),
            height: size(&local_name!("height")),
            view_box: parse_view_box(element),
            overflow_visible: style.get_box().overflow_x == Overflow::Visible &&
                style.get_box().overflow_y == Overflow::Visible,
            aspect_ratio: parse_aspect_ratio(element),
        },
    })
}

/// <https://svgwg.org/svg2-draft/coords.html#ViewBoxAttribute>
fn parse_view_box(element: &ServoLayoutElement) -> Option<ViewBox> {
    let value = get_attr(element, &local_name!("viewBox"))?.trim_ascii();
    let mut numbers = svgtypes::NumberListParser::from(value);
    let mut next = || numbers.next()?.ok().map(|value| value as f32);
    let [x, y, width, height] = [next()?, next()?, next()?, next()?];
    // A zero dimension disables rendering. Negative dimensions invalidate the attribute.
    if numbers.next().is_some() ||
        value.ends_with(',') ||
        ![x, y, width, height].into_iter().all(f32::is_finite) ||
        width < 0.0 ||
        height < 0.0
    {
        return None;
    }
    Some(ViewBox {
        min_x: Length::new(x),
        min_y: Length::new(y),
        width: Length::new(width),
        height: Length::new(height),
    })
}

/// <https://svgwg.org/svg2-draft/coords.html#PreserveAspectRatioAttribute>
fn parse_aspect_ratio(element: &ServoLayoutElement) -> Option<AspectRatio> {
    let value: svgtypes::AspectRatio = get_attr(element, &local_name!("preserveAspectRatio"))?
        .parse()
        .ok()?;
    use svgtypes::Align;
    Some(AspectRatio {
        align: match value.align {
            Align::None => AspectAlign::None,
            Align::XMinYMin => AspectAlign::XMinYMin,
            Align::XMidYMin => AspectAlign::XMidYMin,
            Align::XMaxYMin => AspectAlign::XMaxYMin,
            Align::XMinYMid => AspectAlign::XMinYMid,
            Align::XMidYMid => AspectAlign::XMidYMid,
            Align::XMaxYMid => AspectAlign::XMaxYMid,
            Align::XMinYMax => AspectAlign::XMinYMax,
            Align::XMidYMax => AspectAlign::XMidYMax,
            Align::XMaxYMax => AspectAlign::XMaxYMax,
        },
        meet_or_slice: if value.slice {
            MeetOrSlice::Slice
        } else {
            MeetOrSlice::Meet
        },
    })
}

/// Whether the conditional processing attributes of `element` let it render. Like the current
/// renderer, the user's language is English and no extensions are supported.
///
/// <https://svgwg.org/svg2-draft/struct.html#ConditionalProcessing>
fn passes_conditional_processing(element: &ServoLayoutElement) -> bool {
    if get_attr(element, &local_name!("requiredExtensions")).is_some() {
        return false;
    }
    match get_attr(element, &local_name!("systemLanguage")) {
        None => true,
        Some(languages) => languages.split(',').any(|language| {
            let language = language.trim();
            language.eq_ignore_ascii_case("en") ||
                language
                    .get(..3)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case("en-"))
        }),
    }
}

fn describe(element: &ServoLayoutElement) -> String {
    let tag = element.local_name().to_string();
    match get_attr(element, &local_name!("id")) {
        Some(id) => format!("<{tag}#{id}>"),
        None => format!("<{tag}>"),
    }
}

fn extract_id(element: &ServoLayoutElement) -> Option<Id> {
    get_attr(element, &local_name!("id")).map(Id::new)
}
