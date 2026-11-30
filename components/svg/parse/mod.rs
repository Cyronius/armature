// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Armature's SVG image parser, based on the usvg SVG resolver.

mod parser;
mod scene;
mod text;
mod tree;

pub use roxmltree;

pub(crate) use self::parser::*;
pub use self::parser::{Error, ImageHrefResolver, Options, decompress_svgz, parse_image_scene};
pub use self::scene::empty_scene;
pub use self::text::FontResolver;
pub(crate) use self::text::*;
pub(crate) use self::tree::*;
pub use self::tree::{Font, FontFamily, FontStretch, FontStyle, FontVariation};
