/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod filter;

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::Arc;

use crate::document::{
    ClipChild, ClipPathDef, ClipShape, DefRef, FilterDef, FilterPass, GradientDef, GradientKind,
    GradientSpread, GradientStop, MaskDef, MaskKind, PatternDef, SvgTree, ViewportInfo,
};
use crate::element::{Container, Shape, SvgImage as SvgBitmap, SvgNode, SvgTag};
use crate::style::paint::{FillParams, FillRule, LineCap, LineJoin, StrokeParams};
use crate::style::paint_servers::PaintServer;
use crate::style::{
    ImageRendering, NodeStyle, PaintOperation, PaintOrder, RenderHints, ShapeRendering, Visibility,
};
use crate::tiny_skia::{BlendMode, Size, Transform};
use crate::transform::TransformOp;
use crate::units::{Id, Length, Opacity};

// Hold a source reference until paint resolution ends. That keeps shared
// resources and their identity stable as the parser releases finished nodes.
type ResourceCache<S, D> = HashMap<*const S, (Arc<S>, Arc<D>)>;

/// Parsed resources can be shared between several shapes or groups in one scene.
#[derive(Default)]
pub(super) struct SceneBuilder {
    linear_gradients: ResourceCache<crate::parse::LinearGradient, GradientDef>,
    radial_gradients: ResourceCache<crate::parse::RadialGradient, GradientDef>,
    patterns: ResourceCache<crate::parse::Pattern, PatternDef>,
    masks: ResourceCache<crate::parse::Mask, MaskDef>,
    filters: ResourceCache<crate::parse::filter::Filter, FilterPass>,
}

impl SceneBuilder {
    pub(super) fn leaf(&mut self, node: &crate::parse::Node) -> Option<Arc<SvgNode>> {
        import_node(node, self).map(Arc::new)
    }

    pub(super) fn group(
        &mut self,
        group: &crate::parse::Group,
        children: Vec<Arc<SvgNode>>,
    ) -> Arc<SvgNode> {
        Arc::new(build_group(group, children, self))
    }
}

/// Creates an empty image scene for SVG viewports that disable rendering.
pub fn empty_scene(size: Size) -> SvgTree {
    build_scene(size, None)
}

pub(crate) fn build_scene(size: Size, root: Option<Arc<SvgNode>>) -> SvgTree {
    SvgTree {
        // The parser has already established the SVG viewport. Keep its root as a child
        // so any transform and opacity it has are applied by the renderer.
        root: SvgNode {
            id: None,
            tag: SvgTag::Container(Container::Svg),
            style: NodeStyle::default(),
            transforms: Vec::new(),
            viewport: None,
            children: root.into_iter().collect(),
        },
        viewport: ViewportInfo {
            width: Length::new(size.width()),
            height: Length::new(size.height()),
            view_box: None,
            overflow_visible: false,
            aspect_ratio: None,
        },
        gradients: Default::default(),
        clip_paths: Default::default(),
        patterns: Default::default(),
        masks: Default::default(),
        filters: Default::default(),
        markers: Default::default(),
    }
}

fn group(group: &crate::parse::Group, resources: &mut SceneBuilder) -> SvgNode {
    let children = import_children(group, resources);
    build_group(group, children, resources)
}

fn build_group(
    group: &crate::parse::Group,
    children: Vec<Arc<SvgNode>>,
    resources: &mut SceneBuilder,
) -> SvgNode {
    let clip_path = group.clip_path().map(import_clip);
    let mask = group
        .mask
        .as_ref()
        .map(|mask| DefRef::Resolved(import_mask(mask, resources)));
    let filter = if group.filters().is_empty() {
        None
    } else {
        Some(DefRef::Resolved(Arc::new(import_filters(group, resources))))
    };

    SvgNode {
        id: id(group.id()),
        tag: SvgTag::Container(Container::Group),
        style: NodeStyle {
            opacity: Opacity::new(group.opacity().get()),
            isolation: group.isolate(),
            blend_mode: blend_mode(group.blend_mode()),
            clip_path,
            mask,
            filter,
            ..NodeStyle::default()
        },
        transforms: transforms(group.transform()),
        viewport: None,
        children,
    }
}

