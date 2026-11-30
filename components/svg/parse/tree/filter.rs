// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Filter resources during SVG resolution.

use tiny_skia::NonZeroRect;

use super::Group;
pub(crate) use crate::document::filter::{
    Blend, ColorChannel, ColorInterpolation, ColorMatrix, ColorMatrixKind, ComponentTransfer,
    Composite, CompositeOperator, ConvolveMatrix, ConvolveMatrixData, DiffuseLighting,
    DisplacementMap, DistantLight, DropShadow, EdgeMode, Flood, GaussianBlur, Input, LightSource,
    Merge, Morphology, MorphologyOperator, Offset, PointLight, SpecularLighting, SpotLight, Tile,
    TransferFunction, Turbulence, TurbulenceKind,
};

#[derive(Debug)]
pub struct Filter {
    pub(crate) rect: NonZeroRect,
    pub(crate) primitives: Vec<Primitive>,
}

pub(crate) type Primitive = crate::document::filter::Primitive<Image>;
pub(crate) type Kind = crate::document::filter::Kind<Image>;

#[derive(Clone, Debug)]
pub(crate) struct Image {
    pub(crate) root: Group,
}
