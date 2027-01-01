/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Decodes AVIF images with `rav1d`.

use std::ptr::NonNull;
use std::slice;
use std::time::Duration;

use image::{ImageBuffer, Rgba, RgbaImage, imageops};
use rav1d::include::dav1d::data::Dav1dData;
use rav1d::include::dav1d::dav1d::{Dav1dContext, Dav1dSettings};
use rav1d::include::dav1d::headers::{
    DAV1D_PIXEL_LAYOUT_I400, DAV1D_PIXEL_LAYOUT_I420, DAV1D_PIXEL_LAYOUT_I444,
};
use rav1d::include::dav1d::picture::Dav1dPicture;
use rav1d::src::lib::{
    dav1d_close, dav1d_data_create, dav1d_data_unref, dav1d_default_settings, dav1d_get_picture,
    dav1d_open, dav1d_picture_unref, dav1d_send_data,
};

use crate::avif_container::{
    self, Avif, Cicp, CodedImage, ColorBoxes, Sequence, StillImage, Transform,
};
use crate::color::ToSrgb;
use crate::frames::{FrameStore, MAX_PIXELS, within_limit};
use crate::{CorsStatus, RasterImage};

/// More threads do not help a picture of usual size, and each one has its own memory.
const DECODER_THREADS: i32 = 4;

pub(crate) fn decode(
    data: &[u8],
    cors_status: CorsStatus,
    still_only: bool,
) -> Option<RasterImage> {
    match avif_container::parse(data)? {
        Avif::Still(image) => decode_still(image, cors_status),
        Avif::Sequence(sequence) => decode_sequence(sequence, cors_status, still_only),
    }
}

fn decode_still(image: StillImage<'_>, cors_status: CorsStatus) -> Option<RasterImage> {
    let mut canvas = Canvas::default();
    let mut converter = None;
    draw_tiles(&image.color, |picture, column, row| {
        if canvas.pixels.is_empty() {
            let size = image.color.size.unwrap_or(picture.size());
            canvas = Canvas::new(size)?;
            converter = Some(Converter::new(picture, &image.color_boxes)?);
        }
        let (width, height) = picture.size();
        converter
            .as_mut()?
            .draw(picture, &mut canvas, column * width, row * height)
    })?;
    if let Some(alpha) = &image.alpha {
        let size = (canvas.width, canvas.height);
        draw_tiles(alpha, |picture, column, row| {
            let (width, height) = picture.size();
            if alpha.size.unwrap_or((width, height)) != size {
                return None;
            }
            draw_alpha(picture, &mut canvas, column * width, row * height)
        })?;
    }

    let mut store = FrameStore::default();
    let canvas = canvas.transform(&image.transform)?;
    store.push(canvas, None, image.alpha.is_some() && !image.premultiplied)?;
    store.finish(cors_status, None)
}

fn decode_sequence(
    sequence: Sequence<'_>,
    cors_status: CorsStatus,
    still_only: bool,
) -> Option<RasterImage> {
    let mut color_decoder = Decoder::new(0)?;
    let mut alpha_decoder = match &sequence.alpha {
        Some(_) => Some(Decoder::new(0)?),
        None => None,
    };
    let mut converter: Option<Converter> = None;
    let mut store = FrameStore::default();
    let frame_count = if still_only { 1 } else { sequence.color.len() };
    for (index, sample) in sequence.color.iter().take(frame_count).enumerate() {
        let picture = color_decoder.decode(sample.data)?;
        let mut canvas = Canvas::new(picture.size())?;
        if converter.is_none() {
            converter = Some(Converter::new(&picture, &sequence.color_boxes)?);
        }
        converter.as_mut()?.draw(&picture, &mut canvas, 0, 0)?;
        if let (Some(decoder), Some(samples)) = (&mut alpha_decoder, &sequence.alpha) {
            let picture = decoder.decode(samples.get(index)?.data)?;
            if picture.size() != (canvas.width, canvas.height) {
                return None;
            }
            draw_alpha(&picture, &mut canvas, 0, 0)?;
        }
        let delay = Duration::from_secs_f64(
            f64::from(sample.duration) / f64::from(sequence.time_scale.max(1)),
        );
        store.push(
            canvas,
            Some(delay),
            sequence.alpha.is_some() && !sequence.premultiplied,
        )?;
    }
    store.finish(cors_status, sequence.plays)
}

