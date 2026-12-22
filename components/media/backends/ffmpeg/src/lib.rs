/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! FFmpeg-backed media backend (selectable alternative to the GStreamer
//! backend), covering formats/codecs the pure-Rust backend does not yet
//! handle — notably WebM (VP8/VP9 + Opus) for media elements and WebAudio
//! `decodeAudioData`. Decoding is whole-buffer via the safe
//! `ffmpeg-the-third` API over a temporary file (its safe API has no
//! in-memory input); playback and audio output reuse the pure-Rust
//! backend's player and cpal sink.

use std::io::Write;
use std::sync::{Arc, Mutex};

use ffmpeg_the_third as ffmpeg;
use servo_base::generic_channel::GenericCallback;
use servo_media::streams::capture::MediaTrackConstraintSet;
use servo_media::streams::device_monitor::{MediaDeviceInfo, MediaDeviceMonitor};
use servo_media::streams::registry::MediaStreamId;
use servo_media::streams::{MediaOutput, MediaSocket, MediaStreamType};
use servo_media::traits::ClientContextId;
use servo_media::webrtc::{WebRtcBackend, WebRtcController, WebRtcSignaller};
use servo_media::{Backend, BackendInit, SupportsMediaType};
use servo_media_audio::block::Block;
use servo_media_audio::context::AudioContextOptions;
use servo_media_audio::decoder::{
    AudioDecoder, AudioDecoderCallbacks, AudioDecoderError, AudioDecoderOptions,
};
use servo_media_audio::sink::AudioSinkError;
use servo_media_audio::{AudioBackend, AudioStreamReader};
use servo_media_player::audio::AudioRenderer;
use servo_media_player::context::PlayerGLContext;
use servo_media_player::video::VideoFrameRenderer;
use servo_media_player::{Player, PlayerEvent, StreamType};
use servo_media_rust::decode::{DecodedMedia, VideoReader, VideoTrack};
use servo_media_rust::player::RustPlayer;
use servo_media_rust::sink::CpalSink;
use servo_media_rust::video::DecodedFrame;

pub struct FfmpegBackend;

struct TempFile {
    path: std::path::PathBuf,
}

impl TempFile {
    fn write(data: &[u8]) -> Result<Self, String> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut path = std::env::temp_dir();
        path.push(format!("servo-media-ffmpeg-{}-{n}", std::process::id()));
        let mut f = std::fs::File::create(&path).map_err(|e| format!("temp file: {e}"))?;
        f.write_all(data).map_err(|e| format!("write temp: {e}"))?;
        Ok(Self { path })
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn ffmpeg_init() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = ffmpeg::init();
    });
}

fn convert_audio_frame(frame: &ffmpeg::frame::Audio, channels: usize) -> Vec<f32> {
    let frames = frame.samples();
    let ch = channels.max(1);
    let mut out = vec![0.0f32; frames * ch];
    let read_f32 = |bytes: &[u8], i: usize| -> f32 {
        let b = i * 4;
        if b + 4 <= bytes.len() {
            f32::from_le_bytes(bytes[b..b + 4].try_into().unwrap())
        } else {
            0.0
        }
    };
    match frame.format() {
        ffmpeg::format::Sample::F32(ffmpeg::util::format::sample::Type::Packed) => {
            for i in 0..frames * ch {
                out[i] = read_f32(frame.data(0), i);
            }
        },
        ffmpeg::format::Sample::F32(ffmpeg::util::format::sample::Type::Planar) => {
            for c in 0..ch {
                let plane = if c < frame.planes() {
                    frame.data(c)
                } else {
                    &[][..]
                };
                for f in 0..frames {
                    out[f * ch + c] = read_f32(plane, f);
                }
            }
        },
        ffmpeg::format::Sample::I16(ffmpeg::util::format::sample::Type::Packed) => {
            let data = frame.data(0);
            for i in 0..frames * ch {
                let b = i * 2;
                if b + 2 <= data.len() {
                    out[i] =
                        i16::from_le_bytes(data[b..b + 2].try_into().unwrap()) as f32 / 32768.0;
                }
            }
        },
        ffmpeg::format::Sample::I16(ffmpeg::util::format::sample::Type::Planar) => {
            for c in 0..ch {
                let plane = if c < frame.planes() {
                    frame.data(c)
                } else {
                    &[][..]
                };
                for f in 0..frames {
                    let b = f * 2;
                    if b + 2 <= plane.len() {
                        out[f * ch + c] = i16::from_le_bytes(plane[b..b + 2].try_into().unwrap())
                            as f32 /
                            32768.0;
                    }
                }
            }
        },
        ffmpeg::format::Sample::U8(ffmpeg::util::format::sample::Type::Packed) => {
            let data = frame.data(0);
            for i in 0..frames * ch {
                out[i] = data
                    .get(i)
                    .map(|v| (*v as f32 - 128.0) / 128.0)
                    .unwrap_or(0.0);
            }
        },
        ffmpeg::format::Sample::U8(ffmpeg::util::format::sample::Type::Planar) => {
            for c in 0..ch {
                let plane = if c < frame.planes() {
                    frame.data(c)
                } else {
                    &[][..]
                };
                for f in 0..frames {
                    out[f * ch + c] = plane
                        .get(f)
                        .map(|v| (*v as f32 - 128.0) / 128.0)
                        .unwrap_or(0.0);
                }
            }
        },
        _ => {
            // Other sample formats (I32/F64/...) are left as silence in
            // this first cut; decoders normally normalize to one of the
            // formats above when configured via swresample, which is a
            // follow-up.
        },
    }
    out
}

