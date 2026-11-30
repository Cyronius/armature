/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use malloc_size_of_derive::MallocSizeOf;

use crate::model::element::SvgNode;
use crate::model::transform::TransformOp;

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct PatternDef {
    /// Tile origin and size in the shape's user space.
    pub rect: [f32; 4],
    pub transforms: Vec<TransformOp>,
    #[conditional_malloc_size_of]
    pub children: Vec<Arc<SvgNode>>,
}