/// Decodes the tiles one after the other, so that only one is in memory.
fn draw_tiles(
    image: &CodedImage<'_>,
    mut draw: impl FnMut(&Picture, u32, u32) -> Option<()>,
) -> Option<()> {
    let mut tile_size = None;
    for (index, tile) in image.tiles.iter().enumerate() {
        let picture = Decoder::new(image.operating_point)?.decode(tile)?;
        let size = *tile_size.get_or_insert(picture.size());
        if size != picture.size() {
            return None;
        }
        draw(
            &picture,
            (index % image.columns) as u32,
            (index / image.columns) as u32,
        )?;
    }
    if let (Some((width, height)), Some((tile_width, tile_height))) = (image.size, tile_size) {
        let rows = image.tiles.len() / image.columns;
        let covers =
            |tile: u32, count: usize, full: u32| u64::from(tile) * count as u64 >= u64::from(full);
        if !covers(tile_width, image.columns, width) || !covers(tile_height, rows, height) {
            return None;
        }
    }
    Some(())
}

#[derive(Default)]
pub(crate) struct Canvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Canvas {
    fn new((width, height): (u32, u32)) -> Option<Self> {
        within_limit(width as usize, height as usize)?;
        Some(Self {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        })
    }

    /// The part of a row that starts at `x`, at most `width` pixels long.
    fn row(&mut self, x: u32, y: u32, width: u32) -> Option<&mut [u8]> {
        if y >= self.height || x >= self.width {
            return None;
        }
        let start = (y as usize * self.width as usize + x as usize) * 4;
        let length = width.min(self.width - x) as usize * 4;
        self.pixels.get_mut(start..start + length)
    }

    fn transform(self, transform: &Transform) -> Option<Self> {
        if *transform == Transform::default() {
            return Some(self);
        }
        let mut image: RgbaImage =
            ImageBuffer::<Rgba<u8>, _>::from_raw(self.width, self.height, self.pixels)?;
        if let Some(rect) = transform.crop(self.width, self.height) {
            image = imageops::crop_imm(&image, rect.x, rect.y, rect.width, rect.height).to_image();
        }
        // The turns of the file are anti-clockwise, and the ones of the library are clockwise.
        match transform.quarter_turns {
            1 => image = imageops::rotate270(&image),
            2 => imageops::rotate180_in_place(&mut image),
            3 => image = imageops::rotate90(&image),
            _ => {},
        }
        match transform.mirror {
            Some(true) => imageops::flip_horizontal_in_place(&mut image),
            Some(false) => imageops::flip_vertical_in_place(&mut image),
            None => {},
        }
        Some(Self {
            width: image.width(),
            height: image.height(),
            pixels: image.into_raw(),
        })
    }
}

struct Decoder {
    context: Option<Dav1dContext>,
}

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: The context comes from `dav1d_open`, and nothing uses it after this.
        unsafe { dav1d_close(Some(NonNull::from(&mut self.context))) };
    }
}

impl Decoder {
    fn new(operating_point: u8) -> Option<Self> {
        let mut settings = std::mem::MaybeUninit::<Dav1dSettings>::uninit();
        // SAFETY: `dav1d_default_settings` writes all of the settings.
        let mut settings = unsafe {
            dav1d_default_settings(NonNull::new(settings.as_mut_ptr())?);
            settings.assume_init()
        };
        settings.n_threads = DECODER_THREADS;
        // `rav1d` 1.1.0 panics on each damaged picture with a delay of one.
        settings.max_frame_delay = 2;
        settings.all_layers = 0;
        settings.operating_point = i32::from(operating_point & 31);
        settings.frame_size_limit = MAX_PIXELS as u32;
        let mut context = None;
        // SAFETY: Both pointers are valid for the length of the call.
        let result = unsafe {
            dav1d_open(
                Some(NonNull::from(&mut context)),
                Some(NonNull::from(&mut settings)),
            )
        };
        (result.0 == 0).then_some(Self { context })
    }