fn import_filters(group: &crate::parse::Group, resources: &mut SceneBuilder) -> FilterDef {
    let passes = group
        .filters()
        .iter()
        .map(|filter| {
            let key = Arc::as_ptr(filter);
            if let Some((_, pass)) = resources.filters.get(&key) {
                return Arc::clone(pass);
            }
            let pass = Arc::new(filter::import(filter, resources));
            resources
                .filters
                .insert(key, (Arc::clone(filter), Arc::clone(&pass)));
            pass
        })
        .collect();
    FilterDef {
        bounds: group.layer_bounding_box(),
        passes,
    }
}

fn import_children(group: &crate::parse::Group, resources: &mut SceneBuilder) -> Vec<Arc<SvgNode>> {
    group
        .children()
        .iter()
        .filter_map(|node| import_node(node, resources).map(Arc::new))
        .collect()
}

fn import_node(node: &crate::parse::Node, resources: &mut SceneBuilder) -> Option<SvgNode> {
    match node {
        crate::parse::Node::Group(node) => Some(group(node, resources)),
        crate::parse::Node::Path(node) => Some(path(node, resources)),
        crate::parse::Node::Text(node) => Some(group(node.flattened(), resources)),
        crate::parse::Node::Image(node) => image(node, resources),
    }
}

fn image(image: &crate::parse::Image, resources: &mut SceneBuilder) -> Option<SvgNode> {
    if !image.is_visible() {
        return None;
    }
    let mut style = NodeStyle::default();
    let (tag, children) = match image.kind() {
        crate::parse::ImageKind::SVG(tree) => {
            // SVG image contents are composited as one image.
            style.isolation = true;
            (
                SvgTag::Container(Container::Group),
                vec![Arc::new(group(tree.root(), resources))],
            )
        },
        crate::parse::ImageKind::JPEG(bytes) |
        crate::parse::ImageKind::PNG(bytes) |
        crate::parse::ImageKind::GIF(bytes) |
        crate::parse::ImageKind::WEBP(bytes) => {
            let rendering = match image.rendering_mode() {
                crate::parse::ImageRendering::OptimizeSpeed |
                crate::parse::ImageRendering::Pixelated |
                crate::parse::ImageRendering::CrispEdges => ImageRendering::OptimizeSpeed,
                crate::parse::ImageRendering::Smooth => ImageRendering::Auto,
                crate::parse::ImageRendering::OptimizeQuality |
                crate::parse::ImageRendering::HighQuality => ImageRendering::OptimizeQuality,
            };
            (
                SvgTag::Image(SvgBitmap::new(Arc::clone(bytes), rendering)),
                Vec::new(),
            )
        },
    };
    Some(SvgNode {
        id: id(image.id()),
        tag,
        style,
        transforms: Vec::new(),
        viewport: None,
        children,
    })
}

fn import_clip(clip: &crate::parse::ClipPath) -> DefRef<ClipPathDef> {
    let mut children = Vec::new();
    import_clip_children(clip.root(), clip.transform(), &mut children);
    DefRef::Resolved(Arc::new(ClipPathDef {
        children,
        clip_path: clip.clip_path().map(import_clip),
    }))
}

fn import_clip_children(
    group: &crate::parse::Group,
    transform: Transform,
    children: &mut Vec<ClipChild>,
) {
    for node in group.children() {
        match node {
            crate::parse::Node::Group(group) => {
                let transform = transform.pre_concat(group.transform());
                if let Some(clip) = group.clip_path() {
                    let mut group_children = Vec::new();
                    import_clip_children(group, Transform::identity(), &mut group_children);
                    children.push(ClipChild::Group {
                        transforms: transforms(transform),
                        content: ClipPathDef {
                            children: group_children,
                            clip_path: Some(import_clip(clip)),
                        },
                    });
                } else {
                    import_clip_children(group, transform, children);
                }
            },
            crate::parse::Node::Text(text) => {
                import_clip_children(text.flattened(), transform, children)
            },
            crate::parse::Node::Path(path) => {
                if path.is_visible() &&
                    let Some(fill) = path.fill()
                {
                    children.push(ClipChild::Shape(ClipShape {
                        shape: shape(path),
                        transforms: transforms(transform),
                        fill_rule: fill_rule(fill.rule()),
                        anti_alias: path.rendering_mode() ==
                            crate::parse::ShapeRendering::GeometricPrecision,
                    }));
                }
            },
            crate::parse::Node::Image(_) => {},
        }
    }
}

