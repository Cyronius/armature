/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Paints an [`SvgTree`] into a tiny-skia pixmap.
//!
use std::borrow::Cow;
use std::sync::Arc;

use kurbo::Shape as _;
use tiny_skia::{
    BlendMode, Color, FillRule as SkFillRule, FilterQuality, GradientStop, IntRect,
    LineCap as SkLineCap, LineJoin as SkLineJoin, LinearGradient, Mask, MaskType, Paint, Pattern,
    Pixmap, PixmapMut, PixmapPaint, RadialGradient, Rect, Shader, SpreadMode, Stroke, StrokeDash,
    Transform,
};

use super::path::{ViewportSize, shape_path, to_tiny_skia};
use super::{filter, intersect_rects, pixel_bounds};
use crate::model::document::{
    AspectAlign, AspectRatio, ClipChild, ClipPathDef, FilterDef, GradientDef, GradientKind,
    GradientSpread, MaskDef, MaskKind, MeetOrSlice, PatternDef, SvgTree, ViewBox,
};
use crate::model::element::{Container, Shape, SvgNode, SvgTag};
use crate::model::style::paint::{FillRule, LineCap, LineJoin};
use crate::model::style::paint_servers::PaintServer;
use crate::model::style::{
    Display, ImageRendering, NodeStyle, PaintOperation, ShapeRendering, VectorEffect, Visibility,
};
use crate::model::transform::TransformOp;

// The raster and the largest live stack of opacity layers and clip masks share this budget.
const MAX_RASTER_BYTES: usize = 64 * 1024 * 1024;
const MAX_PATTERN_BYTES: usize = MAX_RASTER_BYTES / 4;
const MAX_FILTER_BYTES: usize = MAX_RASTER_BYTES / 2;

pub fn max_raster_pixels(tree: &SvgTree) -> u32 {
    let pattern_bytes =
        MAX_PATTERN_BYTES * usize::from(!tree.patterns.is_empty() || uses_patterns(&tree.root));
    let filter_bytes = MAX_FILTER_BYTES * usize::from(uses_filters(&tree.root));
    let raster_bytes = MAX_RASTER_BYTES - pattern_bytes - filter_bytes;
    (raster_bytes / 4usize.saturating_add(children_compositing_bytes(&tree.root.children))).max(1)
        as u32
}

fn uses_patterns(node: &SvgNode) -> bool {
    let fill = node
        .style
        .fill
        .as_ref()
        .and_then(|fill| fill.paint_server.as_ref());
    let stroke = node
        .style
        .stroke
        .as_ref()
        .and_then(|stroke| stroke.paint_server.as_ref());
    if matches!(fill, Some(PaintServer::Pattern(_))) ||
        matches!(stroke, Some(PaintServer::Pattern(_)))
    {
        return true;
    }
    let mut mask = node.style.mask.as_ref().and_then(|mask| mask.resolved());
    while let Some(definition) = mask {
        if definition.children.iter().any(|child| uses_patterns(child)) {
            return true;
        }
        mask = definition.mask.as_ref().and_then(|mask| mask.resolved());
    }
    if let Some(filter) = node
        .style
        .filter
        .as_ref()
        .and_then(|filter| filter.resolved())
    {
        if filter.passes.iter().any(|pass| {
            pass.images()
                .any(|image| image.children.iter().any(|child| uses_patterns(child)))
        }) {
            return true;
        }
    }
    node.children.iter().any(|child| uses_patterns(child))
}

fn uses_filters(node: &SvgNode) -> bool {
    if node
        .style
        .filter
        .as_ref()
        .and_then(|filter| filter.resolved())
        .is_some()
    {
        return true;
    }
    let fill = node
        .style
        .fill
        .as_ref()
        .and_then(|fill| fill.paint_server.as_ref());
    let stroke = node
        .style
        .stroke
        .as_ref()
        .and_then(|stroke| stroke.paint_server.as_ref());
    for server in [fill, stroke].into_iter().flatten() {
        if let PaintServer::Pattern(pattern) = server {
            if pattern.children.iter().any(|child| uses_filters(child)) {
                return true;
            }
        }
    }
    let mut mask = node.style.mask.as_ref().and_then(|mask| mask.resolved());
    while let Some(definition) = mask {
        if definition.children.iter().any(|child| uses_filters(child)) {
            return true;
        }
        mask = definition.mask.as_ref().and_then(|mask| mask.resolved());
    }
    node.children.iter().any(|child| uses_filters(child))
}

fn children_compositing_bytes(children: &[Arc<SvgNode>]) -> usize {
    children
        .iter()
        .map(|node| compositing_bytes_per_pixel(node))
        .max()
        .unwrap_or(0)
}