    /// Decodes the data of one picture, and returns its best layer.
    fn decode(&mut self, bytes: &[u8]) -> Option<Picture> {
        if bytes.is_empty() {
            return None;
        }
        let context = self.context?;
        let mut data = PendingData(Dav1dData::default());
        // SAFETY: `dav1d_data_create` gives a buffer of the length that was asked for, or null.
        unsafe {
            let buffer = dav1d_data_create(Some(NonNull::from(&mut data.0)), bytes.len());
            NonNull::new(buffer)?
                .as_ptr()
                .copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        }

        let mut best = None;
        let mut is_draining = false;
        loop {
            if data.0.sz > 0 {
                // SAFETY: The context is open, and `data` comes from `dav1d_data_create`.
                let result =
                    unsafe { dav1d_send_data(Some(context), Some(NonNull::from(&mut data.0))) };
                if result.0 != 0 && result.0 != -libc::EAGAIN {
                    return None;
                }
            }
            let mut picture = Picture(Dav1dPicture::default());
            // SAFETY: The context is open, and `picture` is valid for a write.
            let result =
                unsafe { dav1d_get_picture(Some(context), Some(NonNull::from(&mut picture.0))) };
            if result.0 == 0 {
                best = Some(picture);
            } else if result.0 != -libc::EAGAIN {
                return None;
            } else if data.0.sz == 0 {
                // The second call without data waits for the pictures that are in work.
                if is_draining {
                    return best;
                }
                is_draining = true;
            }
        }
    }
}

struct PendingData(Dav1dData);

impl Drop for PendingData {
    fn drop(&mut self) {
        // SAFETY: The data comes from `dav1d_data_create` or is empty.
        unsafe { dav1d_data_unref(Some(NonNull::from(&mut self.0))) };
    }
}

struct Picture(Dav1dPicture);

impl Drop for Picture {
    fn drop(&mut self) {
        // SAFETY: The picture comes from `dav1d_get_picture` or is empty.
        unsafe { dav1d_picture_unref(Some(NonNull::from(&mut self.0))) };
    }
}

impl Picture {
    fn size(&self) -> (u32, u32) {
        (self.0.p.w.max(0) as u32, self.0.p.h.max(0) as u32)
    }

    fn cicp(&self) -> Option<Cicp> {
        // SAFETY: The header lives as long as the picture.
        let header = unsafe { self.0.seq_hdr?.as_ref() };
        Some(Cicp {
            primaries: header.pri as u8,
            transfer: header.trc as u8,
            matrix: header.mtrx as u8,
            full_range: header.color_range != 0,
        })
    }

    fn is_monochrome(&self) -> bool {
        self.0.p.layout == DAV1D_PIXEL_LAYOUT_I400
    }

    /// How often the width and height of the color planes are halved.
    fn chroma_shifts(&self) -> (usize, usize) {
        match self.0.p.layout {
            DAV1D_PIXEL_LAYOUT_I444 => (0, 0),
            DAV1D_PIXEL_LAYOUT_I420 => (1, 1),
            _ => (1, 0),
        }
    }

    /// Copies one row of a plane, without a change of the values.
    fn read_row(&self, plane: usize, y: usize, output: &mut [u16]) -> Option<()> {
        let (shift_x, shift_y) = if plane == 0 {
            (0, 0)
        } else {
            self.chroma_shifts()
        };
        let (width, height) = self.size();
        let width = (width as usize).div_ceil(1 << shift_x);
        if y >= (height as usize).div_ceil(1 << shift_y) || output.len() != width {
            return None;
        }
        let start = self.0.data[plane]?.cast::<u8>();
        let offset = self.0.stride[usize::from(plane > 0)].checked_mul(y as isize)?;
        // SAFETY: `y` and `width` are inside of the plane, and the plane lives as long as the
        // picture. Pictures with more than 8 bits have two aligned bytes per value.
        unsafe {
            let row = start.offset(offset);
            if self.0.p.bpc > 8 {
                output.copy_from_slice(slice::from_raw_parts(row.cast::<u16>().as_ptr(), width));
            } else {
                let row = slice::from_raw_parts(row.as_ptr(), width);
                for (output, value) in output.iter_mut().zip(row) {
                    *output = u16::from(*value);
                }
            }
        }
        Some(())
    }
}

/// How to make red, green and blue from the planes: <https://www.itu.int/rec/T-REC-H.273>.
enum Matrix {
    Identity,
    YCgCo,
    /// The weights of red and blue in the luma.
    Luma(f32, f32),
}

