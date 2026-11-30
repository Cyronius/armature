// Based on usvg's filter model.
// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::sync::Arc;

use malloc_size_of_derive::MallocSizeOf;
use strict_num::PositiveF32;
use svgtypes::Color;
use tiny_skia::{BlendMode, NonZeroRect};

use crate::model::element::SvgNode;

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct FilterDef {
    #[ignore_malloc_size_of = "The rectangle has no heap data"]
    pub bounds: NonZeroRect,
    #[conditional_malloc_size_of]
    pub passes: Vec<Arc<FilterPass>>,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct FilterPass {
    #[ignore_malloc_size_of = "The rectangle has no heap data"]
    pub rect: NonZeroRect,
    pub primitives: Vec<Primitive>,
}

impl FilterPass {
    pub fn images(&self) -> impl Iterator<Item = &FilterImage> {
        self.primitives
            .iter()
            .filter_map(|primitive| match &primitive.kind {
                Kind::Image(image) => Some(image),
                _ => None,
            })
    }
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct FilterImage {
    #[conditional_malloc_size_of]
    pub children: Vec<Arc<SvgNode>>,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Primitive<I = FilterImage> {
    #[ignore_malloc_size_of = "The rectangle has no heap data"]
    pub rect: NonZeroRect,
    pub color_interpolation: ColorInterpolation,
    pub result: String,
    pub kind: Kind<I>,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub enum Kind<I = FilterImage> {
    Blend(Blend),
    ColorMatrix(ColorMatrix),
    ComponentTransfer(ComponentTransfer),
    Composite(Composite),
    ConvolveMatrix(ConvolveMatrix),
    DiffuseLighting(DiffuseLighting),
    DisplacementMap(DisplacementMap),
    DropShadow(DropShadow),
    Flood(Flood),
    GaussianBlur(GaussianBlur),
    Image(I),
    Merge(Merge),
    Morphology(Morphology),
    Offset(Offset),
    SpecularLighting(SpecularLighting),
    Tile(Tile),
    Turbulence(Turbulence),
}

impl<I> Kind<I> {
    pub(crate) fn map_image<O>(&self, map: impl FnOnce(&I) -> O) -> Kind<O> {
        match self {
            Kind::Blend(effect) => Kind::Blend(effect.clone()),
            Kind::ColorMatrix(effect) => Kind::ColorMatrix(effect.clone()),
            Kind::ComponentTransfer(effect) => Kind::ComponentTransfer(effect.clone()),
            Kind::Composite(effect) => Kind::Composite(effect.clone()),
            Kind::ConvolveMatrix(effect) => Kind::ConvolveMatrix(effect.clone()),
            Kind::DiffuseLighting(effect) => Kind::DiffuseLighting(effect.clone()),
            Kind::DisplacementMap(effect) => Kind::DisplacementMap(effect.clone()),
            Kind::DropShadow(effect) => Kind::DropShadow(effect.clone()),
            Kind::Flood(effect) => Kind::Flood(effect.clone()),
            Kind::GaussianBlur(effect) => Kind::GaussianBlur(effect.clone()),
            Kind::Image(effect) => Kind::Image(map(effect)),
            Kind::Merge(effect) => Kind::Merge(effect.clone()),
            Kind::Morphology(effect) => Kind::Morphology(effect.clone()),
            Kind::Offset(effect) => Kind::Offset(effect.clone()),
            Kind::SpecularLighting(effect) => Kind::SpecularLighting(effect.clone()),
            Kind::Tile(effect) => Kind::Tile(effect.clone()),
            Kind::Turbulence(effect) => Kind::Turbulence(effect.clone()),
        }
    }
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub enum Input {
    SourceGraphic,
    SourceAlpha,
    Reference(String),
}

#[derive(Clone, Copy, Debug, Default, MallocSizeOf, PartialEq)]
pub enum ColorInterpolation {
    Srgb,
    #[default]
    LinearRgb,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Blend {
    pub input1: Input,
    pub input2: Input,
    #[ignore_malloc_size_of = "The blend mode has no heap data"]
    pub mode: BlendMode,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct ColorMatrix {
    pub input: Input,
    pub kind: ColorMatrixKind,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub enum ColorMatrixKind {
    Matrix(Vec<f32>), // 20 coefficients in row order.
    Saturate(#[ignore_malloc_size_of = "Scalar"] PositiveF32),
    HueRotate(f32),
    LuminanceToAlpha,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct ComponentTransfer {
    pub input: Input,
    pub func_r: TransferFunction,
    pub func_g: TransferFunction,
    pub func_b: TransferFunction,
    pub func_a: TransferFunction,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub enum TransferFunction {
    /// Keeps a component as is.
    Identity,

    /// Applies a linear interpolation to a component.
    ///
    /// The number list can be empty.
    Table(Vec<f32>),

    /// Applies a step function to a component.
    ///
    /// The number list can be empty.
    Discrete(Vec<f32>),

    /// Applies a linear shift to a component.
    #[allow(missing_docs)]
    Linear { slope: f32, intercept: f32 },

    /// Applies an exponential shift to a component.
    #[allow(missing_docs)]
    Gamma {
        amplitude: f32,
        exponent: f32,
        offset: f32,
    },
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Composite {
    pub input1: Input,
    pub input2: Input,
    pub operator: CompositeOperator,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum CompositeOperator {
    Over,
    In,
    Out,
    Atop,
    Xor,
    Arithmetic { k1: f32, k2: f32, k3: f32, k4: f32 },
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct ConvolveMatrix {
    pub input: Input,
    pub matrix: ConvolveMatrixData,
    pub divisor: f32,
    pub bias: f32,
    pub edge_mode: EdgeMode,
    pub preserve_alpha: bool,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct ConvolveMatrixData {
    pub target_x: u32,
    pub target_y: u32,
    pub columns: u32,
    pub rows: u32,
    pub data: Vec<f32>,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum EdgeMode {
    None,
    Duplicate,
    Wrap,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct DisplacementMap {
    pub input1: Input,
    pub input2: Input,
    pub scale: f32,
    pub x_channel_selector: ColorChannel,
    pub y_channel_selector: ColorChannel,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum ColorChannel {
    R,
    G,
    B,
    A,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct DropShadow {
    pub input: Input,
    pub dx: f32,
    pub dy: f32,
    #[ignore_malloc_size_of = "Scalar"]
    pub std_dev_x: PositiveF32,
    #[ignore_malloc_size_of = "Scalar"]
    pub std_dev_y: PositiveF32,
    #[ignore_malloc_size_of = "The color has no heap data"]
    pub color: Color,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Flood {
    #[ignore_malloc_size_of = "The color has no heap data"]
    pub color: Color,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct GaussianBlur {
    pub input: Input,
    #[ignore_malloc_size_of = "Scalar"]
    pub std_dev_x: PositiveF32,
    #[ignore_malloc_size_of = "Scalar"]
    pub std_dev_y: PositiveF32,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct DiffuseLighting {
    pub input: Input,
    pub surface_scale: f32,
    pub diffuse_constant: f32,
    #[ignore_malloc_size_of = "The color has no heap data"]
    pub lighting_color: Color,
    pub light_source: LightSource,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct SpecularLighting {
    pub input: Input,
    pub surface_scale: f32,
    pub specular_constant: f32,
    pub specular_exponent: f32,
    #[ignore_malloc_size_of = "The color has no heap data"]
    pub lighting_color: Color,
    pub light_source: LightSource,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum LightSource {
    DistantLight(DistantLight),
    PointLight(PointLight),
    SpotLight(SpotLight),
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub struct DistantLight {
    /// Direction angle for the light source on the XY plane (clockwise),
    /// in degrees from the x axis.
    ///
    /// `azimuth` in the SVG.
    pub azimuth: f32,

    /// Direction angle for the light source from the XY plane towards the z axis, in degrees.
    ///
    /// `elevation` in the SVG.
    pub elevation: f32,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub struct PointLight {
    /// X location for the light source.
    ///
    /// `x` in the SVG.
    pub x: f32,

    /// Y location for the light source.
    ///
    /// `y` in the SVG.
    pub y: f32,

    /// Z location for the light source.
    ///
    /// `z` in the SVG.
    pub z: f32,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub struct SpotLight {
    /// X location for the light source.
    ///
    /// `x` in the SVG.
    pub x: f32,

    /// Y location for the light source.
    ///
    /// `y` in the SVG.
    pub y: f32,

    /// Z location for the light source.
    ///
    /// `z` in the SVG.
    pub z: f32,

    /// X point at which the light source is pointing.
    ///
    /// `pointsAtX` in the SVG.
    pub points_at_x: f32,

    /// Y point at which the light source is pointing.
    ///
    /// `pointsAtY` in the SVG.
    pub points_at_y: f32,

    /// Z point at which the light source is pointing.
    ///
    /// `pointsAtZ` in the SVG.
    pub points_at_z: f32,

    /// Exponent value controlling the focus for the light source.
    ///
    /// `specularExponent` in the SVG.
    #[ignore_malloc_size_of = "Scalar"]
    pub specular_exponent: PositiveF32,

    /// A limiting cone which restricts the region where the light is projected.
    ///
    /// `limitingConeAngle` in the SVG.
    pub limiting_cone_angle: Option<f32>,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Merge {
    pub inputs: Vec<Input>,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Morphology {
    pub input: Input,
    pub operator: MorphologyOperator,
    #[ignore_malloc_size_of = "Scalar"]
    pub radius_x: PositiveF32,
    #[ignore_malloc_size_of = "Scalar"]
    pub radius_y: PositiveF32,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum MorphologyOperator {
    Erode,
    Dilate,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Offset {
    pub input: Input,
    pub dx: f32,
    pub dy: f32,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Tile {
    pub input: Input,
}

#[derive(Clone, Debug, MallocSizeOf, PartialEq)]
pub struct Turbulence {
    #[ignore_malloc_size_of = "Scalar"]
    pub base_frequency_x: PositiveF32,
    #[ignore_malloc_size_of = "Scalar"]
    pub base_frequency_y: PositiveF32,
    pub num_octaves: u32,
    pub seed: i32,
    pub stitch_tiles: bool,
    pub kind: TurbulenceKind,
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum TurbulenceKind {
    FractalNoise,
    Turbulence,
}

impl ConvolveMatrixData {
    /// Creates a new `ConvolveMatrixData`.
    ///
    /// Returns `None` when:
    ///
    /// - `columns` * `rows` != `data.len()`
    /// - `target_x` >= `columns`
    /// - `target_y` >= `rows`
    pub(crate) fn new(
        target_x: u32,
        target_y: u32,
        columns: u32,
        rows: u32,
        data: Vec<f32>,
    ) -> Option<Self> {
        if columns.checked_mul(rows)? as usize != data.len() ||
            target_x >= columns ||
            target_y >= rows
        {
            return None;
        }

        Some(ConvolveMatrixData {
            target_x,
            target_y,
            columns,
            rows,
            data,
        })
    }

    pub(crate) fn get(&self, x: u32, y: u32) -> f32 {
        self.data[(y * self.columns + x) as usize]
    }
}

impl Default for ColorMatrixKind {
    fn default() -> Self {
        ColorMatrixKind::Matrix(vec![
            1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0,
        ])
    }
}