fn compositing_bytes_per_pixel(node: &SvgNode) -> usize {
    let opacity = node.style.opacity.get();
    if node.style.display == Display::None || opacity <= 0.0 {
        return 0;
    }
    let clipped = node
        .viewport
        .as_ref()
        .is_some_and(|viewport| !viewport.viewport.overflow_visible);
    let clip_buffers = node
        .style
        .clip_path
        .as_ref()
        .and_then(|clip| clip.resolved())
        .map_or(0, clip_workspace_bytes);
    let has_clip = clip_buffers != 0;
    let mut mask = node.style.mask.as_ref().and_then(|mask| mask.resolved());
    let has_mask = mask.is_some();
    let mut mask_peak = 0usize;
    let mut retained = usize::from(has_clip);
    while let Some(definition) = mask {
        // While rendering a mask, the RGBA layer coexists with either its children or one
        // A8 surface used to clip the mask region or extract coverage.
        mask_peak = mask_peak.max(
            retained
                .saturating_add(4)
                .saturating_add(children_compositing_bytes(&definition.children).max(1)),
        );
        retained = retained.saturating_add(1);
        mask = definition.mask.as_ref().and_then(|mask| mask.resolved());
    }
    let layer = 4 * usize::from(needs_layer(&node.style) || has_clip || has_mask);
    let content_peak = children_compositing_bytes(&node.children)
        .saturating_add(layer + usize::from(has_clip || has_mask));
    clip_buffers
        .max(mask_peak)
        .max(content_peak)
        .saturating_add(usize::from(clipped))
}

/// Paint `tree` into `pixmap`. `viewport` is the size of the outer `<svg>` content box in CSS
/// pixels, and `transform` maps CSS pixels of that box to pixels of `pixmap`.
pub fn render_svg_tree(
    tree: &SvgTree,
    viewport: ViewportSize,
    transform: Transform,
    pixmap: &mut PixmapMut,
) {
    let (view_box_transform, viewport) = match establish_viewport(
        tree.viewport.view_box.as_ref(),
        tree.viewport.aspect_ratio.as_ref(),
        viewport,
    ) {
        Some(result) => result,
        None => return,
    };
    let context = Context {
        tree,
        base: transform,
        transform: transform.pre_concat(view_box_transform),
        viewport,
        mask: None,
        pattern_bytes: MAX_PATTERN_BYTES,
        filter_bytes: MAX_FILTER_BYTES,
    };
    // The outer `<svg>` is a CSS box: its own opacity and transform are applied by CSS.
    for child in &tree.root.children {
        render_node(child, &context, pixmap);
    }
}

#[derive(Clone)]
struct Context<'tree> {
    tree: &'tree SvgTree,
    /// The transform from CSS pixels of the outer `<svg>` box to device pixels.
    base: Transform,
    /// The transform from the current user space to device pixels.
    transform: Transform,
    /// The current SVG viewport, which percentages refer to.
    viewport: ViewportSize,
    /// The clip of the enclosing nested viewports, if any.
    mask: Option<Arc<Mask>>,
    /// Bytes available for pattern tiles and their temporary compositing surfaces.
    pattern_bytes: usize,
    /// Bytes available for filtered groups and their primitive results.
    filter_bytes: usize,
}

/// The transform that a `viewBox` and `preserveAspectRatio` set up inside a viewport, and the
/// size of the viewport in the new user space. `None` when the `viewBox` disables rendering.
///
/// <https://svgwg.org/svg2-draft/coords.html#ComputingAViewportsTransform>
fn establish_viewport(
    view_box: Option<&ViewBox>,
    aspect_ratio: Option<&AspectRatio>,
    viewport: ViewportSize,
) -> Option<(Transform, ViewportSize)> {
    let Some(view_box) = view_box else {
        return Some((Transform::identity(), viewport));
    };
    let (vb_x, vb_y) = (view_box.min_x.get(), view_box.min_y.get());
    let (vb_width, vb_height) = (view_box.width.get(), view_box.height.get());
    if vb_width <= 0.0 || vb_height <= 0.0 {
        return None;
    }
    let aspect_ratio = aspect_ratio.copied().unwrap_or_default();
    let mut scale_x = viewport.width / vb_width;
    let mut scale_y = viewport.height / vb_height;
    let (align_x, align_y) = match aspect_ratio.align {
        AspectAlign::None => (0.0, 0.0),
        AspectAlign::XMinYMin => (0.0, 0.0),
        AspectAlign::XMidYMin => (0.5, 0.0),
        AspectAlign::XMaxYMin => (1.0, 0.0),
        AspectAlign::XMinYMid => (0.0, 0.5),
        AspectAlign::XMidYMid => (0.5, 0.5),
        AspectAlign::XMaxYMid => (1.0, 0.5),
        AspectAlign::XMinYMax => (0.0, 1.0),
        AspectAlign::XMidYMax => (0.5, 1.0),
        AspectAlign::XMaxYMax => (1.0, 1.0),
    };
    if !matches!(aspect_ratio.align, AspectAlign::None) {
        let scale = match aspect_ratio.meet_or_slice {
            MeetOrSlice::Meet => scale_x.min(scale_y),
            MeetOrSlice::Slice => scale_x.max(scale_y),
        };
        scale_x = scale;
        scale_y = scale;
    }
    let translate_x = -vb_x * scale_x + align_x * (viewport.width - vb_width * scale_x);
    let translate_y = -vb_y * scale_y + align_y * (viewport.height - vb_height * scale_y);
    Some((
        Transform::from_row(scale_x, 0.0, 0.0, scale_y, translate_x, translate_y),
        ViewportSize::new(vb_width, vb_height),
    ))
}

