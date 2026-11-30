/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod model;
#[forbid(unsafe_code)]
pub mod parse;
mod render;

pub use model::{document, element, geometry, style, transform, units};
pub use render::path::{ViewportSize, shape_path};
pub use render::raster::{max_raster_pixels, render_svg_tree};
pub use tiny_skia;
