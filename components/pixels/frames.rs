/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Collects the frames of decoded AVIF and JPEG XL images.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use crate::avif::Canvas;
use crate::{
    CorsStatus, ImageFrame, ImageMetadata, PixelFormat, RasterImage, Repeat,
    rgba8_premultiply_inplace,
};

/// The same limit that the PNG decoder has for its memory: 512 MiB.
const MAX_BYTES: usize = 512 << 20;
pub(crate) const MAX_PIXELS: usize = MAX_BYTES / 4;

/// Returns `None` for images that are empty or too large.
pub(crate) fn within_limit(width: usize, height: usize) -> Option<()> {
    let pixels = width.checked_mul(height)?;
    (1..=MAX_PIXELS).contains(&pixels).then_some(())
}

/// The frames of an image. When an animation needs more memory than the limit, it keeps each
/// second frame only, and shows it for the time of both.
#[derive(Default)]
pub(crate) struct FrameStore {
    bytes: Vec<u8>,
    size: Option<(u32, u32)>,
    delays: Vec<Duration>,
    /// One of this many frames is kept.
    step: usize,
    pushed: usize,
    has_transparency: bool,
}

impl FrameStore {
    pub(crate) fn is_empty(&self) -> bool {
        self.delays.is_empty()
    }

    pub(crate) fn push(
        &mut self,
        mut canvas: Canvas,
        delay: Option<Duration>,
        premultiply: bool,
    ) -> Option<()> {
        let size = (canvas.width, canvas.height);
        if *self.size.get_or_insert(size) != size {
            return None;
        }
        let index = self.pushed;
        self.pushed += 1;
        self.step = self.step.max(1);
        let delay = delay.unwrap_or_default();
        if !index.is_multiple_of(self.step) {
            *self.delays.last_mut()? += delay;
            return Some(());
        }

        let is_opaque = if premultiply {
            rgba8_premultiply_inplace(&mut canvas.pixels)
        } else {
            canvas.pixels.chunks_exact(4).all(|pixel| pixel[3] == 255)
        };
        self.has_transparency |= !is_opaque;
        self.delays.push(delay);
        if self.bytes.is_empty() {
            self.bytes = canvas.pixels;
            return Some(());
        }
        if self.bytes.len() + canvas.pixels.len() > MAX_BYTES {
            let last = self.delays.pop()?;
            self.halve(canvas.pixels.len());
            if !index.is_multiple_of(self.step) {
                *self.delays.last_mut()? += last;
                return Some(());
            }
            self.delays.push(last);
        }
        self.bytes.extend_from_slice(&canvas.pixels);
        Some(())
    }

    fn halve(&mut self, frame_length: usize) {
        self.step *= 2;
        let kept = self.delays.len().div_ceil(2);
        for index in 1..kept {
            let start = index * 2 * frame_length;
            self.bytes
                .copy_within(start..start + frame_length, index * frame_length);
        }
        self.bytes.truncate(kept * frame_length);
        self.delays = self
            .delays
            .chunks(2)
            .map(|pair| pair.iter().sum())
            .collect();
    }

    /// `plays` tells how often an animation plays, or `None` for ever.
    pub(crate) fn finish(self, cors_status: CorsStatus, plays: Option<u32>) -> Option<RasterImage> {
        let (width, height) = self.size?;
        let is_animated = self.delays.len() > 1;
        let frame_length = self.bytes.len() / self.delays.len();
        let frames = self
            .delays
            .iter()
            .enumerate()
            .map(|(index, delay)| ImageFrame {
                delay: is_animated.then_some(*delay),
                byte_range: index * frame_length..(index + 1) * frame_length,
                width,
                height,
            })
            .collect();
        Some(RasterImage {
            metadata: ImageMetadata { width, height },
            format: PixelFormat::RGBA8,
            id: None,
            cors_status,
            load_time: None,
            bytes: Arc::new(self.bytes),
            frames,
            is_opaque: !self.has_transparency,
            loop_count: is_animated.then(|| {
                plays
                    .and_then(NonZeroU32::new)
                    .map_or(Repeat::Infinite, Repeat::Finite)
            }),
        })
    }
}
