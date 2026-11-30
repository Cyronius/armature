/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Conversion of computed style into the paint properties of the SVG tree.

use app_units::Au;
use euclid::default::{Point2D, Rect, Size2D};
use servo_svg::style::paint::{FillParams, FillRule, LineCap, LineJoin, StrokeParams};
use servo_svg::style::paint_servers::PaintServer;
use servo_svg::style::{
    Display, NodeStyle, PaintOperation, PaintOrder, RenderHints, ShapeRendering, VectorEffect,
    Visibility,
};
use servo_svg::transform::TransformOp;
use servo_svg::units::{Id, Opacity};
use style::color::{AbsoluteColor, ColorSpace};
use style::computed_values::visibility::T as ComputedVisibility;
use style::properties::ComputedValues;
use style::values::computed::Length as CssLength;
use style::values::computed::basic_shape::{ClipPath, FillRule as ComputedFillRule};
use style::values::computed::svg::{SVGPaint, SVGPaintKind};
use style::values::computed::transform::TransformBox;
use style::values::computed::url::ComputedUrl;
use style::values::generics::svg::{SVGLength, SVGOpacity, SVGPaintFallback, SVGStrokeDashArray};
use style::values::specified::svg::{
    PaintOrder as ComputedPaintOrder, ShapeRendering as ComputedShapeRendering, StrokeLinecap,
    StrokeLinejoin,
};

use crate::style_ext::ComputedValuesExt;
use crate::svg::primitives::attrs::from_length_percentage;

/// Effects that require building the viewport's scene through the SVG image parser.
pub(crate) fn requires_image_paint(
    style: &ComputedValues,
    supports_url: impl Fn(&ComputedUrl) -> bool,
) -> bool {
    let inherited = style.get_inherited_svg();
    let svg = style.get_svg();
    let effects = style.get_effects();
    let supported = |paint: &SVGPaint| match &paint.kind {
        SVGPaintKind::Color(_) | SVGPaintKind::None => true,
        SVGPaintKind::PaintServer(url) => supports_url(url),
        SVGPaintKind::ContextFill | SVGPaintKind::ContextStroke => false,
    };
    !supported(&inherited.fill) ||
        !supported(&inherited.stroke) ||
        !inherited.marker_start.is_none() ||
        !inherited.marker_mid.is_none() ||
        !inherited.marker_end.is_none() ||
        svg.clip_path != ClipPath::None ||
        style.has_mask_image() ||
        !effects.filter.0.is_empty() ||
        effects.mix_blend_mode != style::computed_values::mix_blend_mode::T::Normal ||
        (!matches!(inherited.stroke.kind, SVGPaintKind::None) &&
            svg.vector_effect
                .contains(style::values::specified::VectorEffect::NON_SCALING_STROKE))
}

/// The paint properties of an element.
pub(crate) fn node_style(style: &ComputedValues) -> Option<NodeStyle> {
    let inherited = style.get_inherited_svg();
    let opacity = |value: &SVGOpacity<f32>| match value {
        SVGOpacity::Opacity(value) => Opacity::new(*value),
        SVGOpacity::ContextFillOpacity | SVGOpacity::ContextStrokeOpacity => Opacity::ONE,
    };

    let fill = paint_server(style, &inherited.fill).map(|server| FillParams {
        paint_server: Some(server),
        opacity: opacity(&inherited.fill_opacity),
        fill_rule: match inherited.fill_rule {
            ComputedFillRule::Nonzero => FillRule::NonZero,
            ComputedFillRule::Evenodd => FillRule::EvenOdd,
        },
    });

    let stroke = if let Some(server) = paint_server(style, &inherited.stroke) {
        Some(StrokeParams {
            paint_server: Some(server),
            opacity: opacity(&inherited.stroke_opacity),
            width: match &inherited.stroke_width {
                SVGLength::LengthPercentage(width) => from_length_percentage(&width.0, style)?,
                SVGLength::ContextValue => servo_svg::units::Length::new(1.0),
            },
            line_cap: match inherited.stroke_linecap {
                StrokeLinecap::Butt => LineCap::Butt,
                StrokeLinecap::Round => LineCap::Round,
                StrokeLinecap::Square => LineCap::Square,
            },
            line_join: match inherited.stroke_linejoin {
                StrokeLinejoin::Miter => LineJoin::Miter,
                StrokeLinejoin::Round => LineJoin::Round,
                StrokeLinejoin::Bevel => LineJoin::Bevel,
            },
            miter_limit: inherited.stroke_miterlimit.0,
            dash_array: match &inherited.stroke_dasharray {
                SVGStrokeDashArray::Values(values) if !values.is_empty() => Some(
                    values
                        .iter()
                        .map(|value| from_length_percentage(&value.0, style))
                        .collect::<Option<_>>()?,
                ),
                _ => None,
            },
            dash_offset: match &inherited.stroke_dashoffset {
                SVGLength::LengthPercentage(offset) => from_length_percentage(offset, style)?,
                SVGLength::ContextValue => servo_svg::units::Length::ZERO,
            },
        })
    } else {
        None
    };

    let paint_order = if inherited.paint_order.order_at(0) == ComputedPaintOrder::Normal {
        PaintOrder::default()
    } else {
        let operation = |index| match inherited.paint_order.order_at(index) {
            ComputedPaintOrder::Stroke => PaintOperation::Stroke,
            ComputedPaintOrder::Markers => PaintOperation::Markers,
            ComputedPaintOrder::Fill | ComputedPaintOrder::Normal => PaintOperation::Fill,
        };
        PaintOrder {
            order: [operation(0), operation(1), operation(2)],
        }
    };

    Some(NodeStyle {
        visibility: match style.get_inherited_box().visibility {
            ComputedVisibility::Visible => Visibility::Visible,
            _ => Visibility::Hidden,
        },
        display: Display::Inline,
        fill,
        stroke,
        render_hints: Some(RenderHints {
            vector_effect: Some(
                if style
                    .get_svg()
                    .vector_effect
                    .contains(style::values::specified::VectorEffect::NON_SCALING_STROKE)
                {
                    VectorEffect::NonScalingStroke
                } else {
                    VectorEffect::None
                },
            ),
            color_rendering: None,
            color_interpolation: None,
            shape_rendering: Some(match inherited.shape_rendering {
                ComputedShapeRendering::Auto => ShapeRendering::Auto,
                ComputedShapeRendering::Optimizespeed => ShapeRendering::OptimizeSpeed,
                ComputedShapeRendering::Crispedges => ShapeRendering::CrispEdges,
                ComputedShapeRendering::Geometricprecision => ShapeRendering::GeometricPrecision,
            }),
            paint_order: Some(paint_order),
            text_rendering: None,
            image_rendering: None,
        }),
        clip_path: None,
        mask: None,
        filter: None,
        opacity: Opacity::new(style.get_effects().opacity),
        isolation: style.get_box().isolation == style::computed_values::isolation::T::Isolate,
        blend_mode: servo_svg::tiny_skia::BlendMode::SourceOver,
        markers: None,
    })
}

