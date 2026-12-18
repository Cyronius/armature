/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Live capture for `getUserMedia`: audio via cpal input devices, video
//! via `shiguredo_video_device` (V4L2 on Linux, AVFoundation on macOS,
//! Media Foundation on Windows). Captured audio samples accumulate in a
//! shared buffer drained by `AudioStreamReader`s (WebAudio media-stream
//! sources) and by the player's live-audio pull. Video frames are
//! converted to RGBA and kept as the latest frame, delivered to DOM
//! tracks and canvas capture through `MediaStream::latest_video_frame`
//! and the `VideoFrameSource` returned by `create_video_frame_source`.

use std::any::Any;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use servo_media_audio::AudioStreamReader;
use servo_media_audio::block::Block;
use servo_media_audio::sink::AudioSinkError;
use servo_media_streams::capture::{CaptureSettings, Constrain, MediaTrackConstraintSet};
use servo_media_streams::device_monitor::{MediaDeviceInfo, MediaDeviceKind, MediaDeviceMonitor};
use servo_media_streams::registry::{
    MediaStreamId, get_stream, register_stream, unregister_stream,
};
use servo_media_streams::{LiveVideoFrame, MediaStream, MediaStreamType, VideoFrameSource};
use shiguredo_video_device::{
    PixelFormat, VideoCapture, VideoCaptureConfig, VideoDeviceList, VideoFrame,
};

#[derive(Default)]
pub(crate) struct CaptureState {
    /// Interleaved f32 samples at `rate`.
    pub buffer: VecDeque<f32>,
    pub channels: u8,
    pub rate: u32,
    pub running: bool,
    #[allow(dead_code)]
    stream: Option<cpal::Stream>,
}

#[derive(Default)]
pub(crate) struct VideoCaptureState {
    pub latest_rgba: Option<(u32, u32, Vec<u8>)>,
    pub frame_count: u64,
    pub capture: Option<VideoCapture>,
}

/// A registered stream backed by live capture.
pub struct CaptureStream {
    id: MediaStreamId,
    ty: MediaStreamType,
    pub(crate) state: Arc<Mutex<CaptureState>>,
    pub(crate) video: Arc<Mutex<VideoCaptureState>>,
    pub(crate) settings: CaptureSettings,
}

impl MediaStream for CaptureStream {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_mut_any(&mut self) -> &mut dyn Any {
        self
    }
    fn set_id(&mut self, id: MediaStreamId) {
        self.id = id;
    }
    fn ty(&self) -> MediaStreamType {
        self.ty
    }
    fn latest_video_frame(&self) -> Option<LiveVideoFrame> {
        let st = self.video.lock().unwrap();
        let (width, height, rgba) = st.latest_rgba.as_ref()?;
        Some(LiveVideoFrame {
            width: *width,
            height: *height,
            rgba: Arc::from(rgba.as_slice()),
            sequence: st.frame_count,
        })
    }
    fn pull_live_audio(&self, frames: usize, sample_rate: f32) -> Option<Vec<f32>> {
        let channels = self.state.lock().unwrap().channels.max(1) as usize;
        let reader =
            CaptureStreamReader::from_state(self.state.clone(), sample_rate, frames.max(1));
        use servo_media_audio::AudioStreamReader as _;
        let block = reader.pull();
        let mut out = Vec::with_capacity(block.frames() * channels);
        for f in 0..block.frames() {
            for ch in 0..channels {
                out.push(block.data_chan(ch as u8)[f]);
            }
        }
        Some(out)
    }
    fn capture_settings(&self) -> CaptureSettings {
        let mut settings = self.settings.clone();
        if self.ty == MediaStreamType::Audio {
            let st = self.state.lock().unwrap();
            settings.sample_rate = st.rate;
            settings.channel_count = st.channels.max(1) as u32;
        }
        settings
    }
}

/// `VideoFrameSource` for canvas capture: frames pushed by script become
/// the latest frame of a registered video stream.
pub struct RustVideoFrameSource {
    video: Arc<Mutex<VideoCaptureState>>,
}

impl VideoFrameSource for RustVideoFrameSource {
    fn push_frame(&self, width: u32, height: u32, rgba: Arc<[u8]>) -> bool {
        if (width * height * 4) as usize != rgba.len() {
            return false;
        }
        if let Ok(mut st) = self.video.try_lock() {
            st.latest_rgba = Some((width, height, rgba.to_vec()));
            st.frame_count += 1;
            true
        } else {
            false
        }
    }
}

