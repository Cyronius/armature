/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use malloc_size_of_derive::MallocSizeOf;

use crate::model::units::Id;

mod clip_path;
pub mod filter;
mod gradient;
mod marker;
mod mask;
mod pattern;

pub use self::clip_path::{ClipChild, ClipPathDef, ClipShape};
pub use self::filter::{FilterDef, FilterImage, FilterPass};
pub use self::gradient::{GradientDef, GradientKind, GradientSpread, GradientStop};
pub use self::marker::MarkerDef;
pub use self::mask::{MaskDef, MaskKind};
pub use self::pattern::PatternDef;

#[derive(Debug, MallocSizeOf)]
pub enum DefRef<T> {
    // Raw '#id' (without '#'), not resolved yet.
    Ref(Id),
    // Typed definition, resolved
    Resolved(#[conditional_malloc_size_of] Arc<T>),
}

impl<T> Clone for DefRef<T> {
    fn clone(&self) -> Self {
        match self {
            DefRef::Ref(id) => DefRef::Ref(id.clone()),
            DefRef::Resolved(def) => DefRef::Resolved(Arc::clone(def)),
        }
    }
}

impl<T> PartialEq for DefRef<T> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (DefRef::Ref(a), DefRef::Ref(b)) => a == b,
            (DefRef::Resolved(a), DefRef::Resolved(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl<T> DefRef<T> {
    pub fn resolved(&self) -> Option<&T> {
        match self {
            DefRef::Resolved(def) => Some(def.as_ref()),
            DefRef::Ref(_) => None,
        }
    }
}
