/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibMedia/Rust/src/gfx.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Size<T> {
    width: T,
    height: T,
}

pub type IntSize = Size<i32>;

impl<T: Copy> Size<T> {
    pub const fn new(width: T, height: T) -> Self {
        Self { width, height }
    }

    pub const fn width(&self) -> T {
        self.width
    }

    pub const fn height(&self) -> T {
        self.height
    }

    pub fn set_width(&mut self, width: T) {
        self.width = width;
    }

    pub fn set_height(&mut self, height: T) {
        self.height = height;
    }
}

impl Size<i32> {
    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub const fn to_type(self) -> Size<u32> {
        Size::new(self.width as u32, self.height as u32)
    }
}

impl Size<u32> {
    pub const fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub const fn to_type(self) -> Size<i32> {
        Size::new(self.width as i32, self.height as i32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum AlphaType {
    Premultiplied,
    Unpremultiplied,
}
