/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Decodes JPEG XL images with `jxl`.

use std::time::Duration;

use jxl::api::{
    AlphaMode, Endianness, Event, ExtraChannel, JxlColorEncoding, JxlColorProfile, JxlColorType,
    JxlDataFormat, JxlDecoder, JxlDecoderOptions, JxlOutputBuffer, JxlPixelFormat, JxlPrimaries,
    JxlSignature, JxlTransferFunction, JxlWhitePoint, ProfileLevel, check_signature,
};

use crate::avif::Canvas;
use crate::avif_container::Cicp;
use crate::color::{ToSrgb, narrow_row};
use crate::frames::{FrameStore, MAX_PIXELS, within_limit};
use crate::{CorsStatus, RasterImage};

pub(crate) fn is_jxl(data: &[u8]) -> bool {
    matches!(
        check_signature(data),
        JxlSignature::Codestream | JxlSignature::Container
    )
}

/// Reads the header. The mode of the alpha has to be known before.
fn open<'a>(mut data: &'a [u8], alpha_mode: AlphaMode) -> Option<(JxlDecoder, &'a [u8])> {
    let mut options = JxlDecoderOptions::default();
    options.alpha_mode = alpha_mode;
    options.sample_limit = Some(MAX_PIXELS.saturating_mul(5));
    options.max_profile_level = ProfileLevel::Main10;
    let mut decoder = JxlDecoder::new(options);
    match decoder.process(&mut data, None, None) {
        Ok(Event::BasicInfo) => Some((decoder, data)),
        _ => None,
    }
}

pub(crate) fn decode(
    data: &[u8],
    cors_status: CorsStatus,
    still_only: bool,
) -> Option<RasterImage> {
    let (mut decoder, mut input) = open(data, AlphaMode::Premultiplied)?;
    let info = decoder.basic_info()?.clone();
    let (width, height) = info.size;
    within_limit(width, height)?;
    let plays = info.animation.as_ref().map(|animation| animation.num_loops);
    let extra_channels: Vec<_> = info
        .extra_channels
        .iter()
        .map(|channel| channel.ec_type)
        .collect();
    // The profile depends on the format, so the format must be set first.
    let mut format = JxlPixelFormat::rgba8(extra_channels.len());
    decoder.set_pixel_format(format.clone()).ok()?;
    let profile = decoder.output_color_profile()?;
    let has_cmyk_profile = profile.is_cmyk();
    let to_srgb = to_srgb(profile, info.tone_mapping.intensity_target);
    let is_cmyk = has_cmyk_profile && to_srgb.is_some();

    let wide = Some(JxlDataFormat::U16 {
        endianness: Endianness::native(),
        bit_depth: 16,
    });
    // The library adds noise when it makes 8 bits from more, and a page can compare pixels.
    let is_deep = info.bit_depth.bits_per_sample() > 8;
    let mut alpha_plane = None;
    let needs_wide = is_deep || to_srgb.is_some();
    if needs_wide {
        format.color_data_format = wide;
    }
    if to_srgb.is_some() {
        // Colors with alpha in them cannot be converted.
        (decoder, input) = open(data, AlphaMode::Unpremultiplied)?;
        if is_cmyk {
            format.color_type = JxlColorType::Cmyk;
            alpha_plane = extra_channels
                .iter()
                .position(|channel| *channel == ExtraChannel::Alpha);
        }
        if let Some(index) = alpha_plane {
            format.extra_channel_format[index] = wide;
        }
    }
    decoder.set_pixel_format(format).ok()?;

    let mut store = FrameStore::default();
    loop {
        match decoder.process(&mut input, None, None) {
            Ok(Event::FrameHeader) => {},
            // The file is cut between two frames.
            Ok(Event::NeedMoreInput { .. }) if !store.is_empty() => {
                return store.finish(cors_status, plays);
            },
            // A preview can come before the first frame.
            Ok(Event::NeedMoreInput { .. }) => {},
            _ => return None,
        }
        let duration = decoder
            .frame_header()
            .and_then(|header| header.duration)
            .unwrap_or(0.0);
        let mut canvas = Canvas {
            width: width as u32,
            height: height as u32,
            pixels: vec![0; width * height * 4],
        };
        let mut is_cut = false;
        let mut decode = |buffers: &mut [JxlOutputBuffer<'_>]| match decoder.process(
            &mut input,
            Some(&mut *buffers),
            None,
        ) {
            Ok(Event::FrameComplete { has_more_frames }) => Some(has_more_frames),
            Ok(Event::NeedMoreInput { .. }) => {
                is_cut = true;
                let has_pixels = decoder.flush_pixels(buffers, None).ok()?;
                (has_pixels || !store.is_empty()).then_some(false)
            },
            _ => None,
        };
        let has_more_frames = if needs_wide {
            // A part that is missing from a cut file has no ink.
            let empty = if is_cmyk { u16::MAX } else { 0 };
            let mut pixels = vec![empty; width * height * 4];
            let mut alpha = vec![0_u16; alpha_plane.map_or(0, |_| width * height)];
            let mut buffers = vec![JxlOutputBuffer::new(
                bytemuck::cast_slice_mut(&mut pixels),
                height,
                width * 8,
            )];
            if alpha_plane.is_some() {
                buffers.push(JxlOutputBuffer::new(
                    bytemuck::cast_slice_mut(&mut alpha),
                    height,
                    width * 2,
                ));
            }
            let has_more_frames = decode(&mut buffers)?;
            let mut scratch = Vec::new();
            for (row, output) in pixels
                .chunks_exact_mut(width * 4)
                .zip(canvas.pixels.chunks_exact_mut(width * 4))
            {
                if is_cmyk {
                    // Zero is full ink in JPEG XL, and no ink in the profile.
                    row.iter_mut().for_each(|value| *value = !*value);
                }
                match &to_srgb {
                    Some(to_srgb) => to_srgb.convert_row(row, &mut scratch, output)?,
                    None => narrow_row(row, output),
                }
            }
            if is_cmyk {
                let mut alpha = alpha.iter();
                for pixel in canvas.pixels.chunks_exact_mut(4) {
                    pixel[3] = alpha.next().map_or(255, |alpha| (alpha >> 8) as u8);
                }
            }
            has_more_frames
        } else {
            let mut buffers = [JxlOutputBuffer::new(&mut canvas.pixels, height, width * 4)];
            decode(&mut buffers)?
        };

        if is_cut && !store.is_empty() {
            // An animation ends with its last complete frame.
            return store.finish(cors_status, plays);
        }
        let delay = plays.map(|_| Duration::from_secs_f64(duration.clamp(0.0, 1e9) / 1000.0));
        store.push(canvas, delay, to_srgb.is_some())?;
        if !has_more_frames || still_only {
            return store.finish(cors_status, plays);
        }
    }
}