/// Configure conversion only once a decoder has supplied an actual frame.
/// Container headers (in particular a partial MP4) may have dimensions but no
/// pixel format. Passing AV_PIX_FMT_NONE to libswscale can abort the process.
#[derive(Default)]
struct FrameConverter {
    state: Option<(ffmpeg::software::scaling::Context, ffmpeg::frame::Video)>,
}

impl FrameConverter {
    fn convert(&mut self, frame: &ffmpeg::frame::Video) -> Result<DecodedFrame, String> {
        let (format, width, height) = (frame.format(), frame.width(), frame.height());
        if format == ffmpeg::format::Pixel::None || width == 0 || height == 0 {
            return Err("Video frame has no pixel format or dimensions".to_owned());
        }
        // Streams can change resolution or pixel format between frames.
        if self.state.as_ref().is_none_or(|(scaler, _)| {
            let input = scaler.input();
            (input.format, input.width, input.height) != (format, width, height)
        }) {
            let scaler = ffmpeg::software::scaling::Context::get(
                format,
                width,
                height,
                ffmpeg::format::Pixel::RGBA,
                width,
                height,
                ffmpeg::software::scaling::flag::Flags::BILINEAR,
            )
            .map_err(|e| format!("scaler: {e}"))?;
            self.state = Some((scaler, ffmpeg::frame::Video::empty()));
        }
        let (scaler, rgba_frame) = self.state.as_mut().unwrap();
        scaler
            .run(frame, rgba_frame)
            .map_err(|e| format!("scale: {e}"))?;
        let stride = rgba_frame.stride(0);
        let row_bytes = width as usize * 4;
        let mut rgba = Vec::with_capacity(row_bytes * height as usize);
        for row in rgba_frame
            .data(0)
            .chunks_exact(stride)
            .take(height as usize)
        {
            rgba.extend_from_slice(&row[..row_bytes]);
        }
        Ok(DecodedFrame {
            width,
            height,
            rgba,
        })
    }
}

/// A paused video only needs the first decoded picture. Keep its compressed
/// packets for replay and seeking instead of retaining every frame in RGBA.
struct PacketVideo {
    packets: Vec<ffmpeg::Packet>,
    decoder: ffmpeg::decoder::Video,
    time_base: f64,
    next: usize,
    drained: bool,
    pending: Option<(f64, ffmpeg::frame::Video)>,
    position: Option<f64>,
}

impl PacketVideo {
    fn read_picture(&mut self) -> Option<(f64, ffmpeg::frame::Video)> {
        let mut frame = ffmpeg::frame::Video::empty();
        loop {
            if self.decoder.receive_frame(&mut frame).is_ok() {
                let pts = frame
                    .timestamp()
                    .or_else(|| frame.pts())
                    .unwrap_or_default();
                return Some((pts as f64 * self.time_base, frame));
            }
            if let Some(packet) = self.packets.get(self.next) {
                self.next += 1;
                // A partial packet may become complete in the next prefix.
                let _ = self.decoder.send_packet(packet);
            } else if !self.drained {
                self.drained = true;
                let _ = self.decoder.send_eof();
            } else {
                return None;
            }
        }
    }
}

