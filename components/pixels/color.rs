/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Converts the pixels of images with another color space to sRGB.

use std::sync::Arc;

use moxcms::{
    CicpColorPrimaries, CicpProfile, ColorProfile, DataColorSpace, Layout, MatrixCoefficients,
    TransferCharacteristics, Transform16BitExecutor, TransformOptions,
};

use crate::avif_container::Cicp;

const PRIMARIES_BT709: u8 = 1;
const UNSPECIFIED: u8 = 2;
const TRANSFER_PQ: u8 = 16;
const TRANSFER_HLG: u8 = 18;

/// The luminance of white in SDR content that is shown next to HDR content:
/// <https://www.itu.int/pub/R-REP-BT.2408>
const SDR_WHITE_NITS: f32 = 203.0;
const DEFAULT_PEAK_NITS: f32 = 1000.0;
const DECODE_STEPS: usize = 1 << 12;
const ENCODE_STEPS: usize = 1 << 14;

/// A conversion from RGBA or CMYK rows with 16 bits per channel to sRGB rows with 8 bits.
pub(crate) enum ToSrgb {
    Profile {
        transform: Arc<Transform16BitExecutor>,
        color_space: DataColorSpace,
    },
    HighDynamicRange(Box<HighDynamicRange>),
}

impl ToSrgb {
    /// Returns `None` for colors that need no conversion.
    pub(crate) fn from_cicp(cicp: Cicp, peak_nits: Option<f32>) -> Option<Self> {
        let is_hdr = matches!(cicp.transfer, TRANSFER_PQ | TRANSFER_HLG);
        // The curves of BT.709, BT.601 and BT.2020 are meant for a display with a curve like sRGB.
        let is_srgb_transfer = matches!(cicp.transfer, 1 | UNSPECIFIED | 6 | 13 | 14 | 15);
        if matches!(cicp.primaries, PRIMARIES_BT709 | UNSPECIFIED) && is_srgb_transfer {
            return None;
        }
        let source = ColorProfile::new_from_cicp(CicpProfile {
            color_primaries: match cicp.primaries {
                UNSPECIFIED => CicpColorPrimaries::Bt709,
                primaries => CicpColorPrimaries::try_from(primaries).ok()?,
            },
            transfer_characteristics: if is_srgb_transfer || is_hdr {
                TransferCharacteristics::Srgb
            } else {
                TransferCharacteristics::try_from(cicp.transfer).ok()?
            },
            matrix_coefficients: MatrixCoefficients::Identity,
            full_range: true,
        });
        if is_hdr {
            let peak = peak_nits.unwrap_or(DEFAULT_PEAK_NITS);
            return Some(Self::HighDynamicRange(Box::new(HighDynamicRange::new(
                &source,
                cicp.transfer == TRANSFER_HLG,
                peak,
            ))));
        }
        Self::from_profile(&source)
    }

    /// Returns `None` for a profile that cannot be used.
    pub(crate) fn from_icc(icc: &[u8]) -> Option<Self> {
        Self::from_profile(&ColorProfile::new_from_slice(icc).ok()?)
    }

    fn from_profile(source: &ColorProfile) -> Option<Self> {
        let color_space = source.color_space;
        let transform = source
            .create_transform_16bit(
                if color_space == DataColorSpace::Gray {
                    Layout::GrayAlpha
                } else {
                    Layout::Rgba
                },
                &ColorProfile::new_srgb(),
                Layout::Rgba,
                TransformOptions::default(),
            )
            .ok()?;
        Some(Self::Profile {
            transform,
            color_space,
        })
    }

    /// Converts one row. `scratch` is only there to keep its memory between the rows.
    pub(crate) fn convert_row(
        &self,
        row: &mut [u16],
        scratch: &mut Vec<u16>,
        output: &mut [u8],
    ) -> Option<()> {
        match self {
            Self::Profile {
                transform,
                color_space,
            } => {
                scratch.resize(row.len(), 0);
                let mut input: &[u16] = row;
                if *color_space == DataColorSpace::Gray {
                    let pixels = row.len() / 4;
                    for pixel in 0..pixels {
                        row[pixel * 2] = row[pixel * 4];
                        row[pixel * 2 + 1] = row[pixel * 4 + 3];
                    }
                    input = &row[..pixels * 2];
                }
                transform.transform(input, scratch).ok()?;
                narrow_row(scratch, output);
            },
            Self::HighDynamicRange(hdr) => hdr.convert_row(row, output),
        }
        Some(())
    }
}