fn to_srgb(profile: &JxlColorProfile, intensity_target: f32) -> Option<ToSrgb> {
    if let Some(cicp) = cicp(profile) {
        // Files without a statement say 255, and 10000 is the peak of the format itself.
        let peak = (intensity_target != 255.0 && (1.0..10000.0).contains(&intensity_target))
            .then_some(intensity_target);
        return ToSrgb::from_cicp(cicp, peak);
    }
    ToSrgb::from_icc(&profile.try_as_icc()?)
}

// Based on `cicp` in Ladybird LibImageDecoders/Rust/src/jpeg_xl.rs (BSD-2-Clause, see
// LICENSE_LADYBIRD).
fn cicp(profile: &JxlColorProfile) -> Option<Cicp> {
    let JxlColorProfile::Simple(encoding) = profile else {
        return None;
    };
    let primaries = match encoding {
        JxlColorEncoding::RgbColorSpace {
            white_point: JxlWhitePoint::D65,
            primaries,
            ..
        } => match primaries {
            JxlPrimaries::SRGB => 1,
            JxlPrimaries::BT2100 => 9,
            JxlPrimaries::P3 => 12,
            _ => return None,
        },
        JxlColorEncoding::GrayscaleColorSpace {
            white_point: JxlWhitePoint::D65,
            ..
        } => 1,
        _ => return None,
    };
    let transfer = match profile.transfer_function()? {
        JxlTransferFunction::BT709 => 1,
        JxlTransferFunction::Linear => 8,
        JxlTransferFunction::SRGB => 13,
        JxlTransferFunction::PQ => 16,
        JxlTransferFunction::HLG => 18,
        // PNG tools write this gamma as their stand-in for sRGB, and PNG images ignore it too.
        JxlTransferFunction::Gamma(gamma) if (gamma - 0.45455).abs() < 0.0001 => 13,
        _ => return None,
    };
    Some(Cicp {
        primaries,
        transfer,
        matrix: 0,
        full_range: true,
    })
}
