/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use script::layout_dom::ServoLayoutElement;
use servo_svg::element::{
    Circle, Ellipse, Line, Path as SvgPath, Polygon, Polyline, Rectangle, Shape,
};
use servo_svg::geometry::{PathCommand, PathData, Point};
use servo_svg::units::Length;
use style::properties::ComputedValues;
use style::values::computed::Size;
use style::values::computed::svg::PathLength;
use style::values::generics::basic_shape::GenericShapeCommand;
use style::values::generics::length::LengthPercentageOrAuto;
use style::values::specified::DProperty;
use style::values::specified::svg_path::CoordPair;
use web_atoms::{LocalName, local_name};

use crate::svg::primitives::attrs::{from_length_percentage, get_attr, parse_length};

/// Build the shape of a basic shape or path element from its computed style. Geometry
/// properties come from computed style, which includes their presentation attributes; the rest
/// come from attributes.
pub(crate) fn build_shape(
    element: &ServoLayoutElement,
    tag_name: &LocalName,
    style: &ComputedValues,
) -> Option<Shape> {
    let svg = style.get_svg();
    let length =
        |value: &style::values::computed::LengthPercentage| from_length_percentage(value, style);
    let optional_length = |value: &LengthPercentageOrAuto<
        style::values::computed::NonNegativeLengthPercentage,
    >| match value {
        LengthPercentageOrAuto::Auto => Some(None),
        LengthPercentageOrAuto::LengthPercentage(value) => length(&value.0).map(Some),
    };
    let attribute = |name: &LocalName| parse_length(element, name, Some(style)).unwrap_or_default();
    let path_length = match svg.path_length {
        PathLength::None => None,
        PathLength::Length(length) => Some(style.effective_zoom.unzoom(length.0.px())),
    };

    Some(match tag_name {
        &local_name!("rect") => {
            let size = |value: &Size| match value {
                Size::LengthPercentage(value) => length(&value.0),
                _ => Some(Length::ZERO),
            };
            Shape::Rect(Rectangle {
                x: length(&svg.x)?,
                y: length(&svg.y)?,
                width: size(&style.get_position().width)?,
                height: size(&style.get_position().height)?,
                rx: optional_length(&svg.rx)?,
                ry: optional_length(&svg.ry)?,
                path_length,
            })
        },
        &local_name!("circle") => Shape::Circle(Circle {
            cx: length(&svg.cx)?,
            cy: length(&svg.cy)?,
            r: length(&svg.r.0)?,
            path_length,
        }),
        &local_name!("ellipse") => Shape::Ellipse(Ellipse {
            cx: length(&svg.cx)?,
            cy: length(&svg.cy)?,
            rx: optional_length(&svg.rx)?,
            ry: optional_length(&svg.ry)?,
            path_length,
        }),
        &local_name!("line") => Shape::Line(Line {
            x1: attribute(&local_name!("x1")),
            y1: attribute(&local_name!("y1")),
            x2: attribute(&local_name!("x2")),
            y2: attribute(&local_name!("y2")),
            path_length,
        }),
        &local_name!("polyline") => Shape::Polyline(Polyline {
            points: parse_points(element),
            path_length,
        }),
        &local_name!("polygon") => Shape::Polygon(Polygon {
            points: parse_points(element),
            path_length,
        }),
        &local_name!("path") => Shape::Path(SvgPath {
            path: path_data(style),
            path_length,
        }),
        _ => return None,
    })
}

/// <https://svgwg.org/svg2-draft/shapes.html#DataTypePoints>
///
/// Parsing stops at the first error, and an odd final coordinate is ignored.
fn parse_points(element: &ServoLayoutElement) -> Vec<Point> {
    let Some(value) = get_attr(element, &local_name!("points")) else {
        return Vec::new();
    };
    svgtypes::PointsParser::from(value)
        .map(|(x, y)| Point::new(x as f32, y as f32))
        .collect()
}

/// The path of a `<path>`: the `d` property, which includes the presentation attribute.
fn path_data(style: &ComputedValues) -> PathData {
    let DProperty::Path(path) = &style.get_svg().d else {
        return PathData {
            commands: Vec::new(),
        };
    };

    // Reduce the path to absolute M, L, C, A and Z commands.
    let zoom = &style.effective_zoom;
    let point = |point: CoordPair| Point::new(zoom.unzoom(point.x), zoom.unzoom(point.y));
    let mut commands = Vec::new();
    for command in path.normalize(true).commands() {
        use GenericShapeCommand::*;
        commands.push(match *command {
            Move { point: to } => PathCommand::MoveTo(point(to.into())),
            Line { point: to } => PathCommand::LineTo(point(to.into())),
            CubicCurve {
                point: to,
                control1,
                control2,
            } => PathCommand::CurveTo(
                point(control1.into()),
                point(control2.into()),
                point(to.into()),
            ),
            Arc {
                point: to,
                radii,
                arc_sweep,
                arc_size,
                rotate,
            } => {
                let ry = radii.ry.as_ref().copied().unwrap_or(radii.rx);
                PathCommand::ArcTo {
                    radii: Point::new(zoom.unzoom(radii.rx), zoom.unzoom(ry)),
                    x_axis_rotation: rotate,
                    large_arc: arc_size as u8 != 0,
                    sweep: arc_sweep as u8 != 0,
                    to: point(to.into()),
                }
            },
            Close => PathCommand::Close,
            // `normalize(true)` leaves only the commands above.
            HLine { .. } |
            VLine { .. } |
            QuadCurve { .. } |
            SmoothCubic { .. } |
            SmoothQuad { .. } => continue,
        });
    }
    PathData { commands }
}