impl VideoReader for PacketVideo {
    fn frame_at(&mut self, seconds: f64) -> Result<Option<DecodedFrame>, String> {
        let last = self.position.unwrap_or(0.0);
        if seconds < last || seconds - last > 1.0 {
            // Seek in decode order to the nearest preceding keyframe, then
            // let the decoder put the pictures back in presentation order.
            self.next = self
                .packets
                .iter()
                .rposition(|packet| {
                    packet.is_key() &&
                        packet
                            .pts()
                            .is_some_and(|pts| pts as f64 * self.time_base <= seconds)
                })
                .unwrap_or(0);
            self.decoder.flush();
            self.drained = false;
            self.pending = self.read_picture();
        }
        self.position = Some(seconds);
        let mut due = None;
        while self
            .pending
            .as_ref()
            .is_some_and(|(pts, _)| *pts <= seconds)
        {
            due = self.pending.take();
            self.pending = self.read_picture();
        }
        due.map(|(_, frame)| FrameConverter::default().convert(&frame))
            .transpose()
    }
}

/// Decode audio and prepare the first video track for on-demand playback.
pub fn decode_ffmpeg(data: &[u8]) -> Result<DecodedMedia, String> {
    ffmpeg_init();
    let tmp = TempFile::write(data)?;
    let mut ictx =
        ffmpeg::format::input(&tmp.path).map_err(|e| format!("ffmpeg open failed: {e}"))?;

    let mut duration = ictx.duration() as f64 / 1_000_000.0;
    if duration < 0.0 {
        duration = 0.0;
    }
    let format = ictx.format().name().to_string();

    let audio_index = ictx
        .streams()
        .best(ffmpeg::media::Type::Audio)
        .map(|s| s.index());
    let video_index = ictx
        .streams()
        .best(ffmpeg::media::Type::Video)
        .map(|s| s.index());

    let mut audio_out: Option<(Vec<f32>, u32, u8)> = None;
    let mut video = None;
    let mut width = 0u32;
    let mut height = 0u32;

    if let Some(ai) = audio_index {
        let (channels, rate, samples) = {
            let stream = ictx.stream(ai).ok_or("audio stream missing")?;
            let params = stream.parameters();
            let codec = ffmpeg::codec::decoder::find(params.id()).ok_or("audio codec not found")?;
            let mut ctx = ffmpeg::codec::Context::new_with_codec(codec);
            ctx.set_parameters(params)
                .map_err(|e| format!("audio context params: {e}"))?;
            let opened = ctx
                .decoder()
                .open()
                .map_err(|e| format!("audio decoder open: {e}"))?;
            let mut decoder = opened
                .audio()
                .map_err(|e| format!("audio decoder type: {e}"))?;
            let channels = decoder.ch_layout().channels() as usize;
            let rate = decoder.rate();
            let mut samples: Vec<f32> = Vec::new();
            let mut frame = ffmpeg::frame::Audio::empty();
            for item in ictx.packets() {
                let Ok((s, packet)) = item else { continue };
                if s.index() != ai {
                    continue;
                }
                if decoder.send_packet(&packet).is_err() {
                    continue;
                }
                while decoder.receive_frame(&mut frame).is_ok() {
                    samples.extend_from_slice(&convert_audio_frame(&frame, channels));
                }
            }
            let _ = decoder.send_eof();
            while decoder.receive_frame(&mut frame).is_ok() {
                samples.extend_from_slice(&convert_audio_frame(&frame, channels));
            }
            (channels, rate, samples)
        };
        audio_out = if samples.is_empty() {
            None
        } else {
            Some((samples, rate, channels as u8))
        };
    }

    if let Some(vi) = video_index {
        let mut ictx2 =
            ffmpeg::format::input(&tmp.path).map_err(|e| format!("ffmpeg reopen failed: {e}"))?;
        let (time_base, decoder) = {
            let stream = ictx2.stream(vi).ok_or("video stream missing")?;
            let time_base = stream.time_base();
            let params = stream.parameters();
            let codec = ffmpeg::codec::decoder::find(params.id()).ok_or("video codec not found")?;
            let mut ctx = ffmpeg::codec::Context::new_with_codec(codec);
            ctx.set_parameters(params)
                .map_err(|e| format!("video context params: {e}"))?;
            let opened = ctx
                .decoder()
                .open()
                .map_err(|e| format!("video decoder open: {e}"))?;
            let decoder = opened
                .video()
                .map_err(|e| format!("video decoder type: {e}"))?;
            (time_base, decoder)
        };
        width = decoder.width();
        height = decoder.height();
        let tb = f64::from(time_base);
        let packets: Vec<_> = ictx2
            .packets()
            .filter_map(|item| {
                let (stream, packet) = item.ok()?;
                (stream.index() == vi).then_some(packet)
            })
            .collect();
        if duration == 0.0 {
            for packet in &packets {
                if let Some(pts) = packet.pts() {
                    duration = duration.max((pts as f64 + packet.duration() as f64) * tb);
                }
            }
        }
        let mut reader = PacketVideo {
            packets,
            decoder,
            time_base: tb,
            next: 0,
            drained: false,
            pending: None,
            position: None,
        };
        if let Some((pts, first)) = reader.read_picture() {
            width = first.width();
            height = first.height();
            reader.pending = Some((pts, first));
            video = Some(VideoTrack {
                reader: Arc::new(Mutex::new(reader)),
                offset: 0.0,
            });
        }
    }

    Ok(DecodedMedia {
        audio: audio_out,
        frames: Vec::new(),
        video,
        duration,
        width,
        height,
        format,
        eos: true,
    })
}

