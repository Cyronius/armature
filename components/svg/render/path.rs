/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The outline of each basic shape and path, in user units.
//!
//! Armature: this is meant to become the one shape builder that layout, painting and script's
//! geometry methods share (see `docs/armature/svg-native.md`).

use std::f64::consts::FRAC_PI_2;

use kurbo::{Arc, BezPath, PathEl, Point as KurboPoint, Shape as _, SvgArc, Vec2};
use malloc_size_of_derive::MallocSizeOf;

use crate::model::element::{Circle, Ellipse as SvgEllipse, Line, Path, Rectangle, Shape};
use crate::model::geometry::{PathCommand, PathData, Point};
use crate::model::units::Length;

/// The size of the SVG viewport that percentages refer to.
#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub struct ViewportSize {
    pub width: f32,
    pub height: f32,
}

impl ViewportSize {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// The basis for percentages that are neither horizontal nor vertical.
    ///
    /// <https://svgwg.org/svg2-draft/coords.html#Units>
    pub fn diagonal(&self) -> f32 {
        ((self.width * self.width + self.height * self.height) / 2.0).sqrt()
    }

    pub fn horizontal(&self, length: Length) -> f32 {
        length.resolve(self.width)
    }

    pub fn vertical(&self, length: Length) -> f32 {
        length.resolve(self.height)
    }

    pub fn other(&self, length: Length) -> f32 {
        length.resolve(self.diagonal())
    }
}

/// The outline of `shape` in its user space. `tolerance` is the largest distance, in user units,
/// that a flattened arc may stray from the true curve.
pub fn shape_path(shape: &Shape, viewport: ViewportSize, tolerance: f64) -> BezPath {
    match shape {
        Shape::Rect(rect) => rect_path(rect, viewport, tolerance),
        Shape::Circle(circle) => circle_path(circle, viewport, tolerance),
        Shape::Ellipse(ellipse) => ellipse_path(ellipse, viewport, tolerance),
        Shape::Line(line) => line_path(line, viewport),
        Shape::Polyline(polyline) => points_path(&polyline.points, false),
        Shape::Polygon(polygon) => points_path(&polygon.points, true),
        Shape::Path(Path { path, .. }) => path_data(path, tolerance),
        Shape::ResolvedPath(path) => {
            let point = |p: tiny_skia::Point| KurboPoint::new(f64::from(p.x), f64::from(p.y));
            let mut output = BezPath::new();
            for segment in path.segments() {
                match segment {
                    tiny_skia::PathSegment::MoveTo(to) => output.move_to(point(to)),
                    tiny_skia::PathSegment::LineTo(to) => output.line_to(point(to)),
                    tiny_skia::PathSegment::QuadTo(control, to) => {
                        output.quad_to(point(control), point(to));
                    },
                    tiny_skia::PathSegment::CubicTo(first, second, to) => {
                        output.curve_to(point(first), point(second), point(to));
                    },
                    tiny_skia::PathSegment::Close => output.close_path(),
                }
            }
            output
        },
    }
}

