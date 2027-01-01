/*
 * Copyright (c) 2026-present, the Ladybird developers.
 * Copyright (c) 2024, Gregory Bertilson <zaggy1024@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibMedia/Rust/src/subsampling.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

use std::fmt;

use crate::gfx::Size;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Subsampling {
    x: bool,
    y: bool,
}

impl Subsampling {
    pub const fn yuv420() -> Self {
        Self::new(true, true)
    }

    pub const fn yuv422() -> Self {
        Self::new(true, false)
    }

    pub const fn yuv444() -> Self {
        Self::new(false, false)
    }

    pub const fn new(x: bool, y: bool) -> Self {
        Self { x, y }
    }

    pub const fn x(&self) -> bool {
        self.x
    }

    pub const fn y(&self) -> bool {
        self.y
    }

    pub const fn subsampled_size_of_dimension(subsampled: bool, size: u32) -> u32 {
        let subsampled_as_int = subsampled as u32;
        size.wrapping_add(subsampled_as_int) >> subsampled_as_int
    }

    pub const fn subsampled_size(&self, size: Size<u32>) -> Size<u32> {
        Size::new(
            Self::subsampled_size_of_dimension(self.x(), size.width()),
            Self::subsampled_size_of_dimension(self.y(), size.height()),
        )
    }
}

impl fmt::Display for Subsampling {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.x() {
            return formatter.pad(if self.y() { "4:2:0" } else { "4:2:2" });
        }
        formatter.pad(if self.y() { "4:4:0" } else { "4:4:4" })
    }
}