pub(crate) fn narrow_row(row: &[u16], output: &mut [u8]) {
    for (output, value) in output.iter_mut().zip(row) {
        *output = ((u32::from(*value) * 255 + 32895) >> 16) as u8;
    }
}

pub(crate) struct HighDynamicRange {
    /// From the coded value to light, where 1.0 is SDR white.
    decode: Vec<f32>,
    encode: Vec<u8>,
    /// From the color space of the source to sRGB, both linear.
    matrix: [[f32; 3]; 3],
    is_hlg: bool,
    peak: f32,
}

impl HighDynamicRange {
    fn new(source: &ColorProfile, is_hlg: bool, peak_nits: f32) -> Self {
        let decode = |step: usize| {
            let value = step as f32 / (DECODE_STEPS - 1) as f32;
            if is_hlg {
                hlg_to_scene_light(value)
            } else {
                pq_to_nits(value) / SDR_WHITE_NITS
            }
        };
        let encode = |step: usize| {
            let value = step as f32 / (ENCODE_STEPS - 1) as f32;
            let encoded = if value <= 0.003_130_8 {
                value * 12.92
            } else {
                1.055 * value.powf(1.0 / 2.4) - 0.055
            };
            (encoded * 255.0 + 0.5) as u8
        };
        let matrix = source.transform_matrix(&ColorProfile::new_srgb());
        Self {
            decode: (0..DECODE_STEPS).map(decode).collect(),
            encode: (0..ENCODE_STEPS).map(encode).collect(),
            matrix: matrix.v.map(|row| row.map(|value| value as f32)),
            is_hlg,
            peak: peak_nits.max(SDR_WHITE_NITS) / SDR_WHITE_NITS,
        }
    }

    fn convert_row(&self, row: &[u16], output: &mut [u8]) {
        for (pixel, output) in row.chunks_exact(4).zip(output.chunks_exact_mut(4)) {
            let light = |channel: usize| self.decode[usize::from(pixel[channel] >> 4)];
            let mut light = [light(0), light(1), light(2)];
            if self.is_hlg {
                // <https://www.itu.int/rec/R-REC-BT.2100>, the HLG reference OOTF.
                let luminance = 0.2627 * light[0] + 0.678 * light[1] + 0.0593 * light[2];
                let gain = luminance.powf(0.2) * DEFAULT_PEAK_NITS / SDR_WHITE_NITS;
                light = light.map(|value| value * gain);
            }
            // Extended Reinhard: keeps the hue, and maps the peak to 1.
            let brightest = light[0].max(light[1]).max(light[2]);
            let gain = (1.0 + brightest / (self.peak * self.peak)) / (1.0 + brightest);
            for (output, factors) in output.iter_mut().zip(&self.matrix) {
                let value = factors[0] * light[0] + factors[1] * light[1] + factors[2] * light[2];
                let step = (value * gain).clamp(0.0, 1.0) * (ENCODE_STEPS - 1) as f32 + 0.5;
                *output = self.encode[step as usize];
            }
            output[3] = (pixel[3] >> 8) as u8;
        }
    }
}

/// <https://www.itu.int/rec/R-REC-BT.2100>, the PQ reference EOTF.
fn pq_to_nits(value: f32) -> f32 {
    let power = value.powf(1.0 / 78.84375);
    let ratio = (power - 0.8359375).max(0.0) / (18.8515625 - 18.6875 * power);
    10000.0 * ratio.powf(1.0 / 0.159_301_76)
}

/// <https://www.itu.int/rec/R-REC-BT.2100>, the inverse of the HLG reference OETF.
fn hlg_to_scene_light(value: f32) -> f32 {
    if value <= 0.5 {
        value * value / 3.0
    } else {
        (((value - 0.559_910_7) / 0.178_832_77).exp() + 0.284_668_92) / 12.0
    }
}
