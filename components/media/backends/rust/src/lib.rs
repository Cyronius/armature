/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Pure-Rust media backend (selectable alternative to the GStreamer
//! backend): Symphonia decoding, cpal audio output/demux for audio,
//! mp4parse + rav1d for AV1 video in MP4, and the pure-Rust WebRTC
//! transport for peer connections. Video rendering is software RGBA;
//! hardware decode and capture are not yet supported.

pub mod capture;
pub mod decode;
pub mod decoder;
pub mod mse;
pub mod player;
pub mod sink;
pub mod video;

use std::any::Any;
use std::sync::{Arc, Mutex, mpsc};

use servo_base::generic_channel::GenericCallback;
use servo_media::streams::capture::MediaTrackConstraintSet;
use servo_media::streams::device_monitor::{MediaDeviceInfo, MediaDeviceMonitor};
use servo_media::streams::registry::{MediaStreamId, register_stream, unregister_stream};
use servo_media::streams::{MediaOutput, MediaSocket, MediaStream, MediaStreamType};
use servo_media::traits::ClientContextId;
use servo_media::webrtc::{WebRtcBackend, WebRtcController, WebRtcSignaller};
use servo_media::{Backend, BackendInit, SupportsMediaType};
use servo_media_audio::block::Block;
use servo_media_audio::context::{AudioContext, AudioContextOptions};
use servo_media_audio::decoder::AudioDecoder;
use servo_media_audio::sink::AudioSinkError;
use servo_media_audio::{AudioBackend, AudioStreamReader};
use servo_media_player::audio::AudioRenderer;
use servo_media_player::context::PlayerGLContext;
use servo_media_player::video::VideoFrameRenderer;
use servo_media_player::{Player, PlayerEvent, StreamType};

use crate::decode::DecodeFn;
use crate::decoder::SymphoniaDecoder;
use crate::player::RustPlayer;
use crate::sink::CpalSink;

pub struct RustBackend;

pub struct RustBackendWithDecode {
    pub decode: DecodeFn,
}

impl RustBackend {
    pub fn backend_with_decode(decode: DecodeFn) -> RustBackendWithDecode {
        RustBackendWithDecode { decode }
    }
}

struct RegStream {
    id: MediaStreamId,
    ty: MediaStreamType,
}

impl MediaStream for RegStream {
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
}

impl Drop for RegStream {
    fn drop(&mut self) {
        unregister_stream(&self.id);
    }
}

pub fn register_quiet_stream(ty: MediaStreamType) -> MediaStreamId {
    register_stream(Arc::new(Mutex::new(RegStream {
        id: MediaStreamId::new(),
        ty,
    })))
}

pub struct DummySocket;

pub fn dummy_socket() -> Box<dyn MediaSocket> {
    Box::new(DummySocket)
}

pub fn dummy_output() -> Box<dyn MediaOutput> {
    Box::new(DummyOutput)
}

impl MediaSocket for DummySocket {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub struct DummyOutput;
impl MediaOutput for DummyOutput {
    fn add_stream(&mut self, _stream: &MediaStreamId) {}
}

impl BackendInit for RustBackend {
    fn init() -> Box<dyn Backend> {
        Box::new(RustBackendWithDecode {
            decode: Arc::new(crate::decode::decode_rust),
        })
    }
}

fn create_player_impl(
    decode: DecodeFn,
    id: &ClientContextId,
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
        decode,
    )
}

impl Backend for RustBackendWithDecode {
    fn create_player(
        &self,
        id: &ClientContextId,
        _stream_type: StreamType,
        sender: GenericCallback<PlayerEvent>,
        video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
        audio_renderer: Option<Arc<Mutex<dyn AudioRenderer>>>,
        gl_context: Box<dyn PlayerGLContext>,
    ) -> Arc<Mutex<dyn Player>> {
        create_player_impl(
            self.decode.clone(),
            id,
            sender,
            video_renderer,
            audio_renderer,
            gl_context,
        )
    }

    fn create_audiostream(&self) -> MediaStreamId {
        register_quiet_stream(MediaStreamType::Audio)
    }

    fn create_videostream(&self) -> MediaStreamId {
        register_quiet_stream(MediaStreamType::Video)
    }

    fn create_stream_output(&self) -> Box<dyn MediaOutput> {
        Box::new(DummyOutput)
    }

    fn create_stream_and_socket(
        &self,
        ty: MediaStreamType,
    ) -> (Box<dyn MediaSocket>, MediaStreamId) {
        (Box::new(DummySocket), register_quiet_stream(ty))
    }

    fn create_audioinput_stream(&self, set: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        crate::capture::create_audioinput_stream(set)
    }

    fn create_videoinput_stream(&self, set: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        crate::capture::create_videoinput_stream(set)
    }

    fn create_video_frame_source(
        &self,
    ) -> Option<(
        MediaStreamId,
        Box<dyn servo_media_streams::VideoFrameSource>,
    )> {
        Some(crate::capture::create_video_frame_source())
    }

    fn create_audio_context(
        &self,
        _id: &ClientContextId,
        options: AudioContextOptions,
    ) -> Result<Arc<Mutex<AudioContext>>, AudioSinkError> {
        let (sender, _) = mpsc::channel();
        let sender = Arc::new(Mutex::new(sender));
        Ok(Arc::new(Mutex::new(AudioContext::new::<Self>(
            0,
            &ClientContextId::build(1, 1),
            sender,
            options,
        )?)))
    }

    fn create_webrtc(&self, signaller: Box<dyn WebRtcSignaller>) -> WebRtcController {
        WebRtcController::new::<Self>(signaller)
    }

    fn can_play_type(&self, media_type: &str) -> SupportsMediaType {
        let mt = media_type.split(';').next().unwrap_or("").trim();
        if mt.starts_with("audio/") || mt == "video/mp4" || mt == "video/webm" {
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
        Some(Box::new(crate::mse::RustMediaSource::new()))
    }

    fn get_device_monitor(&self) -> Box<dyn MediaDeviceMonitor> {
        Box::new(crate::capture::CaptureDeviceMonitor)
    }
}

impl AudioBackend for RustBackendWithDecode {
    type Sink = CpalSink;

    fn make_decoder() -> Box<dyn AudioDecoder> {
        Box::new(SymphoniaDecoder)
    }

    fn make_sink() -> Result<Self::Sink, AudioSinkError> {
        CpalSink::new()
    }

    fn make_streamreader(
        _id: MediaStreamId,
        _sample_rate: f32,
        _quantum_size: usize,
    ) -> Result<Box<dyn AudioStreamReader + Send>, AudioSinkError> {
        crate::capture::make_capture_reader(_id, _sample_rate, _quantum_size)
    }
}

impl WebRtcBackend for RustBackendWithDecode {
    type Controller = servo_media_webrtc_rs::Controller;

    fn construct_webrtc_controller(
        signaller: Box<dyn WebRtcSignaller>,
        thread: WebRtcController,
    ) -> Self::Controller {
        servo_media_webrtc_rs::PureRustBackend::construct_webrtc_controller(signaller, thread)
    }
}

// The plain RustBackend marker type also implements the backend traits by
// delegating to the default (pure-Rust) decode function, mirroring how
// the dummy backend is used directly.
impl Backend for RustBackend {
    fn create_player(
        &self,
        id: &ClientContextId,
        stream_type: StreamType,
        sender: GenericCallback<PlayerEvent>,
        video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
        audio_renderer: Option<Arc<Mutex<dyn AudioRenderer>>>,
        gl_context: Box<dyn PlayerGLContext>,
    ) -> Arc<Mutex<dyn Player>> {
        RustBackendWithDecode {
            decode: Arc::new(crate::decode::decode_rust),
        }
        .create_player(
            id,
            stream_type,
            sender,
            video_renderer,
            audio_renderer,
            gl_context,
        )
    }

    fn create_audiostream(&self) -> MediaStreamId {
        register_quiet_stream(MediaStreamType::Audio)
    }

    fn create_videostream(&self) -> MediaStreamId {
        register_quiet_stream(MediaStreamType::Video)
    }

    fn create_stream_output(&self) -> Box<dyn MediaOutput> {
        Box::new(DummyOutput)
    }

    fn create_stream_and_socket(
        &self,
        ty: MediaStreamType,
    ) -> (Box<dyn MediaSocket>, MediaStreamId) {
        (Box::new(DummySocket), register_quiet_stream(ty))
    }

    fn create_audioinput_stream(&self, set: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        crate::capture::create_audioinput_stream(set)
    }

    fn create_videoinput_stream(&self, set: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        crate::capture::create_videoinput_stream(set)
    }

    fn create_video_frame_source(
        &self,
    ) -> Option<(
        MediaStreamId,
        Box<dyn servo_media_streams::VideoFrameSource>,
    )> {
        Some(crate::capture::create_video_frame_source())
    }

    fn create_audio_context(
        &self,
        id: &ClientContextId,
        options: AudioContextOptions,
    ) -> Result<Arc<Mutex<AudioContext>>, AudioSinkError> {
        RustBackendWithDecode {
            decode: Arc::new(crate::decode::decode_rust),
        }
        .create_audio_context(id, options)
    }

    fn create_webrtc(&self, signaller: Box<dyn WebRtcSignaller>) -> WebRtcController {
        WebRtcController::new::<Self>(signaller)
    }

    fn can_play_type(&self, media_type: &str) -> SupportsMediaType {
        RustBackendWithDecode {
            decode: Arc::new(crate::decode::decode_rust),
        }
        .can_play_type(media_type)
    }

    fn supports_media_source(&self) -> bool {
        true
    }

    fn supports_media_source_type(&self, media_type: &str) -> bool {
        RustBackendWithDecode {
            decode: Arc::new(crate::decode::decode_rust),
        }
        .supports_media_source_type(media_type)
    }

    fn create_media_source(&self) -> Option<Box<dyn servo_media_player::mse::MediaSource>> {
        Some(Box::new(crate::mse::RustMediaSource::new()))
    }

    fn get_device_monitor(&self) -> Box<dyn MediaDeviceMonitor> {
        Box::new(crate::capture::CaptureDeviceMonitor)
    }
}

impl AudioBackend for RustBackend {
    type Sink = CpalSink;

    fn make_decoder() -> Box<dyn AudioDecoder> {
        Box::new(SymphoniaDecoder)
    }

    fn make_sink() -> Result<Self::Sink, AudioSinkError> {
        CpalSink::new()
    }

    fn make_streamreader(
        _id: MediaStreamId,
        _sample_rate: f32,
        _quantum_size: usize,
    ) -> Result<Box<dyn AudioStreamReader + Send>, AudioSinkError> {
        crate::capture::make_capture_reader(_id, _sample_rate, _quantum_size)
    }
}

impl WebRtcBackend for RustBackend {
    type Controller = servo_media_webrtc_rs::Controller;

    fn construct_webrtc_controller(
        signaller: Box<dyn WebRtcSignaller>,
        thread: WebRtcController,
    ) -> Self::Controller {
        servo_media_webrtc_rs::PureRustBackend::construct_webrtc_controller(signaller, thread)
    }
}
