/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use malloc_size_of_derive::MallocSizeOf;

#[derive(Clone, MallocSizeOf)]
pub enum VideoFrameData {
    Raw(#[conditional_malloc_size_of] Arc<Vec<u8>>),
    /// The brightness of each pixel, then the blue and the red part at half the width and height.
    Planar {
        #[conditional_malloc_size_of]
        luma: Arc<Vec<u8>>,
        #[conditional_malloc_size_of]
        blue: Arc<Vec<u8>>,
        #[conditional_malloc_size_of]
        red: Arc<Vec<u8>>,
        matrix: ColorMatrix,
        is_full_range: bool,
    },
    Texture(u32),
    OESTexture(u32),
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum ColorMatrix {
    Bt601,
    Bt709,
    Bt2020,
}

pub trait Buffer: Send + Sync {
    fn to_vec(&self) -> Option<VideoFrameData>;

    /// The pixels as BGRA. Only a buffer with [`VideoFrameData::Planar`] needs this.
    fn to_bgra(&self) -> Option<Vec<u8>> {
        None
    }
}

#[derive(Clone, MallocSizeOf)]
pub struct VideoFrame {
    width: i32,
    height: i32,
    data: VideoFrameData,
    #[ignore_malloc_size_of = "Difficult"]
    _buffer: Arc<dyn Buffer>,
}

impl VideoFrame {
    pub fn new(width: i32, height: i32, buffer: Arc<dyn Buffer>) -> Option<Self> {
        let data = buffer.to_vec()?;
        Some(VideoFrame {
            width,
            height,
            data,
            _buffer: buffer,
        })
    }

    pub fn get_width(&self) -> i32 {
        self.width
    }

    pub fn get_height(&self) -> i32 {
        self.height
    }

    pub fn data(&self) -> &VideoFrameData {
        &self.data
    }

    /// The pixels as BGRA.
    pub fn get_data(&self) -> Arc<Vec<u8>> {
        match self.data {
            VideoFrameData::Raw(ref data) => data.clone(),
            VideoFrameData::Planar { .. } => {
                let black = || vec![0; self.width as usize * self.height as usize * 4];
                Arc::new(self._buffer.to_bgra().unwrap_or_else(black))
            },
            _ => unreachable!("invalid raw data request for texture frame"),
        }
    }

    pub fn get_texture_id(&self) -> u32 {
        match self.data {
            VideoFrameData::Texture(data) | VideoFrameData::OESTexture(data) => data,
            _ => unreachable!("invalid texture id request for raw data frame"),
        }
    }

    pub fn is_gl_texture(&self) -> bool {
        matches!(
            self.data,
            VideoFrameData::Texture(_) | VideoFrameData::OESTexture(_)
        )
    }

    pub fn is_external_oes(&self) -> bool {
        matches!(self.data, VideoFrameData::OESTexture(_))
    }
}

pub trait VideoFrameRenderer: Send + 'static {
    fn render(&mut self, frame: VideoFrame);
}