/// <https://svgwg.org/svg2-draft/shapes.html#RectElement>
fn rect_path(rect: &Rectangle, viewport: ViewportSize, tolerance: f64) -> BezPath {
    let x = viewport.horizontal(rect.x) as f64;
    let y = viewport.vertical(rect.y) as f64;
    let width = viewport.horizontal(rect.width) as f64;
    let height = viewport.vertical(rect.height) as f64;
    if width <= 0.0 || height <= 0.0 {
        return BezPath::new();
    }

    // Like script's geometry methods, radius percentages refer to the rect's own size. An auto
    // radius takes the other one, and each is then clamped to half the side.
    let rx = rect.rx.map(|rx| rx.resolve(width as f32) as f64);
    let ry = rect.ry.map(|ry| ry.resolve(height as f32) as f64);
    let (rx, ry) = (rx.or(ry).unwrap_or(0.0), ry.or(rx).unwrap_or(0.0));
    let (rx, ry) = (rx.clamp(0.0, width / 2.0), ry.clamp(0.0, height / 2.0));
    if rx <= 0.0 || ry <= 0.0 {
        return kurbo::Rect::new(x, y, x + width, y + height).to_path(tolerance);
    }

    let mut path = BezPath::new();
    path.move_to((x + rx, y));
    path.line_to((x + width - rx, y));
    append_corner(
        &mut path,
        (x + width - rx, y + ry),
        rx,
        ry,
        -FRAC_PI_2,
        tolerance,
    );
    path.line_to((x + width, y + height - ry));
    append_corner(
        &mut path,
        (x + width - rx, y + height - ry),
        rx,
        ry,
        0.0,
        tolerance,
    );
    path.line_to((x + rx, y + height));
    append_corner(
        &mut path,
        (x + rx, y + height - ry),
        rx,
        ry,
        FRAC_PI_2,
        tolerance,
    );
    path.line_to((x, y + ry));
    append_corner(
        &mut path,
        (x + rx, y + ry),
        rx,
        ry,
        2.0 * FRAC_PI_2,
        tolerance,
    );
    path.close_path();
    path
}

/// Append a clockwise quarter ellipse around `center`, starting at `start_angle`.
fn append_corner(
    path: &mut BezPath,
    center: (f64, f64),
    rx: f64,
    ry: f64,
    start_angle: f64,
    tolerance: f64,
) {
    let arc = Arc::new(center, Vec2::new(rx, ry), start_angle, FRAC_PI_2, 0.0);
    arc.to_cubic_beziers(tolerance, |p1, p2, p| path.curve_to(p1, p2, p));
}

/// <https://svgwg.org/svg2-draft/shapes.html#CircleElement>
fn circle_path(circle: &Circle, viewport: ViewportSize, tolerance: f64) -> BezPath {
    let r = viewport.other(circle.r) as f64;
    if r <= 0.0 {
        return BezPath::new();
    }
    let center = (
        viewport.horizontal(circle.cx) as f64,
        viewport.vertical(circle.cy) as f64,
    );
    ellipse_outline(center, r, r, tolerance)
}

/// <https://svgwg.org/svg2-draft/shapes.html#EllipseElement>
fn ellipse_path(ellipse: &SvgEllipse, viewport: ViewportSize, tolerance: f64) -> BezPath {
    // An auto radius takes the used value of the other one.
    let rx = ellipse.rx.map(|rx| viewport.horizontal(rx) as f64);
    let ry = ellipse.ry.map(|ry| viewport.vertical(ry) as f64);
    let (rx, ry) = (rx.or(ry).unwrap_or(0.0), ry.or(rx).unwrap_or(0.0));
    if rx <= 0.0 || ry <= 0.0 {
        return BezPath::new();
    }
    let center = (
        viewport.horizontal(ellipse.cx) as f64,
        viewport.vertical(ellipse.cy) as f64,
    );
    ellipse_outline(center, rx, ry, tolerance)
}

/// An ellipse that starts at its rightmost point and runs clockwise, like the SVG equivalent
/// path, so that dashes start in the same place.
fn ellipse_outline(center: (f64, f64), rx: f64, ry: f64, tolerance: f64) -> BezPath {
    // Use the same four quarter arcs as usvg so documents that mix the two renderers
    // get the same path approximation at the default scale.
    let (cx, cy) = center;
    let start = KurboPoint::new(cx + rx, cy);
    let mut path = BezPath::new();
    path.move_to(start);
    let mut from = start;
    for to in [
        KurboPoint::new(cx, cy + ry),
        KurboPoint::new(cx - rx, cy),
        KurboPoint::new(cx, cy - ry),
        start,
    ] {
        append_svg_arc(
            &mut path,
            SvgArc {
                from,
                to,
                radii: Vec2::new(rx, ry),
                x_rotation: 0.0,
                large_arc: false,
                sweep: true,
            },
            tolerance,
        );
        from = to;
    }
    path.close_path();
    path
}

