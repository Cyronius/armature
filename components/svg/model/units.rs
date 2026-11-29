/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use malloc_size_of_derive::MallocSizeOf;

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub struct Opacity(f32);
impl Opacity {
    pub const ONE: Opacity = Opacity(1.0);

    pub fn new(value: f32) -> Opacity {
        Opacity(value.clamp(0.0, 1.0))
    }

    pub fn get(self) -> f32 {
        self.0
    }
}

impl Default for Opacity {
    fn default() -> Self {
        Opacity::ONE
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, MallocSizeOf)]
pub struct Id(String);

impl Id {
    pub fn new(id: impl Into<String>) -> Id {
        Id(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A length in user units, possibly with a percentage of the current viewport.
///
/// Percentages are kept unresolved because the viewport of the outer `<svg>` is only known once
/// CSS layout has sized it. Which viewport dimension a percentage refers to depends on the
/// property: the renderer resolves it with [`Length::resolve`].
// Armature: upstream's `Length` holds only a number.
#[derive(Debug, Clone, Copy, Default, MallocSizeOf, PartialEq)]
pub struct Length {
    px: f32,
    percent: f32,
    non_negative: bool,
}

impl Length {
    pub const ZERO: Length = Length {
        px: 0.0,
        percent: 0.0,
        non_negative: false,
    };

    pub fn new(value: f32) -> Length {
        Self::with_percentage(value, 0.0)
    }

    /// `px` user units plus `percent` percent of the reference dimension.
    pub fn with_percentage(px: f32, percent: f32) -> Length {
        Length {
            px,
            percent,
            non_negative: false,
        }
    }

    pub fn non_negative(mut self) -> Self {
        self.non_negative = true;
        self
    }

    /// The absolute part of the length.
    pub fn get(self) -> f32 {
        self.px
    }

    pub fn has_percentage(self) -> bool {
        self.percent != 0.0
    }

    /// The length in user units, with percentages taken of `basis`.
    pub fn resolve(self, basis: f32) -> f32 {
        let value = self.px + self.percent * basis / 100.0;
        if self.non_negative {
            value.max(0.0)
        } else {
            value
        }
    }
}