fn node_transform(operations: &[TransformOp]) -> Transform {
    operations
        .iter()
        .fold(Transform::identity(), |transform, operation| {
            let operation = match *operation {
                TransformOp::Translate(x, y) => Transform::from_translate(x, y),
                TransformOp::Scale(x, y) => Transform::from_scale(x, y),
                TransformOp::Rotate(angle, cx, cy) => Transform::from_rotate_at(angle, cx, cy),
                TransformOp::SkewX(angle) => Transform::from_skew(angle.to_radians().tan(), 0.0),
                TransformOp::SkewY(angle) => Transform::from_skew(0.0, angle.to_radians().tan()),
                TransformOp::Matrix([a, b, c, d, e, f]) => Transform::from_row(a, b, c, d, e, f),
            };
            transform.pre_concat(operation)
        })
}

fn render_node(node: &SvgNode, context: &Context<'_>, canvas: &mut PixmapMut) {
    if node.style.display == Display::None {
        return;
    }
    let transform = context
        .transform
        .pre_concat(node_transform(&node.transforms));
    if !transform.is_finite() || !is_invertible(&transform) {
        return;
    }
    let opacity = node.style.opacity.get();
    if opacity <= 0.0 {
        return;
    }

    match &node.tag {
        SvgTag::Container(container) => {
            let mut context = Context {
                transform,
                ..context.clone()
            };
            if matches!(container, Container::Svg) &&
                let Some(nested) = node.viewport.as_ref()
            {
                let x = context.viewport.horizontal(nested.x);
                let y = context.viewport.vertical(nested.y);
                let width = context.viewport.horizontal(nested.viewport.width);
                let height = context.viewport.vertical(nested.viewport.height);
                if width <= 0.0 || height <= 0.0 {
                    return;
                }
                let Some((view_box_transform, viewport)) = establish_viewport(
                    nested.viewport.view_box.as_ref(),
                    nested.viewport.aspect_ratio.as_ref(),
                    ViewportSize::new(width, height),
                ) else {
                    return;
                };
                if !nested.viewport.overflow_visible {
                    let Some(rect) = tiny_skia::Rect::from_xywh(x, y, width, height) else {
                        return;
                    };
                    let clip = tiny_skia::PathBuilder::from_rect(rect);
                    context.mask = Some(match context.mask.take() {
                        Some(mut mask) => {
                            Arc::make_mut(&mut mask).intersect_path(
                                &clip,
                                SkFillRule::Winding,
                                true,
                                transform,
                            );
                            mask
                        },
                        None => {
                            let Some(mut mask) = Mask::new(canvas.width(), canvas.height()) else {
                                return;
                            };
                            mask.fill_path(&clip, SkFillRule::Winding, true, transform);
                            Arc::new(mask)
                        },
                    });
                }
                context.transform = transform.pre_translate(x, y).pre_concat(view_box_transform);
                context.viewport = viewport;
            }
            if let Some(filter) = node
                .style
                .filter
                .as_ref()
                .and_then(|filter| filter.resolved())
            {
                render_filter_group(node, filter, &context, canvas);
                return;
            }
            let Some(clip) = group_clip(
                &node.style,
                transform,
                &context,
                canvas.width(),
                canvas.height(),
            ) else {
                return;
            };
            with_layer(canvas, &node.style, clip.as_ref(), |canvas| {
                for child in &node.children {
                    render_node(child, &context, canvas);
                }
            });
        },
        SvgTag::Shape(shape) => {
            if node.style.visibility != Visibility::Visible {
                return;
            }
            let Some((path, path_length_scale)) = raster_path(shape, context.viewport, transform)
            else {
                return;
            };
            let context = Context {
                transform,
                ..context.clone()
            };
            render_shape(&path, &node.style, path_length_scale, &context, canvas);
        },
        SvgTag::Image(image) => {
            if node.style.visibility != Visibility::Visible {
                return;
            }
            let Some(pixels) = image.pixmap() else {
                return;
            };
            let Some(rect) =
                Rect::from_xywh(0.0, 0.0, pixels.width() as f32, pixels.height() as f32)
            else {
                return;
            };
            let quality = match image.rendering {
                ImageRendering::Auto => FilterQuality::Bilinear,
                ImageRendering::OptimizeSpeed => FilterQuality::Nearest,
                ImageRendering::OptimizeQuality => FilterQuality::Bicubic,
            };
            let paint = Paint {
                shader: Pattern::new(
                    pixels,
                    SpreadMode::Pad,
                    quality,
                    opacity,
                    Transform::identity(),
                ),
                ..Paint::default()
            };
            canvas.fill_rect(rect, &paint, transform, context.mask.as_deref());
        },
        SvgTag::Text(_) => {},
    }
}