fn paint_server(style: &ComputedValues, paint: &SVGPaint) -> Option<PaintServer> {
    Some(match &paint.kind {
        SVGPaintKind::None => return None,
        SVGPaintKind::Color(color) => PaintServer::Solid(svg_color(style.resolve_color(color))),
        SVGPaintKind::PaintServer(url) => PaintServer::Ref {
            id: Id::new(url.url().and_then(|url| url.fragment()).unwrap_or_default()),
            fallback: match &paint.fallback {
                SVGPaintFallback::Color(color) => Some(svg_color(style.resolve_color(color))),
                SVGPaintFallback::None | SVGPaintFallback::Unset => None,
            },
        },
        SVGPaintKind::ContextFill => PaintServer::ContextFill,
        SVGPaintKind::ContextStroke => PaintServer::ContextStroke,
    })
}

pub(crate) fn svg_color(color: AbsoluteColor) -> svgtypes::Color {
    let color = color.to_color_space(ColorSpace::Srgb);
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    svgtypes::Color::new_rgba(
        channel(color.components.0),
        channel(color.components.1),
        channel(color.components.2),
        channel(color.alpha),
    )
}

/// The transform of an element from its computed `transform`, `transform-origin` and
/// `transform-box`. `object_box` is the object bounding box, for `fill-box`, and `viewport` the
/// size of the nearest SVG viewport, for `view-box`.
///
/// <https://drafts.csswg.org/css-transforms-1/#transform-box>
pub(crate) fn transform(
    style: &ComputedValues,
    object_box: Option<Rect<f32>>,
    viewport: (f32, f32),
) -> Option<TransformOp> {
    let box_style = style.get_box();
    if box_style.transform.0.is_empty() {
        return None;
    }
    let view_box = Rect::new(Point2D::zero(), Size2D::new(viewport.0, viewport.1));
    let reference = match box_style.transform_box {
        TransformBox::ViewBox => view_box,
        TransformBox::ContentBox |
        TransformBox::FillBox |
        TransformBox::BorderBox |
        TransformBox::StrokeBox => object_box.unwrap_or(view_box),
    };

    // Computed lengths are zoomed; SVG user units are not.
    let zoom = &style.effective_zoom;
    let zoomed_reference = Rect::new(
        Point2D::new(
            CssLength::new(zoom.zoom(reference.origin.x)),
            CssLength::new(zoom.zoom(reference.origin.y)),
        ),
        Size2D::new(
            CssLength::new(zoom.zoom(reference.size.width)),
            CssLength::new(zoom.zoom(reference.size.height)),
        ),
    );
    let (matrix, _) = box_style
        .transform
        .to_transform_3d_matrix_f64(Some(&zoomed_reference))
        .ok()?;
    let origin = &box_style.transform_origin;
    let origin_x = reference.origin.x +
        zoom.unzoom(
            origin
                .horizontal
                .to_used_value(Au::from_f32_px(zoom.zoom(reference.size.width)))
                .to_f32_px(),
        );
    let origin_y = reference.origin.y +
        zoom.unzoom(
            origin
                .vertical
                .to_used_value(Au::from_f32_px(zoom.zoom(reference.size.height)))
                .to_f32_px(),
        );
    let unzoom = |value: f64| zoom.unzoom(value as f32);
    let (a, b, c, d) = (
        matrix.m11 as f32,
        matrix.m12 as f32,
        matrix.m21 as f32,
        matrix.m22 as f32,
    );
    let (e, f) = (unzoom(matrix.m41), unzoom(matrix.m42));
    // translate(origin) * matrix * translate(-origin)
    Some(TransformOp::Matrix([
        a,
        b,
        c,
        d,
        e + origin_x - (a * origin_x + c * origin_y),
        f + origin_y - (b * origin_x + d * origin_y),
    ]))
}