/// Create a video stream fed by `push_frame` (canvas `captureStream`).
pub fn create_video_frame_source() -> (MediaStreamId, Box<dyn VideoFrameSource>) {
    let video = Arc::new(Mutex::new(VideoCaptureState::default()));
    let source = RustVideoFrameSource {
        video: video.clone(),
    };
    let stream = CaptureStream {
        id: MediaStreamId::new(),
        ty: MediaStreamType::Video,
        state: Arc::new(Mutex::new(CaptureState::default())),
        video,
        settings: CaptureSettings::default(),
    };
    let id = register_stream(Arc::new(Mutex::new(stream)));
    (id, Box::new(source))
}

impl Drop for CaptureStream {
    fn drop(&mut self) {
        unregister_stream(&self.id);
    }
}

fn start_audio_capture(state: Arc<Mutex<CaptureState>>) -> Result<(), String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "no input device".to_string())?;
    let supported = device
        .default_input_config()
        .map_err(|e| format!("no input config: {e}"))?;
    let config: cpal::StreamConfig = supported.config();
    {
        let mut st = state.lock().unwrap();
        st.channels = supported.channels() as u8;
        st.rate = supported.sample_rate();
    }
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build_input_typed::<f32>(&device, config, state.clone()),
        cpal::SampleFormat::I16 => build_input_typed::<i16>(&device, config, state.clone()),
        cpal::SampleFormat::U16 => build_input_typed::<u16>(&device, config, state.clone()),
        cpal::SampleFormat::I32 => build_input_typed::<i32>(&device, config, state.clone()),
        cpal::SampleFormat::U32 => build_input_typed::<u32>(&device, config, state.clone()),
        cpal::SampleFormat::F64 => build_input_typed::<f64>(&device, config, state.clone()),
        _ => return Err("unsupported capture sample format".to_string()),
    }?;
    stream
        .play()
        .map_err(|e| format!("start capture stream: {e}"))?;
    let mut st = state.lock().unwrap();
    st.stream = Some(stream);
    st.running = true;
    Ok(())
}

fn build_input_typed<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    state: Arc<Mutex<CaptureState>>,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
    f32: cpal::FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                if let Ok(mut st) = state.try_lock() {
                    // Bound the backlog so realtime capture cannot grow
                    // without limit when nobody is pulling.
                    let cap = (st.rate as usize) * (st.channels.max(1) as usize) * 5;
                    for s in data.iter() {
                        if st.buffer.len() < cap {
                            st.buffer
                                .push_back(<f32 as cpal::FromSample<T>>::from_sample_(*s));
                        }
                    }
                }
            },
            |_| {},
            None,
        )
        .map_err(|e| format!("build input stream: {e}"))
}

/// Create an audio capture stream, or `None` when no input device is
/// available (matching the script side's NotSupported behavior).
pub fn create_audioinput_stream(constraints: MediaTrackConstraintSet) -> Option<MediaStreamId> {
    // Only the default input device is supported; an exact deviceId for
    // anything else cannot be satisfied.
    if let Some(Constrain::Value(id)) = &constraints.device_id &&
        !id.is_empty() &&
        id != "default-audio-input"
    {
        return None;
    }
    let state = Arc::new(Mutex::new(CaptureState::default()));
    start_audio_capture(state.clone()).ok()?;
    let (sample_rate, channel_count) = {
        let st = state.lock().unwrap();
        (st.rate, st.channels.max(1) as u32)
    };
    let settings = CaptureSettings {
        device_id: "default-audio-input".to_string(),
        group_id: "default-audio-input".to_string(),
        sample_rate,
        channel_count,
        ..Default::default()
    };
    let stream = CaptureStream {
        id: MediaStreamId::new(),
        ty: MediaStreamType::Audio,
        state,
        video: Arc::new(Mutex::new(VideoCaptureState::default())),
        settings,
    };
    Some(register_stream(Arc::new(Mutex::new(stream))))
}

fn constraint_u32(value: &Option<Constrain<u32>>, default: u32) -> u32 {
    match value {
        Some(Constrain::Value(v)) => *v,
        _ => default,
    }
}

fn constraint_f64(value: &Option<Constrain<f64>>, default: f64) -> f64 {
    match value {
        Some(Constrain::Value(v)) => *v,
        _ => default,
    }
}