fn group_clip(
    style: &NodeStyle,
    transform: Transform,
    context: &Context<'_>,
    width: u32,
    height: u32,
) -> Option<Option<Mask>> {
    let mut clip = None;
    if let Some(definition) = style.clip_path.as_ref().and_then(|clip| clip.resolved()) {
        clip = Some(clip_mask(
            definition,
            transform,
            context.viewport,
            width,
            height,
        )?);
    }
    if let Some(definition) = style.mask.as_ref().and_then(|mask| mask.resolved()) {
        let mask = paint_mask(definition, transform, context, width, height)?;
        if let Some(clip) = clip.as_mut() {
            intersect_masks(clip, &mask);
        } else {
            clip = Some(mask);
        }
    }
    Some(clip)
}

fn render_filter_group(
    node: &SvgNode,
    definition: &FilterDef,
    context: &Context<'_>,
    canvas: &mut PixmapMut<'_>,
) -> Option<()> {
    // Effects can pull pixels from outside the viewport. Bound the working region to a
    // margin around the canvas before selecting the layer resolution.
    let max_bounds = IntRect::from_xywh(
        -(canvas.width() as i32).saturating_mul(2),
        -(canvas.height() as i32).saturating_mul(2),
        canvas.width().saturating_mul(5),
        canvas.height().saturating_mul(5),
    )?;
    let bounds = pixel_bounds(definition.bounds.transform(context.transform)?)?;
    let bounds = intersect_rects(bounds, max_bounds)?;

    // The graph holds earlier results for named inputs. Allow additional surfaces for
    // the source, a cropped pass, color conversions and the primitive's scratch buffer.
    let graph_bytes = definition
        .passes
        .iter()
        .map(|pass| pass.primitives.len().saturating_add(6).saturating_mul(4))
        .max()
        .unwrap_or(4);
    let content_bytes = 4usize.saturating_add(compositing_bytes_per_pixel(node));
    let image_bytes = definition
        .passes
        .iter()
        .flat_map(|pass| pass.images())
        .map(|image| children_compositing_bytes(&image.children))
        .max()
        .unwrap_or(0);
    let bytes_per_pixel = content_bytes.max(graph_bytes.saturating_add(image_bytes));
    let nested = node.children.iter().any(|child| uses_filters(child)) ||
        definition
            .passes
            .iter()
            .flat_map(|pass| pass.images())
            .any(|image| image.children.iter().any(|child| uses_filters(child))) ||
        node.style
            .mask
            .as_ref()
            .and_then(|mask| mask.resolved())
            .is_some_and(|mut mask| {
                loop {
                    if mask.children.iter().any(|child| uses_filters(child)) {
                        return true;
                    }
                    let Some(next) = mask.mask.as_ref().and_then(|mask| mask.resolved()) else {
                        return false;
                    };
                    mask = next;
                }
            });
    let layer_bytes = if nested {
        context.filter_bytes / 2
    } else {
        context.filter_bytes
    };
    let max_pixels = layer_bytes / bytes_per_pixel;
    let (width, height, sx, sy) =
        if u64::from(bounds.width()) * u64::from(bounds.height()) <= max_pixels as u64 {
            (bounds.width(), bounds.height(), 1.0, 1.0)
        } else {
            if max_pixels == 0 {
                return None;
            }
            let w = f64::from(bounds.width());
            let h = f64::from(bounds.height());
            let downscale = (max_pixels as f64 / (w * h)).sqrt();
            let width = ((w * downscale) as u32).clamp(1, max_pixels as u32);
            let height = ((h * downscale) as u32).clamp(1, max_pixels as u32 / width);
            (
                width,
                height,
                width as f32 / bounds.width() as f32,
                height as f32 / bounds.height() as f32,
            )
        };
    let used_bytes = width as usize * height as usize * bytes_per_pixel;
    let to_layer =
        Transform::from_scale(sx, sy).pre_translate(-(bounds.x() as f32), -(bounds.y() as f32));
    let transform = to_layer.pre_concat(context.transform);
    let layer_context = Context {
        base: to_layer.pre_concat(context.base),
        transform,
        mask: None,
        filter_bytes: context.filter_bytes - used_bytes,
        ..context.clone()
    };
    let mut layer = Pixmap::new(width, height)?;
    for child in &node.children {
        render_node(child, &layer_context, &mut layer.as_mut());
    }
    for pass in &definition.passes {
        filter::apply(pass, transform, &mut layer, |image, transform, target| {
            let image_context = Context {
                base: transform,
                transform,
                ..layer_context.clone()
            };
            for child in &image.children {
                render_node(child, &image_context, target);
            }
        });
    }
    if let Some(mask) = group_clip(&node.style, transform, &layer_context, width, height)? {
        layer.apply_mask(&mask);
    }
    canvas.draw_pixmap(
        0,
        0,
        layer.as_ref(),
        &PixmapPaint {
            opacity: node.style.opacity.get(),
            blend_mode: node.style.blend_mode,
            quality: FilterQuality::Bilinear,
        },
        Transform::from_translate(bounds.x() as f32, bounds.y() as f32)
            .pre_scale(sx.recip(), sy.recip()),
        context.mask.as_deref(),
    );
    Some(())
}

