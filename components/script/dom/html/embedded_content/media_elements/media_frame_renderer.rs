/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::{Arc, Mutex, RwLock, Weak};

use euclid::default::Size2D;
use layout_api::{MediaFrame, VideoChroma};
use media::{GLPlayerMsg, GLPlayerMsgForward, WindowGLContext};
use paint_api::{CrossProcessPaintApi, ImageUpdate, SerializableImageData};
use pixels::RasterImage;
use servo_base::generic_channel::{GenericCallback, GenericSharedMemory};
use servo_base::id::WebViewId;
use servo_media::player::video::{ColorMatrix, VideoFrame, VideoFrameData, VideoFrameRenderer};
use webrender_api::{
    ColorRange, ExternalImageData, ExternalImageId, ExternalImageType, ImageBufferKind,
    ImageDescriptor, ImageDescriptorFlags, ImageFormat, ImageKey, YuvColorSpace,
};

use crate::tasks::task_source::SendableTaskSource;

#[derive(MallocSizeOf, PartialEq)]
enum FrameStatus {
    Locked,
    Unlocked,
}

#[derive(MallocSizeOf)]
pub(crate) struct FrameHolder(FrameStatus, VideoFrame);

impl FrameHolder {
    fn new(frame: VideoFrame) -> FrameHolder {
        FrameHolder(FrameStatus::Unlocked, frame)
    }

    fn lock(&mut self) {
        if self.0 == FrameStatus::Unlocked {
            self.0 = FrameStatus::Locked;
        };
    }

    fn unlock(&mut self) {
        if self.0 == FrameStatus::Locked {
            self.0 = FrameStatus::Unlocked;
        };
    }

    fn set(&mut self, new_frame: VideoFrame) {
        if self.0 == FrameStatus::Unlocked {
            self.1 = new_frame
        };
    }

    fn get(&self) -> (u32, Size2D<i32>, usize) {
        if self.0 == FrameStatus::Locked {
            (
                self.1.get_texture_id(),
                Size2D::new(self.1.get_width(), self.1.get_height()),
                0,
            )
        } else {
            unreachable!();
        }
    }

    pub(crate) fn get_frame(&self) -> VideoFrame {
        self.1.clone()
    }
}

#[derive(MallocSizeOf)]
pub(crate) struct MediaFrameRenderer {
    webview_id: WebViewId,
    player_id: Option<usize>,
    #[conditional_malloc_size_of]
    glplayer_id: Arc<RwLock<Option<u64>>>,
    paint_api: CrossProcessPaintApi,
    player_context: WindowGLContext,
    current_frame: Option<MediaFrame>,
    old_frame: Vec<ImageKey>,
    very_old_frame: Vec<ImageKey>,
    current_frame_holder: Option<FrameHolder>,
    /// <https://html.spec.whatwg.org/multipage/#poster-frame>
    poster_frame: Option<MediaFrame>,
}

impl MediaFrameRenderer {
    pub(crate) fn new(
        webview_id: WebViewId,
        paint_api: CrossProcessPaintApi,
        player_context: WindowGLContext,
    ) -> Self {
        Self {
            webview_id,
            player_id: None,
            glplayer_id: Arc::new(RwLock::new(None)),
            paint_api,
            player_context,
            current_frame: None,
            old_frame: Vec::new(),
            very_old_frame: Vec::new(),
            current_frame_holder: None,
            poster_frame: None,
        }
    }

    pub(crate) fn current_frame(&self) -> Option<MediaFrame> {
        self.current_frame
    }

    pub(crate) fn poster_frame(&self) -> Option<MediaFrame> {
        self.poster_frame
    }

    pub(crate) fn current_frame_holder(&self) -> Option<&FrameHolder> {
        self.current_frame_holder.as_ref()
    }

    pub(crate) fn setup(
        &mut self,
        player_id: usize,
        task_source: SendableTaskSource,
        weak_video_renderer: Weak<Mutex<MediaFrameRenderer>>,
    ) {
        self.player_id = Some(player_id);
        let glplayer_id = self.glplayer_id.clone();
        let callback = GenericCallback::new(move |message| {
            let message = message.unwrap();
            let weak_video_renderer = weak_video_renderer.clone();

            let glplayer_id = glplayer_id.clone();
            task_source.queue(task!(handle_glplayer_message: move || {
                trace!("GLPlayer message {:?}", message);

                let Some(video_renderer) = weak_video_renderer.upgrade() else {
                    return;
                };

                match message {
                    GLPlayerMsgForward::Lock(sender) => {
                        if let Some(holder) = video_renderer
                            .lock()
                            .unwrap()
                            .current_frame_holder
                            .as_mut() {
                                holder.lock();
                                sender.send(holder.get()).unwrap();
                            };
                    },
                    GLPlayerMsgForward::Unlock() => {
                        if let Some(holder) = video_renderer
                            .lock()
                            .unwrap()
                            .current_frame_holder
                            .as_mut() { holder.unlock() }
                    },
                    GLPlayerMsgForward::PlayerId(id) => {
                        let mut glplayer_id = glplayer_id.write().unwrap();
                        if let Some(already_set_id) = *glplayer_id {
                            error!("Player id already set to {already_set_id} will be replaced with {id}");
                        }
                        *glplayer_id = Some(id);
                    },
                }
            }));
        })
        .expect("Could not create callback");

        if let Some(glplayer_thread_sender) = &self.player_context.glplayer_thread_sender {
            glplayer_thread_sender
                .send(GLPlayerMsg::RegisterPlayer(callback))
                .unwrap();
        }
    }