fn append_svg_arc(path: &mut BezPath, arc: SvgArc, tolerance: f64) {
    match Arc::from_svg_arc(&arc) {
        Some(arc) => arc.to_cubic_beziers(tolerance, |p1, p2, p| path.curve_to(p1, p2, p)),
        // An arc with a zero radius is a straight line.
        None if arc.to != arc.from => path.line_to(arc.to),
        None => {},
    }
}

/// <https://svgwg.org/svg2-draft/shapes.html#LineElement>
fn line_path(line: &Line, viewport: ViewportSize) -> BezPath {
    let mut path = BezPath::new();
    path.move_to((
        viewport.horizontal(line.x1) as f64,
        viewport.vertical(line.y1) as f64,
    ));
    path.line_to((
        viewport.horizontal(line.x2) as f64,
        viewport.vertical(line.y2) as f64,
    ));
    path
}

/// <https://svgwg.org/svg2-draft/shapes.html#PolylineElement>
fn points_path(points: &[Point], close: bool) -> BezPath {
    let mut path = BezPath::new();
    let mut points = points.iter();
    let Some(first) = points.next() else {
        return path;
    };
    path.move_to(to_kurbo(*first));
    for point in points {
        path.line_to(to_kurbo(*point));
    }
    if close {
        path.close_path();
    }
    path
}

/// Path data whose commands are absolute and limited to `M`, `L`, `Q`, `C`, `A` and `Z`.
fn path_data(data: &PathData, tolerance: f64) -> BezPath {
    let mut path = BezPath::new();
    let mut current = KurboPoint::ZERO;
    let mut subpath_start = KurboPoint::ZERO;
    for command in &data.commands {
        match *command {
            PathCommand::MoveTo(point) => {
                current = to_kurbo(point);
                subpath_start = current;
                path.move_to(current);
            },
            PathCommand::LineTo(point) => {
                current = to_kurbo(point);
                path.line_to(current);
            },
            PathCommand::QuadTo(control, point) => {
                current = to_kurbo(point);
                path.quad_to(to_kurbo(control), current);
            },
            PathCommand::CurveTo(control1, control2, point) => {
                current = to_kurbo(point);
                path.curve_to(to_kurbo(control1), to_kurbo(control2), current);
            },
            PathCommand::ArcTo {
                radii,
                x_axis_rotation,
                large_arc,
                sweep,
                to,
            } => {
                let to = to_kurbo(to);
                let arc = SvgArc {
                    from: current,
                    to,
                    radii: Vec2::new(radii.x.abs() as f64, radii.y.abs() as f64),
                    x_rotation: (x_axis_rotation as f64).to_radians(),
                    large_arc,
                    sweep,
                };
                append_svg_arc(&mut path, arc, tolerance);
                current = to;
            },
            PathCommand::Close => {
                path.close_path();
                current = subpath_start;
            },
        }
    }
    path
}

fn to_kurbo(point: Point) -> KurboPoint {
    KurboPoint::new(point.x as f64, point.y as f64)
}

/// Convert a path to its tiny-skia equivalent. Returns `None` for an empty path.
pub(crate) fn to_tiny_skia(path: &BezPath) -> Option<tiny_skia::Path> {
    let mut builder = tiny_skia::PathBuilder::new();
    for element in path.elements() {
        match *element {
            PathEl::MoveTo(p) => builder.move_to(p.x as f32, p.y as f32),
            PathEl::LineTo(p) => builder.line_to(p.x as f32, p.y as f32),
            PathEl::QuadTo(p1, p) => {
                builder.quad_to(p1.x as f32, p1.y as f32, p.x as f32, p.y as f32)
            },
            PathEl::CurveTo(p1, p2, p) => builder.cubic_to(
                p1.x as f32,
                p1.y as f32,
                p2.x as f32,
                p2.y as f32,
                p.x as f32,
                p.y as f32,
            ),
            PathEl::ClosePath => builder.close(),
        }
    }
    builder.finish()
}