impl Matrix {
    fn new(cicp: Cicp) -> Option<Self> {
        Some(match (cicp.matrix, cicp.primaries) {
            (0, _) => Self::Identity,
            (1, _) | (12, 1) => Self::Luma(0.2126, 0.0722),
            (4, _) => Self::Luma(0.30, 0.11),
            (2 | 5 | 6, _) => Self::Luma(0.299, 0.114),
            (7, _) => Self::Luma(0.212, 0.087),
            (8, _) => Self::YCgCo,
            (9, _) | (12, 9) => Self::Luma(0.2627, 0.0593),
            (12, _) => Self::Luma(0.299, 0.114),
            _ => return None,
        })
    }
}

/// Turns coded values into the range from 0 to 1.
#[derive(Clone, Copy)]
struct Scale {
    offset: f32,
    factor: f32,
}

impl Scale {
    fn luma(depth: i32, full_range: bool) -> Self {
        let step = (1 << (depth - 8)) as f32;
        if full_range {
            Self {
                offset: 0.0,
                factor: 1.0 / ((1 << depth) - 1) as f32,
            }
        } else {
            Self {
                offset: 16.0 * step,
                factor: 1.0 / (219.0 * step),
            }
        }
    }

    fn chroma(depth: i32, full_range: bool) -> Self {
        let step = (1 << (depth - 8)) as f32;
        Self {
            offset: 128.0 * step,
            factor: if full_range {
                1.0 / ((1 << depth) - 1) as f32
            } else {
                1.0 / (224.0 * step)
            },
        }
    }

    fn apply(self, value: u16) -> f32 {
        (f32::from(value) - self.offset) * self.factor
    }
}

/// Draws pictures of one file in sRGB. Keeps the memory of the rows between the pictures.
struct Converter {
    cicp: Cicp,
    matrix: Matrix,
    to_srgb: Option<ToSrgb>,
    rows: [Vec<u16>; 3],
    chroma: Vec<u16>,
    wide: Vec<u16>,
    scratch: Vec<u16>,
}

impl Converter {
    fn new(picture: &Picture, boxes: &ColorBoxes<'_>) -> Option<Self> {
        let cicp = boxes.cicp.or_else(|| picture.cicp())?;
        let to_srgb = match boxes.icc {
            Some(icc) => ToSrgb::from_icc(icc),
            None => ToSrgb::from_cicp(cicp, None),
        };
        Some(Self {
            matrix: Matrix::new(cicp)?,
            cicp,
            to_srgb,
            rows: Default::default(),
            chroma: Vec::new(),
            wide: Vec::new(),
            scratch: Vec::new(),
        })
    }

