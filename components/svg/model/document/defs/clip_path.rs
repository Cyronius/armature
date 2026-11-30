/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use malloc_size_of_derive::MallocSizeOf;

use crate::model::document::DefRef;
use crate::model::element::Shape;
use crate::model::style::paint::FillRule;
use crate::model::transform::TransformOp;

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct ClipPathDef {
    /// Child geometry contributes to the union of the clip path.
    pub children: Vec<ClipChild>,
    /// A clip on the clip path itself intersects its coverage.
    pub clip_path: Option<DefRef<ClipPathDef>>,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub enum ClipChild {
    Shape(ClipShape),
    Group {
        transforms: Vec<TransformOp>,
        content: ClipPathDef,
    },
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct ClipShape {
    pub shape: Shape,
    pub transforms: Vec<TransformOp>,
    pub fill_rule: FillRule,
    pub anti_alias: bool,
}
