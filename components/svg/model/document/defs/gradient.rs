/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use malloc_size_of_derive::MallocSizeOf;

use crate::model::transform::TransformOp;
use crate::model::units::Length;

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct GradientDef {
    pub kind: GradientKind,
    pub object_bounding_box: bool,
    pub spread: GradientSpread,
    pub transforms: Vec<TransformOp>,
    pub stops: Vec<GradientStop>,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub enum GradientKind {
    Linear {
        x1: Length,
        y1: Length,
        x2: Length,
        y2: Length,
    },
    Radial {
        cx: Length,
        cy: Length,
        r: Length,
        fx: Length,
        fy: Length,
        fr: Length,
    },
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum GradientSpread {
    Pad,
    Reflect,
    Repeat,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub struct GradientStop {
    pub offset: f32,
    #[ignore_malloc_size_of = "External Type"]
    pub color: svgtypes::Color,
}