fn path(path: &crate::parse::Path, resources: &mut SceneBuilder) -> SvgNode {
    let visibility = if path.is_visible() {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    let fill = if let Some(fill) = path.fill() {
        Some(FillParams {
            paint_server: Some(paint(fill.paint(), resources)),
            opacity: Opacity::new(fill.opacity().get()),
            fill_rule: fill_rule(fill.rule()),
        })
    } else {
        None
    };
    let stroke = if let Some(stroke) = path.stroke() {
        Some(StrokeParams {
            paint_server: Some(paint(stroke.paint(), resources)),
            opacity: Opacity::new(stroke.opacity().get()),
            width: Length::new(stroke.width().get()),
            line_cap: match stroke.linecap() {
                crate::parse::LineCap::Butt => LineCap::Butt,
                crate::parse::LineCap::Round => LineCap::Round,
                crate::parse::LineCap::Square => LineCap::Square,
            },
            line_join: match stroke.linejoin() {
                crate::parse::LineJoin::Miter => LineJoin::Miter,
                crate::parse::LineJoin::MiterClip => LineJoin::MiterClip,
                crate::parse::LineJoin::Round => LineJoin::Round,
                crate::parse::LineJoin::Bevel => LineJoin::Bevel,
            },
            miter_limit: stroke.miterlimit().get(),
            dash_array: stroke
                .dasharray()
                .map(|dashes| dashes.iter().copied().map(Length::new).collect()),
            dash_offset: Length::new(stroke.dashoffset()),
        })
    } else {
        None
    };
    let rendering = match path.rendering_mode() {
        crate::parse::ShapeRendering::OptimizeSpeed => ShapeRendering::OptimizeSpeed,
        crate::parse::ShapeRendering::CrispEdges => ShapeRendering::CrispEdges,
        crate::parse::ShapeRendering::GeometricPrecision => ShapeRendering::GeometricPrecision,
    };
    let mut paint_order = PaintOrder::default();
    if path.paint_order() == crate::parse::PaintOrder::StrokeAndFill {
        paint_order.order = [
            PaintOperation::Stroke,
            PaintOperation::Fill,
            PaintOperation::Markers,
        ];
    }
    SvgNode {
        id: id(path.id()),
        tag: SvgTag::Shape(shape(path)),
        style: NodeStyle {
            visibility,
            fill,
            stroke,
            render_hints: Some(RenderHints {
                shape_rendering: Some(rendering),
                paint_order: Some(paint_order),
                vector_effect: None,
                color_rendering: None,
                color_interpolation: None,
                text_rendering: None,
                image_rendering: None,
            }),
            ..NodeStyle::default()
        },
        transforms: Vec::new(),
        viewport: None,
        children: Vec::new(),
    }
}

fn fill_rule(rule: crate::parse::FillRule) -> FillRule {
    match rule {
        crate::parse::FillRule::NonZero => FillRule::NonZero,
        crate::parse::FillRule::EvenOdd => FillRule::EvenOdd,
    }
}

fn shape(path: &crate::parse::Path) -> Shape {
    Shape::ResolvedPath(path.shared_data())
}

fn paint(paint: &crate::parse::Paint, resources: &mut SceneBuilder) -> PaintServer {
    let length = Length::new;
    match paint {
        crate::parse::Paint::Color(color) => PaintServer::Solid(color_with_alpha(*color, 255)),
        crate::parse::Paint::LinearGradient(gradient) => gradient_paint(
            gradient,
            GradientKind::Linear {
                x1: length(gradient.x1()),
                y1: length(gradient.y1()),
                x2: length(gradient.x2()),
                y2: length(gradient.y2()),
            },
            &mut resources.linear_gradients,
        ),
        crate::parse::Paint::RadialGradient(gradient) => gradient_paint(
            gradient,
            GradientKind::Radial {
                cx: length(gradient.cx()),
                cy: length(gradient.cy()),
                r: length(gradient.r().get()),
                fx: length(gradient.fx()),
                fy: length(gradient.fy()),
                fr: length(gradient.fr().get()),
            },
            &mut resources.radial_gradients,
        ),
        crate::parse::Paint::Pattern(pattern) => {
            PaintServer::Pattern(import_pattern(pattern, resources))
        },
    }
}

fn import_pattern(
    pattern: &Arc<crate::parse::Pattern>,
    resources: &mut SceneBuilder,
) -> Arc<PatternDef> {
    let key = Arc::as_ptr(pattern);
    if let Some((_, cached)) = resources.patterns.get(&key) {
        return Arc::clone(cached);
    }
    let rect = pattern.rect();
    let definition = Arc::new(PatternDef {
        rect: [rect.x(), rect.y(), rect.width(), rect.height()],
        transforms: transforms(pattern.transform()),
        children: import_children(pattern.root(), resources),
    });
    resources
        .patterns
        .insert(key, (Arc::clone(pattern), Arc::clone(&definition)));
    definition
}

fn import_mask(mask: &Arc<crate::parse::Mask>, resources: &mut SceneBuilder) -> Arc<MaskDef> {
    let key = Arc::as_ptr(mask);
    if let Some((_, cached)) = resources.masks.get(&key) {
        return Arc::clone(cached);
    }
    let rect = mask.rect();
    let definition = Arc::new(MaskDef {
        rect: [rect.x(), rect.y(), rect.width(), rect.height()],
        kind: match mask.kind() {
            crate::parse::MaskType::Alpha => MaskKind::Alpha,
            crate::parse::MaskType::Luminance => MaskKind::Luminance,
        },
        children: import_children(mask.root(), resources),
        mask: mask
            .mask
            .as_ref()
            .map(|parent| DefRef::Resolved(import_mask(parent, resources))),
    });
    resources
        .masks
        .insert(key, (Arc::clone(mask), Arc::clone(&definition)));
    definition
}

fn gradient_paint<S: Deref<Target = crate::parse::BaseGradient>>(
    gradient: &Arc<S>,
    kind: GradientKind,
    cache: &mut ResourceCache<S, GradientDef>,
) -> PaintServer {
    let key = Arc::as_ptr(gradient);
    if let Some((_, cached)) = cache.get(&key) {
        return PaintServer::Gradient(Arc::clone(cached));
    }
    let definition = Arc::new(GradientDef {
        kind,
        // The parser has folded the object bounding box into the gradient transform.
        object_bounding_box: false,
        transforms: transforms(gradient.transform()),
        spread: match gradient.spread_method() {
            crate::parse::SpreadMethod::Pad => GradientSpread::Pad,
            crate::parse::SpreadMethod::Reflect => GradientSpread::Reflect,
            crate::parse::SpreadMethod::Repeat => GradientSpread::Repeat,
        },
        stops: gradient
            .stops()
            .iter()
            .map(|stop| GradientStop {
                offset: stop.offset().get(),
                color: color_with_alpha(stop.color(), stop.opacity().to_u8()),
            })
            .collect(),
    });
    cache.insert(key, (Arc::clone(gradient), Arc::clone(&definition)));
    PaintServer::Gradient(definition)
}

fn color_with_alpha(color: crate::parse::Color, alpha: u8) -> svgtypes::Color {
    svgtypes::Color::new_rgba(color.red, color.green, color.blue, alpha)
}

fn id(value: &str) -> Option<Id> {
    (!value.is_empty()).then(|| Id::new(value))
}

fn transforms(transform: Transform) -> Vec<TransformOp> {
    if transform.is_identity() {
        Vec::new()
    } else {
        vec![TransformOp::Matrix([
            transform.sx,
            transform.ky,
            transform.kx,
            transform.sy,
            transform.tx,
            transform.ty,
        ])]
    }
}

pub(super) fn blend_mode(mode: crate::parse::BlendMode) -> BlendMode {
    match mode {
        crate::parse::BlendMode::Normal => BlendMode::SourceOver,
        crate::parse::BlendMode::Multiply => BlendMode::Multiply,
        crate::parse::BlendMode::Screen => BlendMode::Screen,
        crate::parse::BlendMode::Overlay => BlendMode::Overlay,
        crate::parse::BlendMode::Darken => BlendMode::Darken,
        crate::parse::BlendMode::Lighten => BlendMode::Lighten,
        crate::parse::BlendMode::ColorDodge => BlendMode::ColorDodge,
        crate::parse::BlendMode::ColorBurn => BlendMode::ColorBurn,
        crate::parse::BlendMode::HardLight => BlendMode::HardLight,
        crate::parse::BlendMode::SoftLight => BlendMode::SoftLight,
        crate::parse::BlendMode::Difference => BlendMode::Difference,
        crate::parse::BlendMode::Exclusion => BlendMode::Exclusion,
        crate::parse::BlendMode::Hue => BlendMode::Hue,
        crate::parse::BlendMode::Saturation => BlendMode::Saturation,
        crate::parse::BlendMode::Color => BlendMode::Color,
        crate::parse::BlendMode::Luminosity => BlendMode::Luminosity,
    }
}