fn clip_mask(
    clip: &ClipPathDef,
    transform: Transform,
    viewport: ViewportSize,
    width: u32,
    height: u32,
) -> Option<Mask> {
    let mut mask = Mask::new(width, height)?;
    for child in &clip.children {
        match child {
            ClipChild::Shape(child) => {
                let transform = transform.pre_concat(node_transform(&child.transforms));
                if !is_invertible(&transform) {
                    continue;
                }
                if let Some((path, _)) = raster_path(&child.shape, viewport, transform) {
                    mask.fill_path(
                        &path,
                        fill_rule(child.fill_rule),
                        child.anti_alias,
                        transform,
                    );
                }
            },
            ClipChild::Group {
                transforms,
                content,
            } => {
                let transform = transform.pre_concat(node_transform(transforms));
                if !is_invertible(&transform) {
                    continue;
                }
                let group = clip_mask(content, transform, viewport, width, height)?;
                for (coverage, child) in mask.data_mut().iter_mut().zip(group.data()) {
                    let a = u16::from(*coverage);
                    let b = u16::from(*child);
                    *coverage = (a + b - (a * b + 127) / 255) as u8;
                }
            },
        }
    }
    if let Some(parent) = clip.clip_path.as_ref().and_then(|clip| clip.resolved()) {
        let intersection = clip_mask(parent, transform, viewport, width, height)?;
        intersect_masks(&mut mask, &intersection);
    }
    Some(mask)
}

fn clip_workspace_bytes(clip: &ClipPathDef) -> usize {
    let mut peak = clip
        .clip_path
        .as_ref()
        .and_then(|clip| clip.resolved())
        .map_or(0, clip_workspace_bytes);
    for child in &clip.children {
        if let ClipChild::Group { content, .. } = child {
            peak = peak.max(clip_workspace_bytes(content));
        }
    }
    peak.saturating_add(1)
}

fn paint_mask(
    definition: &MaskDef,
    transform: Transform,
    context: &Context<'_>,
    width: u32,
    height: u32,
) -> Option<Mask> {
    if definition.children.is_empty() {
        return Mask::new(width, height);
    }
    let [x, y, region_width, region_height] = definition.rect;
    let region = Rect::from_xywh(x, y, region_width, region_height)?;
    let mut mask = {
        let mut pixmap = Pixmap::new(width, height)?;
        let context = Context {
            transform,
            mask: None,
            ..context.clone()
        };
        for child in &definition.children {
            render_node(child, &context, &mut pixmap.as_mut());
        }
        {
            let mut coverage = Mask::new(width, height)?;
            coverage.fill_path(
                &tiny_skia::PathBuilder::from_rect(region),
                SkFillRule::Winding,
                true,
                transform,
            );
            pixmap.apply_mask(&coverage);
        }
        Mask::from_pixmap(
            pixmap.as_ref(),
            match definition.kind {
                MaskKind::Alpha => MaskType::Alpha,
                MaskKind::Luminance => MaskType::Luminance,
            },
        )
    };
    if let Some(parent) = definition.mask.as_ref().and_then(|mask| mask.resolved()) {
        let intersection = paint_mask(parent, transform, context, width, height)?;
        intersect_masks(&mut mask, &intersection);
    }
    Some(mask)
}

