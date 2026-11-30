/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod paint;
pub mod paint_servers;

use malloc_size_of_derive::MallocSizeOf;

pub use self::paint::{FillParams, MarkerRefs, StrokeParams};
use crate::model::document::{ClipPathDef, DefRef, FilterDef, MaskDef};
use crate::model::units::Opacity;

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct NodeStyle {
    pub visibility: Visibility,
    pub display: Display,
    pub fill: Option<FillParams>,
    pub stroke: Option<StrokeParams>,
    pub render_hints: Option<RenderHints>,
    pub clip_path: Option<DefRef<ClipPathDef>>,
    pub mask: Option<DefRef<MaskDef>>,
    pub filter: Option<DefRef<FilterDef>>,
    pub opacity: Opacity,
    pub isolation: bool,
    #[ignore_malloc_size_of = "Plain enum"]
    pub blend_mode: tiny_skia::BlendMode,
    pub markers: Option<MarkerRefs>,
}

impl Default for NodeStyle {
    fn default() -> Self {
        NodeStyle {
            visibility: Visibility::Visible,
            display: Display::Inline,
            fill: None,
            stroke: None,
            render_hints: None,
            clip_path: None,
            mask: None,
            filter: None,
            opacity: Opacity::ONE,
            isolation: false,
            blend_mode: tiny_skia::BlendMode::SourceOver,
            markers: None,
        }
    }
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum Visibility {
    Visible,
    Hidden,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum Display {
    Inline,
    Block,
    None,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct RenderHints {
    pub vector_effect: Option<VectorEffect>,
    pub color_rendering: Option<ColorRendering>,
    pub color_interpolation: Option<ColorInterpolation>,
    pub shape_rendering: Option<ShapeRendering>,
    pub paint_order: Option<PaintOrder>,
    pub text_rendering: Option<TextRendering>,
    pub image_rendering: Option<ImageRendering>,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum VectorEffect {
    None,
    NonScalingStroke,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum ColorRendering {
    Auto,
    OptimizeSpeed,
    OptimizeQuality,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum ColorInterpolation {
    Auto,
    Srgb,
    LinearRGB,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum ShapeRendering {
    Auto,
    OptimizeSpeed,
    CrispEdges,
    GeometricPrecision,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub struct PaintOrder {
    pub order: [PaintOperation; 3],
}

impl Default for PaintOrder {
    fn default() -> Self {
        PaintOrder {
            order: [
                PaintOperation::Fill,
                PaintOperation::Stroke,
                PaintOperation::Markers,
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum PaintOperation {
    Fill,
    Stroke,
    Markers,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum TextRendering {
    Auto,
    OptimizeSpeed,
    OptimizeLegibility,
    GeometricPrecision,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum ImageRendering {
    Auto,
    OptimizeSpeed,
    OptimizeQuality,
}