/// Create a video capture stream, or `None` when no camera is present.
pub fn create_videoinput_stream(constraints: MediaTrackConstraintSet) -> Option<MediaStreamId> {
    let devices = VideoDeviceList::enumerate().ok()?;
    let wanted: Option<String> = match &constraints.device_id {
        Some(Constrain::Value(id)) if !id.is_empty() => Some(id.clone()),
        _ => None,
    };
    let device = match &wanted {
        Some(id) => devices
            .as_slice()
            .iter()
            .find(|d| d.unique_id().unwrap_or_default() == *id)?,
        None => devices.as_slice().first()?,
    };
    let device_id = device.unique_id().unwrap_or_default();
    let width = constraint_u32(&constraints.width, 640) as i32;
    let height = constraint_u32(&constraints.height, 480) as i32;
    let fps = constraint_f64(&constraints.frame_rate, 30.0) as i32;

    let video = Arc::new(Mutex::new(VideoCaptureState::default()));
    let video_cb = video.clone();
    let mut capture = VideoCapture::new(
        VideoCaptureConfig {
            device_id: Some(device_id.clone()),
            width,
            height,
            fps,
            pixel_format: Some(PixelFormat::I420),
        },
        move |frame: VideoFrame<'_>| {
            if let Ok(mut st) = video_cb.try_lock() {
                st.latest_rgba = frame_to_rgba(&frame);
                st.frame_count += 1;
            }
        },
    )
    .ok()?;
    capture.start().ok()?;
    video.lock().unwrap().capture = Some(capture);

    let settings = CaptureSettings {
        device_id: device_id.clone(),
        group_id: device_id,
        width: width.max(0) as u32,
        height: height.max(0) as u32,
        frame_rate: fps.max(0) as f64,
        ..Default::default()
    };
    let stream = CaptureStream {
        id: MediaStreamId::new(),
        ty: MediaStreamType::Video,
        state: Arc::new(Mutex::new(CaptureState::default())),
        video,
        settings,
    };
    Some(register_stream(Arc::new(Mutex::new(stream))))
}

fn frame_to_rgba(frame: &VideoFrame<'_>) -> Option<(u32, u32, Vec<u8>)> {
    let w = frame.width.max(0) as u32;
    let h = frame.height.max(0) as u32;
    if w == 0 || h == 0 {
        return None;
    }
    let stride_y = if frame.stride > 0 {
        frame.stride as usize
    } else {
        w as usize
    };
    let stride_uv = if frame.stride_uv > 0 {
        frame.stride_uv as usize
    } else {
        stride_y
    };
    let y_plane = frame.data;
    let uv_plane = frame.uv_data?;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let yy = *y_plane.get(y as usize * stride_y + x as usize)? as f32 / 255.0;
            let (uu, vv) = match frame.pixel_format {
                PixelFormat::Nv12 => {
                    let base = (y as usize / 2) * stride_uv + (x as usize / 2) * 2;
                    (
                        *uv_plane.get(base)? as f32 / 255.0,
                        *uv_plane.get(base + 1)? as f32 / 255.0,
                    )
                },
                _ => {
                    // I420 planar: uv_data is treated as a single
                    // following plane in this API for I420 as well; the
                    // U plane has w*h/4 bytes, V follows. Fall back to
                    // packed handling via offsets below.
                    let chroma_w = (w as usize).div_ceil(2);
                    let idx = (y as usize / 2) * stride_uv + (x as usize / 2);
                    let u_size = chroma_w * (h as usize).div_ceil(2);
                    let uu = *uv_plane.get(idx)? as f32 / 255.0;
                    let vv = *uv_plane.get(u_size + idx)? as f32 / 255.0;
                    (uu, vv)
                },
            };
            let c = yy - 16.0 / 255.0;
            let d = uu - 128.0 / 255.0;
            let e = vv - 128.0 / 255.0;
            let r = (c * 1.164 + e * 1.596).clamp(0.0, 1.0);
            let g = (c * 1.164 - d * 0.392 - e * 0.813).clamp(0.0, 1.0);
            let b = (c * 1.164 + d * 2.017).clamp(0.0, 1.0);
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = (r * 255.0) as u8;
            rgba[i + 1] = (g * 255.0) as u8;
            rgba[i + 2] = (b * 255.0) as u8;
            rgba[i + 3] = 255;
        }
    }
    Some((w, h, rgba))
}