fn intersect_masks(mask: &mut Mask, intersection: &Mask) {
    for (coverage, parent) in mask.data_mut().iter_mut().zip(intersection.data()) {
        *coverage = ((u16::from(*coverage) * u16::from(*parent) + 127) / 255) as u8;
    }
}

fn needs_layer(style: &NodeStyle) -> bool {
    style.opacity.get() < 1.0 || style.isolation || style.blend_mode != BlendMode::SourceOver
}

/// Composite the whole group or shape with its opacity, blend mode and clip coverage.
fn with_layer(
    canvas: &mut PixmapMut,
    style: &NodeStyle,
    clip: Option<&Mask>,
    paint: impl FnOnce(&mut PixmapMut),
) {
    if !needs_layer(style) && clip.is_none() {
        paint(canvas);
        return;
    }
    let Some(mut layer) = Pixmap::new(canvas.width(), canvas.height()) else {
        return;
    };
    paint(&mut layer.as_mut());
    canvas.draw_pixmap(
        0,
        0,
        layer.as_ref(),
        &PixmapPaint {
            opacity: style.opacity.get(),
            blend_mode: style.blend_mode,
            ..Default::default()
        },
        Transform::identity(),
        clip,
    );
}

fn render_shape(
    path: &tiny_skia::Path,
    style: &NodeStyle,
    path_length_scale: f32,
    context: &Context<'_>,
    canvas: &mut PixmapMut,
) {
    let fill = style
        .fill
        .as_ref()
        .and_then(|fill| Some((fill.paint_server.as_ref()?, fill)));
    let stroke = style.stroke.as_ref().and_then(|stroke| {
        let server = stroke.paint_server.as_ref()?;
        let width = context.viewport.other(stroke.width);
        (width > 0.0).then_some((server, stroke, width))
    });
    if fill.is_none() && stroke.is_none() {
        return;
    }
    let render_hints = style.render_hints.as_ref();
    let anti_alias = !matches!(
        render_hints.and_then(|hints| hints.shape_rendering),
        Some(ShapeRendering::OptimizeSpeed | ShapeRendering::CrispEdges)
    );
    let non_scaling_stroke = matches!(
        render_hints.and_then(|hints| hints.vector_effect),
        Some(VectorEffect::NonScalingStroke)
    );
    let paint_order = render_hints
        .and_then(|hints| hints.paint_order)
        .unwrap_or_default();

    // Composite element opacity after rasterizing its paint operations and coverage.
    with_layer(canvas, style, None, |canvas| {
        for operation in paint_order.order {
            match operation {
                PaintOperation::Fill => {
                    let Some((server, fill)) = fill else {
                        continue;
                    };
                    let mut tile = None;
                    let Some(paint) = paint(
                        server,
                        fill.opacity.get(),
                        anti_alias,
                        path,
                        context,
                        &mut tile,
                    ) else {
                        continue;
                    };
                    canvas.fill_path(
                        path,
                        &paint,
                        fill_rule(fill.fill_rule),
                        context.transform,
                        context.mask.as_deref(),
                    );
                },
                PaintOperation::Stroke => {
                    let Some((server, stroke, width)) = stroke else {
                        continue;
                    };
                    let mut tile = None;
                    let Some(mut paint) = paint(
                        server,
                        stroke.opacity.get(),
                        anti_alias,
                        path,
                        context,
                        &mut tile,
                    ) else {
                        continue;
                    };
                    let dash = stroke.dash_array.as_ref().and_then(|dashes| {
                        if !path_length_scale.is_finite() {
                            return None;
                        }
                        let mut dashes: Vec<f32> = dashes
                            .iter()
                            .map(|dash| context.viewport.other(*dash) * path_length_scale)
                            .collect();
                        if dashes.iter().any(|dash| *dash < 0.0) ||
                            dashes.iter().sum::<f32>() <= 0.0
                        {
                            return None;
                        }
                        if dashes.len() % 2 == 1 {
                            dashes.extend_from_within(..);
                        }
                        StrokeDash::new(
                            dashes,
                            context.viewport.other(stroke.dash_offset) * path_length_scale,
                        )
                    });
                    let sk_stroke = Stroke {
                        width,
                        miter_limit: stroke.miter_limit,
                        line_cap: match stroke.line_cap {
                            LineCap::Butt => SkLineCap::Butt,
                            LineCap::Round => SkLineCap::Round,
                            LineCap::Square => SkLineCap::Square,
                        },
                        line_join: match stroke.line_join {
                            LineJoin::Miter | LineJoin::Arcs => SkLineJoin::Miter,
                            LineJoin::MiterClip => SkLineJoin::MiterClip,
                            LineJoin::Round => SkLineJoin::Round,
                            LineJoin::Bevel => SkLineJoin::Bevel,
                        },
                        dash,
                    };
                    if non_scaling_stroke {
                        // The stroke is drawn in the coordinate system of the outer `<svg>` box.
                        let Some(to_host) = context
                            .base
                            .invert()
                            .map(|inverse| inverse.pre_concat(context.transform))
                        else {
                            continue;
                        };
                        let Some(host_path) = path.clone().transform(to_host) else {
                            continue;
                        };
                        paint.shader.transform(to_host);
                        canvas.stroke_path(
                            &host_path,
                            &paint,
                            &sk_stroke,
                            context.base,
                            context.mask.as_deref(),
                        );
                    } else {
                        canvas.stroke_path(
                            path,
                            &paint,
                            &sk_stroke,
                            context.transform,
                            context.mask.as_deref(),
                        );
                    }
                },
                // Markers come in a later step.
                PaintOperation::Markers => {},
            }
        }
    });
}

