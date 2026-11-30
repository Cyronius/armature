/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::{Arc, OnceLock};

use malloc_size_of_derive::MallocSizeOf;
use pixels::{PixelFormat, RasterImage, load_svg_embedded_image};

use crate::model::style::ImageRendering;

#[derive(Clone, Debug, MallocSizeOf)]
pub struct SvgImage {
    #[conditional_malloc_size_of]
    source: Arc<BitmapSource>,
    pub rendering: ImageRendering,
}

#[derive(Debug, MallocSizeOf)]
struct BitmapSource {
    #[conditional_malloc_size_of]
    encoded: Arc<Vec<u8>>,
    decoded: OnceLock<Option<RasterImage>>,
}

impl SvgImage {
    pub fn new(encoded: Arc<Vec<u8>>, rendering: ImageRendering) -> Self {
        Self {
            source: Arc::new(BitmapSource {
                encoded,
                decoded: OnceLock::new(),
            }),
            rendering,
        }
    }

    pub(crate) fn pixmap(&self) -> Option<tiny_skia::PixmapRef<'_>> {
        let raster = self
            .source
            .decoded
            .get_or_init(|| {
                load_svg_embedded_image(&self.source.encoded)
                    .filter(|raster| raster.format == PixelFormat::RGBA8)
            })
            .as_ref()?;
        let frame = raster.first_frame();
        tiny_skia::PixmapRef::from_bytes(frame.bytes, frame.width, frame.height)
    }
}

impl PartialEq for SvgImage {
    fn eq(&self, other: &Self) -> bool {
        self.rendering == other.rendering && self.source.encoded == other.source.encoded
    }
}
