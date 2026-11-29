/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Paints an [`SvgTree`] into a tiny-skia pixmap.
//!
//! Armature: step 1 of `docs/armature/svg-native.md`. It handles shapes painted with solid
//! colors, transforms, nested viewports and group opacity. Paint servers, clipping, masking,
//! markers, text and filters come in later steps.

use std::sync::Arc;

use kurbo::Shape as _;
use tiny_skia::{
    FillRule as SkFillRule, LineCap as SkLineCap, LineJoin as SkLineJoin, Mask, Paint, Pixmap,
    PixmapMut, PixmapPaint, Stroke, StrokeDash, Transform,
};

use super::path::{ViewportSize, shape_path, to_tiny_skia};
use crate::model::document::{AspectAlign, AspectRatio, MeetOrSlice, SvgTree, ViewBox};
use crate::model::element::{Container, SvgNode, SvgTag};
use crate::model::style::paint::{FillRule, LineCap, LineJoin};
use crate::model::style::paint_servers::PaintServer;
use crate::model::style::{
    Display, NodeStyle, PaintOperation, ShapeRendering, VectorEffect, Visibility,
};
use crate::model::transform::TransformOp;

// The raster and the largest live stack of opacity layers and clip masks share this budget.
const MAX_RASTER_BYTES: usize = 64 * 1024 * 1024;

pub fn max_raster_pixels(tree: &SvgTree) -> u32 {
    let extra_bytes = tree
        .root
        .children
        .iter()
        .map(|node| compositing_bytes_per_pixel(node))
        .max()
        .unwrap_or(0);
    (MAX_RASTER_BYTES / 4usize.saturating_add(extra_bytes)).max(1) as u32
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
    let own = 4 * usize::from(opacity < 1.0) + usize::from(clipped);
    own.saturating_add(
        node.children
            .iter()
            .map(|child| compositing_bytes_per_pixel(child))
            .max()
            .unwrap_or(0),
    )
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
        base: transform,
        transform: transform.pre_concat(view_box_transform),
        viewport,
        mask: None,
    };
    // The outer `<svg>` is a CSS box: its own opacity and transform are applied by CSS.
    for child in &tree.root.children {
        render_node(child, &context, pixmap);
    }
}

#[derive(Clone)]
struct Context {
    /// The transform from CSS pixels of the outer `<svg>` box to device pixels.
    base: Transform,
    /// The transform from the current user space to device pixels.
    transform: Transform,
    /// The current SVG viewport, which percentages refer to.
    viewport: ViewportSize,
    /// The clip of the enclosing nested viewports, if any.
    mask: Option<Arc<Mask>>,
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

fn render_node(node: &SvgNode, context: &Context, canvas: &mut PixmapMut) {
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
            with_opacity(canvas, opacity, |canvas| {
                for child in &node.children {
                    render_node(child, &context, canvas);
                }
            });
        },
        SvgTag::Shape(shape) => {
            if node.style.visibility != Visibility::Visible {
                return;
            }
            let (scale_x, scale_y) = transform.get_scale();
            let scale = scale_x.max(scale_y).max(f32::EPSILON) as f64;
            let bez_path = shape_path(shape, context.viewport, 0.1 / scale);
            let Some(path) = to_tiny_skia(&bez_path) else {
                return;
            };
            let path_length_scale = shape_path_length_scale(shape, &bez_path);
            let context = Context {
                transform,
                ..context.clone()
            };
            render_shape(
                &path,
                &node.style,
                opacity,
                path_length_scale,
                &context,
                canvas,
            );
        },
        // Text and images come in later steps.
        SvgTag::Text(_) | SvgTag::Image(_) => {},
    }
}

/// Run `paint` on `canvas`, or on a layer that is then composited with `opacity`.
fn with_opacity(canvas: &mut PixmapMut, opacity: f32, paint: impl FnOnce(&mut PixmapMut)) {
    if opacity >= 1.0 {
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
            opacity,
            ..Default::default()
        },
        Transform::identity(),
        None,
    );
}

fn render_shape(
    path: &tiny_skia::Path,
    style: &NodeStyle,
    opacity: f32,
    path_length_scale: f32,
    context: &Context,
    canvas: &mut PixmapMut,
) {
    let fill = style
        .fill
        .as_ref()
        .and_then(|fill| Some((solid_color(fill.paint_server.as_ref()?)?, fill)));
    let stroke = style.stroke.as_ref().and_then(|stroke| {
        let color = solid_color(stroke.paint_server.as_ref()?)?;
        let width = context.viewport.other(stroke.width);
        (width > 0.0).then_some((color, stroke, width))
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
    with_opacity(canvas, opacity, |canvas| {
        for operation in paint_order.order {
            match operation {
                PaintOperation::Fill => {
                    let Some((color, fill)) = fill else {
                        continue;
                    };
                    let paint = paint(color, fill.opacity.get(), anti_alias);
                    let rule = match fill.fill_rule {
                        FillRule::NonZero => SkFillRule::Winding,
                        FillRule::EvenOdd => SkFillRule::EvenOdd,
                    };
                    canvas.fill_path(
                        path,
                        &paint,
                        rule,
                        context.transform,
                        context.mask.as_deref(),
                    );
                },
                PaintOperation::Stroke => {
                    let Some((color, stroke, width)) = stroke else {
                        continue;
                    };
                    let paint = paint(color, stroke.opacity.get(), anti_alias);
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

fn paint(color: svgtypes::Color, opacity: f32, anti_alias: bool) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias,
        ..Default::default()
    };
    let alpha = (color.alpha as f32 / 255.0 * opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    paint.set_color_rgba8(color.red, color.green, color.blue, alpha);
    paint
}

/// The color that `server` paints with. Paint servers other than a solid color come later; until
/// then, a reference paints its fallback color.
fn solid_color(server: &PaintServer) -> Option<svgtypes::Color> {
    match server {
        PaintServer::Solid(color) => Some(*color),
        PaintServer::Ref { fallback, .. } => *fallback,
        PaintServer::Gradient(_) |
        PaintServer::Pattern(_) |
        PaintServer::ContextFill |
        PaintServer::ContextStroke => None,
    }
}

fn shape_path_length_scale(shape: &crate::model::element::Shape, bez_path: &kurbo::BezPath) -> f32 {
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
    transform.invert().is_some()
}