fn fill_rule(rule: FillRule) -> SkFillRule {
    match rule {
        FillRule::NonZero => SkFillRule::Winding,
        FillRule::EvenOdd => SkFillRule::EvenOdd,
    }
}

fn paint<'tile>(
    server: &PaintServer,
    opacity: f32,
    anti_alias: bool,
    path: &tiny_skia::Path,
    context: &Context<'_>,
    tile: &'tile mut Option<Pixmap>,
) -> Option<Paint<'tile>> {
    let pattern = match server {
        PaintServer::Pattern(pattern) => Some(pattern),
        PaintServer::Ref { id, .. } => context.tree.patterns.get(id.as_str()),
        _ => None,
    };
    if let Some(pattern) = pattern {
        let (pixmap, transform) = pattern_tile(pattern, context)?;
        // Based on Armature's pattern sampling in resvg (AR-001). Axis-aligned tiles
        // must not sample colors from the opposite edge at a repetition boundary.
        let quality = if transform.kx == 0.0 && transform.ky == 0.0 {
            FilterQuality::Nearest
        } else {
            FilterQuality::Bicubic
        };
        let shader = Pattern::new(
            tile.insert(pixmap).as_ref(),
            SpreadMode::Repeat,
            quality,
            opacity,
            transform,
        );
        return Some(Paint {
            shader,
            anti_alias,
            ..Paint::default()
        });
    }

    let solid = |color| Shader::SolidColor(paint_color(color, opacity));
    let shader = match server {
        PaintServer::Solid(color) => solid(*color),
        PaintServer::Gradient(gradient) => {
            gradient_shader(gradient, opacity, path, context.viewport, None)?
        },
        PaintServer::Ref { id, fallback } => {
            if let Some(gradient) = context.tree.gradients.get(id.as_str()) {
                gradient_shader(gradient, opacity, path, context.viewport, *fallback)?
            } else {
                solid((*fallback)?)
            }
        },
        PaintServer::Pattern(_) | PaintServer::ContextFill | PaintServer::ContextStroke => {
            return None;
        },
    };
    Some(Paint {
        shader,
        anti_alias,
        ..Default::default()
    })
}

fn pattern_tile(pattern: &PatternDef, context: &Context<'_>) -> Option<(Pixmap, Transform)> {
    let transform = node_transform(&pattern.transforms);
    if !is_invertible(&transform) {
        return None;
    }
    let (sx, sy) = context.transform.pre_concat(transform).get_scale();
    let [x, y, width, height] = pattern.rect;
    let requested_width = (f64::from(width) * f64::from(sx)).round();
    let requested_height = (f64::from(height) * f64::from(sy)).round();
    if !requested_width.is_finite() ||
        !requested_height.is_finite() ||
        requested_width < 1.0 ||
        requested_height < 1.0
    {
        return None;
    }
    let bytes_per_pixel = 4usize.saturating_add(children_compositing_bytes(&pattern.children));
    let tile_bytes = if !context.tree.patterns.is_empty() ||
        pattern.children.iter().any(|node| uses_patterns(node))
    {
        // Leave room for nested tiles while this tile and its compositor layers are live.
        context.pattern_bytes / 2
    } else {
        context.pattern_bytes
    };
    let max_pixels = tile_bytes / bytes_per_pixel;
    if max_pixels == 0 {
        return None;
    }
    let downscale = (max_pixels as f64 / (requested_width * requested_height))
        .sqrt()
        .min(1.0);
    let pixel_width = ((requested_width * downscale) as u32).clamp(1, max_pixels as u32);
    let pixel_height =
        ((requested_height * downscale) as u32).clamp(1, max_pixels as u32 / pixel_width);
    let mut tile = Pixmap::new(pixel_width, pixel_height)?;
    let (sx, sy) = if downscale < 1.0 {
        (pixel_width as f32 / width, pixel_height as f32 / height)
    } else {
        (sx, sy)
    };
    let tile_transform = Transform::from_scale(sx, sy);
    let remaining =
        context.pattern_bytes - pixel_width as usize * pixel_height as usize * bytes_per_pixel;
    let tile_context = Context {
        base: tile_transform,
        transform: tile_transform,
        mask: None,
        pattern_bytes: remaining,
        ..context.clone()
    };
    for child in &pattern.children {
        render_node(child, &tile_context, &mut tile.as_mut());
    }
    // The normalized tile content starts at its origin. Place the raster back into user
    // space before the shape's transform is applied to both the path and the shader.
    let mapping = transform
        .pre_translate(x, y)
        .pre_scale(sx.recip(), sy.recip());
    Some((tile, mapping))
}