struct FfmpegAudioDecoder;

impl AudioDecoder for FfmpegAudioDecoder {
    fn decode(
        &self,
        data: Vec<u8>,
        callbacks: AudioDecoderCallbacks,
        options: Option<AudioDecoderOptions>,
    ) {
        let target_rate = options.map(|o| o.sample_rate).unwrap_or(44100.0) as u32;
        match decode_ffmpeg(&data) {
            Ok(media) => match media.audio {
                Some((samples, rate, channels)) => {
                    let resampled = if rate != target_rate && target_rate > 0 {
                        servo_media_rust::decode::resample_interleaved(
                            &samples,
                            channels as usize,
                            rate,
                            target_rate,
                        )
                    } else {
                        samples
                    };
                    callbacks.ready(channels as u32);
                    let ch_count = channels as usize;
                    let frames = resampled.len() / ch_count.max(1);
                    for ch in 0..ch_count {
                        let mut planar = vec![0.0f32; frames];
                        for f in 0..frames {
                            planar[f] = resampled[f * ch_count + ch];
                        }
                        callbacks.progress(Box::new(planar) as Box<dyn AsRef<[f32]>>, ch as u32);
                    }
                    callbacks.eos();
                },
                None => callbacks.error(AudioDecoderError::InvalidMediaFormat),
            },
            Err(e) => callbacks.error(AudioDecoderError::Backend(e)),
        }
    }
}

impl BackendInit for FfmpegBackend {
    fn init() -> Box<dyn Backend> {
        Box::new(FfmpegBackend)
    }
}

impl Backend for FfmpegBackend {
    fn create_player(
        &self,
        id: &ClientContextId,
        _stream_type: StreamType,
        sender: GenericCallback<PlayerEvent>,
        video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
        audio_renderer: Option<Arc<Mutex<dyn AudioRenderer>>>,
        gl_context: Box<dyn PlayerGLContext>,
    ) -> Arc<Mutex<dyn Player>> {
        RustPlayer::new(
            *id,
            sender,
            video_renderer,
            audio_renderer,
            gl_context,
            Arc::new(decode_ffmpeg),
        )
    }

    fn create_audiostream(&self) -> MediaStreamId {
        servo_media_rust::register_quiet_stream(MediaStreamType::Audio)
    }

    fn create_videostream(&self) -> MediaStreamId {
        servo_media_rust::register_quiet_stream(MediaStreamType::Video)
    }

    fn create_stream_output(&self) -> Box<dyn MediaOutput> {
        servo_media_rust::dummy_output()
    }

    fn create_stream_and_socket(
        &self,
        ty: MediaStreamType,
    ) -> (Box<dyn MediaSocket>, MediaStreamId) {
        (
            servo_media_rust::dummy_socket(),
            servo_media_rust::register_quiet_stream(ty),
        )
    }

    fn create_audioinput_stream(&self, set: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        servo_media_rust::capture::create_audioinput_stream(set)
    }

    fn create_videoinput_stream(&self, set: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        servo_media_rust::capture::create_videoinput_stream(set)
    }

    fn create_video_frame_source(
        &self,
    ) -> Option<(
        MediaStreamId,
        Box<dyn servo_media_streams::VideoFrameSource>,
    )> {
        Some(servo_media_rust::capture::create_video_frame_source())
    }