pub fn enumerate_capture_devices() -> Vec<MediaDeviceInfo> {
    let mut devices = Vec::new();
    let host = cpal::default_host();
    if host.default_input_device().is_some() {
        devices.push(MediaDeviceInfo {
            device_id: "default-audio-input".to_string(),
            kind: MediaDeviceKind::AudioInput,
            label: "Default audio input".to_string(),
            group_id: "default-audio-input".to_string(),
        });
    }
    if let Ok(list) = VideoDeviceList::enumerate() {
        for device in list.as_slice() {
            let name = device.name().unwrap_or_else(|_| "Camera".to_string());
            let id = device.unique_id().unwrap_or_else(|_| name.clone());
            devices.push(MediaDeviceInfo {
                device_id: id.clone(),
                kind: MediaDeviceKind::VideoInput,
                label: name,
                group_id: id,
            });
        }
    }
    devices
}

pub struct CaptureDeviceMonitor;

impl MediaDeviceMonitor for CaptureDeviceMonitor {
    fn enumerate_devices(&self) -> Option<Vec<MediaDeviceInfo>> {
        Some(enumerate_capture_devices())
    }
}

pub struct CaptureStreamReader {
    state: Arc<Mutex<CaptureState>>,
    sample_rate: f32,
    quantum_size: usize,
}

impl CaptureStreamReader {
    pub fn from_state(
        state: Arc<Mutex<CaptureState>>,
        sample_rate: f32,
        quantum_size: usize,
    ) -> Self {
        Self {
            state,
            sample_rate,
            quantum_size,
        }
    }
}

impl AudioStreamReader for CaptureStreamReader {
    fn pull(&self) -> Block {
        let want_frames = self.quantum_size.max(1);
        let (src_ch, src_rate) = {
            let st = self.state.lock().unwrap();
            (st.channels.max(1), st.rate.max(1) as f32)
        };
        let mut block = Block::for_channels_explicit(want_frames, src_ch);
        let mut st = self.state.lock().unwrap();
        if st.buffer.is_empty() {
            return block;
        }
        let ratio = src_rate as f64 / self.sample_rate.max(1.0) as f64;
        let avail_frames = st.buffer.len() / src_ch as usize;
        for f in 0..want_frames {
            let src_idx = ((f as f64 * ratio) as usize).min(avail_frames.saturating_sub(1));
            for ch in 0..src_ch {
                block.data_chan_mut(ch as u8)[f] =
                    st.buffer[src_idx * src_ch as usize + ch as usize];
            }
        }
        let consumed = ((want_frames as f64 * ratio) as usize).min(avail_frames);
        for _ in 0..consumed * src_ch as usize {
            st.buffer.pop_front();
        }
        block
    }

    fn start(&self) {}
    fn stop(&self) {}
}

/// Build an `AudioStreamReader` for a registered capture stream.
pub fn make_capture_reader(
    id: MediaStreamId,
    sample_rate: f32,
    quantum_size: usize,
) -> Result<Box<dyn AudioStreamReader + Send>, AudioSinkError> {
    let stream = get_stream(&id)
        .ok_or_else(|| AudioSinkError::Backend("unknown capture stream".to_string()))?;
    let state = {
        let locked = stream.lock().unwrap();
        let capture = locked
            .as_any()
            .downcast_ref::<CaptureStream>()
            .ok_or_else(|| AudioSinkError::Backend("not a capture stream".to_string()))?;
        capture.state.clone()
    };
    Ok(Box::new(CaptureStreamReader::from_state(
        state,
        sample_rate,
        quantum_size,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerate_does_not_crash() {
        let _ = enumerate_capture_devices();
    }

    #[test]
    fn reader_returns_silence_when_empty() {
        let state = Arc::new(Mutex::new(CaptureState {
            channels: 2,
            rate: 48000,
            ..Default::default()
        }));
        let reader = CaptureStreamReader::from_state(state, 44100.0, 128);
        let block = reader.pull();
        assert_eq!(block.frames(), 128);
        assert!(block.data_chan(0).iter().all(|s| *s == 0.0));
        assert!(block.data_chan(1).iter().all(|s| *s == 0.0));
    }

    #[test]
    fn audio_input_creation_is_graceful_without_device() {
        // On machines without an input device this returns None; with one
        // it returns a stream id. Either outcome must not panic.
        let _ = create_audioinput_stream(MediaTrackConstraintSet::default());
    }
}
