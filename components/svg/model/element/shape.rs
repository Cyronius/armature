/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use malloc_size_of_derive::MallocSizeOf;

use crate::model::geometry::{PathData, Point};
use crate::model::units::Length;

// Geometric shape.
#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub enum Shape {
    Rect(Rectangle),
    Circle(Circle),
    Ellipse(Ellipse),
    Line(Line),
    Polyline(Polyline),
    Polygon(Polygon),
    Path(Path),
    /// Geometry whose lengths and path commands have already been resolved by the parser.
    ResolvedPath(#[conditional_malloc_size_of] Arc<tiny_skia::Path>),
}

impl Shape {
    pub fn path_length(&self) -> Option<f32> {
        match self {
            Self::Rect(shape) => shape.path_length,
            Self::Circle(shape) => shape.path_length,
            Self::Ellipse(shape) => shape.path_length,
            Self::Line(shape) => shape.path_length,
            Self::Polyline(shape) => shape.path_length,
            Self::Polygon(shape) => shape.path_length,
            Self::Path(shape) => shape.path_length,
            // Parsed stroke dashes are already calibrated.
            Self::ResolvedPath(_) => None,
        }
    }
}

// <rect> element
#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Rectangle {
    pub x: Length,
    pub y: Length,
    pub width: Length,
    pub height: Length,
    pub rx: Option<Length>,
    pub ry: Option<Length>,
    pub path_length: Option<f32>,
}

// <circle> element
#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Circle {
    pub cx: Length,
    pub cy: Length,
    pub r: Length,
    pub path_length: Option<f32>,
}

// <ellipse> element
#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Ellipse {
    pub cx: Length,
    pub cy: Length,
    pub rx: Option<Length>,
    pub ry: Option<Length>,
    pub path_length: Option<f32>,
}

// <Line> element
#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Line {
    pub x1: Length,
    pub y1: Length,
    pub x2: Length,
    pub y2: Length,
    pub path_length: Option<f32>,
}

// <polyline> element
#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Polyline {
    pub points: Vec<Point>,
    pub path_length: Option<f32>,
}

// <polygon> element
#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Polygon {
    pub points: Vec<Point>,
    pub path_length: Option<f32>,
}

// <path> element
#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Path {
    pub path: PathData,
    pub path_length: Option<f32>,
}
