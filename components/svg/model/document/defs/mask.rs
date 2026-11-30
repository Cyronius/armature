/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use malloc_size_of_derive::MallocSizeOf;

use crate::model::document::DefRef;
use crate::model::element::SvgNode;

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct MaskDef {
    /// Mask origin and size in the target element's user space.
    pub rect: [f32; 4],
    pub kind: MaskKind,
    #[conditional_malloc_size_of]
    pub children: Vec<Arc<SvgNode>>,
    pub mask: Option<DefRef<MaskDef>>,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum MaskKind {
    Alpha,
    Luminance,
}
