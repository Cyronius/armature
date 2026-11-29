/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use malloc_size_of_derive::MallocSizeOf;

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Point {
        Point { x, y }
    }
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum PathCommand {
    MoveTo(Point),
    LineTo(Point),
    QuadTo(Point, Point),
    CurveTo(Point, Point, Point),
    /// An elliptical arc to the end point, as in SVG path data. Armature: kept as an arc so the
    /// renderer can flatten it at the device scale.
    ArcTo {
        radii: Point,
        x_axis_rotation: f32,
        large_arc: bool,
        sweep: bool,
        to: Point,
    },
    Close,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct PathData {
    pub commands: Vec<PathCommand>,
}