    /// The images that WebRender needs for this frame.
    fn planes(&self, frame: &VideoFrame) -> Vec<(ImageDescriptor, SerializableImageData)> {
        let (width, height) = (frame.get_width(), frame.get_height());
        let describe = |width, height, format| {
            ImageDescriptor::new(width, height, format, ImageDescriptorFlags::empty())
        };
        let raw = |data: &Arc<Vec<u8>>| {
            SerializableImageData::Raw(GenericSharedMemory::from_arc_vec(data.clone()))
        };
        let bgra = describe(width, height, ImageFormat::BGRA8);
        match frame.data() {
            VideoFrameData::Planar {
                luma, blue, red, ..
            } => {
                let half = describe((width + 1) / 2, (height + 1) / 2, ImageFormat::R8);
                vec![
                    (describe(width, height, ImageFormat::R8), raw(luma)),
                    (half, raw(blue)),
                    (half, raw(red)),
                ]
            },
            VideoFrameData::Raw(data) => vec![(bgra, raw(data))],
            VideoFrameData::Texture(_) | VideoFrameData::OESTexture(_) => {
                let Some(glplayer_id) = *self.glplayer_id.read().unwrap() else {
                    return vec![];
                };
                let texture_target = if frame.is_external_oes() {
                    ImageBufferKind::TextureExternal
                } else {
                    ImageBufferKind::Texture2D
                };
                let data = SerializableImageData::External(ExternalImageData {
                    id: ExternalImageId(glplayer_id),
                    channel_index: 0,
                    image_type: ExternalImageType::TextureHandle(texture_target),
                    normalized_uvs: false,
                });
                vec![(bgra, data)]
            },
        }
    }

    pub(crate) fn reset(&mut self) {
        self.player_id = None;

        if let Some(glplayer_id) = self.glplayer_id.write().unwrap().take() {
            self.player_context
                .send(GLPlayerMsg::UnregisterPlayer(glplayer_id));
        }

        self.current_frame_holder = None;

        let current_frame = self.current_frame.take();
        let updates: smallvec::SmallVec<[ImageUpdate; 1]> = current_frame
            .iter()
            .flat_map(image_keys)
            .chain(self.old_frame.drain(..))
            .chain(self.very_old_frame.drain(..))
            .map(ImageUpdate::DeleteImage)
            .collect();

        if !updates.is_empty() {
            self.paint_api
                .update_images(self.webview_id.into(), updates);
        }
    }

    pub(crate) fn set_poster_frame(&mut self, image: Option<Arc<RasterImage>>) {
        self.poster_frame = image.and_then(|image| {
            image.id.map(|image_key| MediaFrame {
                image_key,
                chroma: None,
                width: image.metadata.width as i32,
                height: image.metadata.height as i32,
            })
        });
    }
}

impl Drop for MediaFrameRenderer {
    fn drop(&mut self) {
        self.reset();
    }
}

impl VideoFrameRenderer for MediaFrameRenderer {
    fn render(&mut self, frame: VideoFrame) {
        if self.player_id.is_none() ||
            (frame.is_gl_texture() && self.glplayer_id.read().unwrap().is_none())
        {
            return;
        }

        let planes = self.planes(&frame);
        let chroma_colors = match frame.data() {
            VideoFrameData::Planar {
                matrix,
                is_full_range,
                ..
            } => Some((
                match matrix {
                    ColorMatrix::Bt601 => YuvColorSpace::Rec601,
                    ColorMatrix::Bt709 => YuvColorSpace::Rec709,
                    ColorMatrix::Bt2020 => YuvColorSpace::Rec2020,
                },
                if *is_full_range {
                    ColorRange::Full
                } else {
                    ColorRange::Limited
                },
            )),
            _ => None,
        };
        let mut updates: smallvec::SmallVec<[ImageUpdate; 1]> = std::mem::replace(
            &mut self.very_old_frame,
            std::mem::take(&mut self.old_frame),
        )
        .into_iter()
        .map(ImageUpdate::DeleteImage)
        .collect();

        let same_images = self.current_frame.filter(|current_frame| {
            current_frame.width == frame.get_width() &&
                current_frame.height == frame.get_height() &&
                current_frame.chroma.is_some() == chroma_colors.is_some()
        });
        let keys = match same_images {
            Some(current_frame) => {
                let keys: Vec<_> = image_keys(&current_frame).collect();
                if !frame.is_gl_texture() {
                    for (key, (descriptor, data)) in keys.iter().zip(planes) {
                        updates.push(ImageUpdate::UpdateImage(*key, descriptor, data, None));
                    }
                }
                keys
            },
            None => {
                let mut keys = Vec::with_capacity(planes.len());
                for (descriptor, data) in planes {
                    let Some(key) = self.paint_api.generate_image_key_blocking(self.webview_id)
                    else {
                        return;
                    };
                    keys.push(key);
                    updates.push(ImageUpdate::AddImage(key, descriptor, data, false));
                }
                self.old_frame = self.current_frame.iter().flat_map(image_keys).collect();
                keys
            },
        };
        self.current_frame = Some(MediaFrame {
            image_key: keys[0],
            chroma: chroma_colors.map(|(color_space, color_range)| VideoChroma {
                blue_key: keys[1],
                red_key: keys[2],
                color_space,
                color_range,
            }),
            width: frame.get_width(),
            height: frame.get_height(),
        });
        self.current_frame_holder
            .get_or_insert_with(|| FrameHolder::new(frame.clone()))
            .set(frame);
        self.paint_api
            .update_images(self.webview_id.into(), updates);
    }
}

fn image_keys(frame: &MediaFrame) -> impl Iterator<Item = ImageKey> + use<> {
    let chroma_keys = frame.chroma.map(|chroma| [chroma.blue_key, chroma.red_key]);
    std::iter::once(frame.image_key).chain(chroma_keys.into_iter().flatten())
}