    fn create_audio_context(
        &self,
        _id: &ClientContextId,
        options: AudioContextOptions,
    ) -> Result<Arc<Mutex<servo_media_audio::context::AudioContext>>, AudioSinkError> {
        let (sender, _) = std::sync::mpsc::channel();
        let sender = Arc::new(Mutex::new(sender));
        Ok(Arc::new(Mutex::new(
            servo_media_audio::context::AudioContext::new::<Self>(
                0,
                &ClientContextId::build(1, 1),
                sender,
                options,
            )?,
        )))
    }

    fn create_webrtc(&self, signaller: Box<dyn WebRtcSignaller>) -> WebRtcController {
        WebRtcController::new::<Self>(signaller)
    }

    fn can_play_type(&self, media_type: &str) -> SupportsMediaType {
        let mt = media_type.split(';').next().unwrap_or("").trim();
        if mt.starts_with("audio/") || mt.starts_with("video/") {
            SupportsMediaType::Maybe
        } else {
            SupportsMediaType::No
        }
    }

    fn supports_media_source(&self) -> bool {
        true
    }

    fn supports_media_source_type(&self, media_type: &str) -> bool {
        media_type.contains("mp4") || media_type.contains("webm")
    }

    fn create_media_source(&self) -> Option<Box<dyn servo_media_player::mse::MediaSource>> {
        Some(Box::new(servo_media_rust::mse::RustMediaSource::new()))
    }

    fn get_device_monitor(&self) -> Box<dyn MediaDeviceMonitor> {
        Box::new(servo_media_rust::capture::CaptureDeviceMonitor)
    }
}

impl AudioBackend for FfmpegBackend {
    type Sink = CpalSink;

    fn make_decoder() -> Box<dyn AudioDecoder> {
        Box::new(FfmpegAudioDecoder)
    }

    fn make_sink() -> Result<Self::Sink, AudioSinkError> {
        CpalSink::new()
    }

    fn make_streamreader(
        _id: MediaStreamId,
        _sample_rate: f32,
        _quantum_size: usize,
    ) -> Result<Box<dyn AudioStreamReader + Send>, AudioSinkError> {
        servo_media_rust::capture::make_capture_reader(_id, _sample_rate, _quantum_size)
    }
}

impl WebRtcBackend for FfmpegBackend {
    type Controller = servo_media_webrtc_rs::Controller;

    fn construct_webrtc_controller(
        signaller: Box<dyn WebRtcSignaller>,
        thread: WebRtcController,
    ) -> Self::Controller {
        servo_media_webrtc_rs::PureRustBackend::construct_webrtc_controller(signaller, thread)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_a_frame_format_and_tracks_dimensions() {
        use ffmpeg::format::Pixel;
        use ffmpeg::frame::Video;

        ffmpeg_init();
        let mut converter = FrameConverter::default();
        let mut header = Video::empty();
        header.set_width(640);
        header.set_height(360);
        assert!(converter.convert(&header).is_err());
        assert!(converter.state.is_none());
        for (pixel, width) in [(Pixel::RGB24, 16), (Pixel::GRAY8, 16), (Pixel::GRAY8, 32)] {
            let mut frame = Video::new(pixel, width, 16);
            frame.data_mut(0).fill(0);
            let result = converter.convert(&frame).unwrap();
            assert_eq!((result.width, result.height), (width, 16));
            assert_eq!(result.rgba.len(), width as usize * 16 * 4);
            assert_eq!(&result.rgba[..4], &[0, 0, 0, 255]);
        }
    }

    #[test]
    fn decodes_webm_audio_and_video() {
        let data = include_bytes!("../tests/fixtures/test.webm");
        let media = decode_ffmpeg(data).unwrap();
        assert!(media.audio.is_some(), "expected decoded audio");
        let (samples, rate, _ch) = media.audio.unwrap();
        assert_eq!(rate, 48000);
        assert!(samples.len() > 10000, "samples={}", samples.len());
        assert!(
            media.frames.is_empty(),
            "preload must not expand all video frames"
        );
        let video = media.video.expect("expected video reader");
        let mut reader = video.reader.lock().unwrap();
        let first = reader.frame_at(0.1).unwrap().expect("first picture");
        assert_eq!(first.rgba.len(), 64 * 64 * 4);
        assert!(reader.frame_at(0.1).unwrap().is_none());
        assert!(reader.frame_at(0.4).unwrap().is_some());
        let replay = reader.frame_at(0.1).unwrap().expect("seek back");
        assert_eq!(first.rgba, replay.rgba);
        assert_eq!(media.width, 64);
    }
}