fn paint_color(color: svgtypes::Color, opacity: f32) -> Color {
    let alpha = (color.alpha as f32 / 255.0 * opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color::from_rgba8(color.red, color.green, color.blue, alpha)
}

fn gradient_shader(
    gradient: &GradientDef,
    opacity: f32,
    path: &tiny_skia::Path,
    viewport: ViewportSize,
    fallback: Option<svgtypes::Color>,
) -> Option<Shader<'static>> {
    let mut transform = node_transform(&gradient.transforms);
    if !is_invertible(&transform) {
        return fallback.map(|color| Shader::SolidColor(paint_color(color, opacity)));
    }
    let viewport = if gradient.object_bounding_box {
        let bounds = path.compute_tight_bounds()?;
        if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
            return None;
        }
        let object_box = Transform::from_row(
            bounds.width(),
            0.0,
            0.0,
            bounds.height(),
            bounds.left(),
            bounds.top(),
        );
        transform = object_box.pre_concat(transform);
        ViewportSize::new(1.0, 1.0)
    } else {
        viewport
    };
    transform.invert()?;
    let last_color = || {
        Some(Shader::SolidColor(paint_color(
            gradient.stops.last()?.color,
            opacity,
        )))
    };
    let stops = gradient
        .stops
        .iter()
        .map(|stop| GradientStop::new(stop.offset, paint_color(stop.color, opacity)))
        .collect();
    let spread = match gradient.spread {
        GradientSpread::Pad => SpreadMode::Pad,
        GradientSpread::Reflect => SpreadMode::Reflect,
        GradientSpread::Repeat => SpreadMode::Repeat,
    };
    let point = |x, y| tiny_skia::Point::from_xy(viewport.horizontal(x), viewport.vertical(y));
    match gradient.kind {
        GradientKind::Linear { x1, y1, x2, y2 } => {
            let start = point(x1, y1);
            let end = point(x2, y2);
            if start == end {
                return last_color();
            }
            LinearGradient::new(start, end, stops, spread, transform)
        },
        GradientKind::Radial {
            cx,
            cy,
            r,
            fx,
            fy,
            fr,
        } => {
            let radius = viewport.other(r);
            if radius <= 0.0 {
                return last_color();
            }
            RadialGradient::new(
                point(fx, fy),
                viewport.other(fr).max(0.0),
                point(cx, cy),
                radius,
                stops,
                spread,
                transform,
            )
        },
    }
}

fn raster_path(
    shape: &Shape,
    viewport: ViewportSize,
    transform: Transform,
) -> Option<(Cow<'_, tiny_skia::Path>, f32)> {
    if let Shape::ResolvedPath(path) = shape {
        return Some((Cow::Borrowed(path.as_ref()), 1.0));
    }
    let (scale_x, scale_y) = transform.get_scale();
    let scale = f64::from(scale_x.max(scale_y).max(f32::EPSILON));
    let outline = shape_path(shape, viewport, 0.1 / scale);
    let path = to_tiny_skia(&outline)?;
    Some((Cow::Owned(path), shape_path_length_scale(shape, &outline)))
}

fn shape_path_length_scale(shape: &Shape, bez_path: &kurbo::BezPath) -> f32 {
    let Some(declared) = shape
        .path_length()
        .filter(|value| value.is_finite() && *value >= 0.0)
    else {
        return 1.0;
    };
    if declared == 0.0 {
        return f32::INFINITY;
    }
    let actual = bez_path.perimeter(0.1) as f32;
    if !actual.is_finite() || actual <= 0.0 {
        return 1.0;
    }
    actual / declared
}

fn is_invertible(transform: &Transform) -> bool {
    // tiny-skia's scale-only fast path can produce an infinite inverse for a zero scale.
    transform
        .invert()
        .is_some_and(|inverse| inverse.is_finite())
}