    fn draw(&mut self, picture: &Picture, canvas: &mut Canvas, x: u32, y: u32) -> Option<()> {
        let (width, height) = picture.size();
        let full_range = self.cicp.full_range;
        // The identity matrix has no color planes: all three have the range of the luma.
        let luma = Scale::luma(picture.0.p.bpc, full_range);
        let chroma = Scale::chroma(picture.0.p.bpc, full_range);
        for plane in &mut self.rows {
            plane.clear();
            plane.resize(width as usize, chroma.offset as u16);
        }
        self.wide.resize(width as usize * 4, 0);

        for row in 0..height {
            let Some(output) = canvas.row(x, y + row, width) else {
                // The last row and column of a grid may hang over the edge.
                break;
            };
            let [first, second, third] = &mut self.rows;
            picture.read_row(0, row as usize, first)?;
            if !picture.is_monochrome() {
                read_chroma_row(picture, 1, row as usize, &mut self.chroma, second)?;
                read_chroma_row(picture, 2, row as usize, &mut self.chroma, third)?;
            }
            let maximum = if self.to_srgb.is_some() {
                65535.0
            } else {
                255.0
            };
            let store = |value: f32| (value * maximum + 0.5).clamp(0.0, maximum) as u16;
            let inputs = first.iter().zip(second.iter()).zip(third.iter());
            let pixels = self.wide.chunks_exact_mut(4).zip(inputs);
            match self.matrix {
                _ if picture.is_monochrome() => {
                    for (pixel, ((y, _), _)) in pixels {
                        let y = store(luma.apply(*y));
                        pixel.copy_from_slice(&[y, y, y, maximum as u16]);
                    }
                },
                Matrix::Identity => {
                    for (pixel, ((g, b), r)) in pixels {
                        pixel[0] = store(luma.apply(*r));
                        pixel[1] = store(luma.apply(*g));
                        pixel[2] = store(luma.apply(*b));
                        pixel[3] = maximum as u16;
                    }
                },
                Matrix::YCgCo => {
                    for (pixel, ((y, cg), co)) in pixels {
                        let (y, cg, co) = (luma.apply(*y), chroma.apply(*cg), chroma.apply(*co));
                        pixel[0] = store(y - cg + co);
                        pixel[1] = store(y + cg);
                        pixel[2] = store(y - cg - co);
                        pixel[3] = maximum as u16;
                    }
                },
                Matrix::Luma(red, blue) => {
                    let red_factor = 2.0 * (1.0 - red);
                    let blue_factor = 2.0 * (1.0 - blue);
                    let green = 1.0 - red - blue;
                    let green_from_blue = blue_factor * blue / green;
                    let green_from_red = red_factor * red / green;
                    for (pixel, ((y, cb), cr)) in pixels {
                        let (y, cb, cr) = (luma.apply(*y), chroma.apply(*cb), chroma.apply(*cr));
                        pixel[0] = store(y + red_factor * cr);
                        pixel[1] = store(y - green_from_blue * cb - green_from_red * cr);
                        pixel[2] = store(y + blue_factor * cb);
                        pixel[3] = maximum as u16;
                    }
                },
            }

            let wide = &mut self.wide[..output.len()];
            match &self.to_srgb {
                Some(to_srgb) => to_srgb.convert_row(wide, &mut self.scratch, output)?,
                None => {
                    for (output, value) in output.iter_mut().zip(wide) {
                        *output = *value as u8;
                    }
                },
            }
        }
        Some(())
    }
}

/// Reads a row of a color plane in the full size. The values of smaller planes lie in the middle
/// of the pixels that they stand for.
fn read_chroma_row(
    picture: &Picture,
    plane: usize,
    y: usize,
    chroma: &mut Vec<u16>,
    output: &mut [u16],
) -> Option<()> {
    let (shift_x, shift_y) = picture.chroma_shifts();
    if (shift_x, shift_y) == (0, 0) {
        return picture.read_row(plane, y, output);
    }
    let width = output.len().div_ceil(2);
    let height = (picture.size().1 as usize).div_ceil(1 << shift_y);
    chroma.clear();
    chroma.resize(width * 2, 0);
    let (near, far) = chroma.split_at_mut(width);
    picture.read_row(plane, y >> shift_y, near)?;
    if shift_y == 1 {
        let other = if y.is_multiple_of(2) {
            (y / 2).saturating_sub(1)
        } else {
            (y / 2 + 1).min(height - 1)
        };
        picture.read_row(plane, other, far)?;
        for (near, far) in near.iter_mut().zip(far.iter()) {
            *near = ((u32::from(*near) * 3 + u32::from(*far) + 2) >> 2) as u16;
        }
    }
    let mut previous = u32::from(*near.first()?);
    for (index, pair) in output.chunks_mut(2).enumerate() {
        let value = u32::from(near[index]);
        let next = u32::from(near[(index + 1).min(width - 1)]);
        pair[0] = ((value * 3 + previous + 2) >> 2) as u16;
        if let Some(second) = pair.get_mut(1) {
            *second = ((value * 3 + next + 2) >> 2) as u16;
        }
        previous = value;
    }
    Some(())
}

fn draw_alpha(picture: &Picture, canvas: &mut Canvas, x: u32, y: u32) -> Option<()> {
    let (width, height) = picture.size();
    let scale = Scale::luma(picture.0.p.bpc, picture.cicp()?.full_range);
    let mut values = vec![0; width as usize];
    for row in 0..height {
        let Some(output) = canvas.row(x, y + row, width) else {
            break;
        };
        picture.read_row(0, row as usize, &mut values)?;
        for (pixel, value) in output.chunks_exact_mut(4).zip(&values) {
            pixel[3] = (scale.apply(*value) * 255.0 + 0.5) as u8;
        }
    }
    Some(())
}
