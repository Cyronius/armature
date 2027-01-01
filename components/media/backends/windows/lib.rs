/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Plays video and sound with the decoders of Windows (Media Foundation) and the file readers of
//! `servo-media-demux`. See `docs/armature/media-windows.md`.

#![cfg(windows)]

mod decoder;
mod page_player;
mod player;
mod sink;
mod sound;
mod stream;
mod support;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak, mpsc};

use servo_base::generic_channel::GenericCallback;
use servo_media::{Backend, BackendInit, SupportsMediaType};
use servo_media_audio::context::{AudioContext, AudioContextOptions};
use servo_media_audio::decoder::{
    AudioDecoder, AudioDecoderCallbacks, AudioDecoderError, AudioDecoderOptions,
};
use servo_media_audio::sink::AudioSinkError;
use servo_media_audio::{AudioBackend, AudioStreamReader};
use servo_media_dummy::DummyBackend;
use servo_media_player::audio::AudioRenderer;
use servo_media_player::context::PlayerGLContext;
use servo_media_player::video::VideoFrameRenderer;
use servo_media_player::{Player, PlayerEvent, StreamType};
use servo_media_streams::capture::MediaTrackConstraintSet;
use servo_media_streams::device_monitor::MediaDeviceMonitor;
use servo_media_streams::registry::MediaStreamId;
use servo_media_streams::{MediaOutput, MediaSocket, MediaStreamType};
use servo_media_traits::{ClientContextId, MediaInstance};
use servo_media_webrtc::{WebRtcController, WebRtcSignaller};

use crate::page_player::PagePlayer;
use crate::sink::WindowsAudioSink;
use crate::support::Answer;

type Instance = Weak<Mutex<dyn MediaInstance>>;

/// Capture, media streams and WebRTC have no Windows version, so the dummy backend answers.
pub struct WindowsBackend {
    instances: Mutex<Vec<(ClientContextId, Instance)>>,
    next_id: AtomicUsize,
}

impl BackendInit for WindowsBackend {
    fn init() -> Box<dyn Backend> {
        Box::new(Self {
            instances: Mutex::new(vec![]),
            next_id: AtomicUsize::new(1),
        })
    }
}

impl WindowsBackend {
    fn new_id(&self) -> usize {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    fn register(&self, context: &ClientContextId, instance: Instance) {
        let mut instances = lock(&self.instances);
        instances.retain(|(_, instance)| instance.strong_count() > 0);
        instances.push((*context, instance));
    }

    fn for_each_instance(&self, context: &ClientContextId, act: impl Fn(&dyn MediaInstance)) {
        // The list is free again before an instance can drop here.
        let instances: Vec<_> = lock(&self.instances)
            .iter()
            .filter(|(owner, _)| owner == context)
            .filter_map(|(_, instance)| instance.upgrade())
            .collect();
        for instance in instances {
            act(&*lock(&instance));
        }
    }
}

impl Backend for WindowsBackend {
    fn create_player(
        &self,
        context: &ClientContextId,
        stream_type: StreamType,
        callback: GenericCallback<PlayerEvent>,
        video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
        audio_renderer: Option<Arc<Mutex<dyn AudioRenderer>>>,
        gl_context: Box<dyn PlayerGLContext>,
    ) -> Arc<Mutex<dyn Player>> {
        if stream_type == StreamType::Stream {
            return DummyBackend.create_player(
                context,
                stream_type,
                callback,
                video_renderer,
                audio_renderer,
                gl_context,
            );
        }
        let player = Arc::new(Mutex::new(PagePlayer::new(
            self.new_id(),
            callback,
            video_renderer,
            audio_renderer,
        )));
        let instance: Arc<Mutex<dyn MediaInstance>> = player.clone();
        self.register(context, Arc::downgrade(&instance));
        player
    }

    fn create_audio_context(
        &self,
        context: &ClientContextId,
        options: AudioContextOptions,
    ) -> Result<Arc<Mutex<AudioContext>>, AudioSinkError> {
        // Dropped contexts leave the list by themselves, so nobody has to receive their message.
        let (sender, _) = mpsc::channel();
        let audio_context = Arc::new(Mutex::new(AudioContext::new::<Self>(
            self.new_id(),
            context,
            Arc::new(Mutex::new(sender)),
            options,
        )?));
        let instance: Arc<Mutex<dyn MediaInstance>> = audio_context.clone();
        self.register(context, Arc::downgrade(&instance));
        Ok(audio_context)
    }

    fn can_play_type(&self, media_type: &str) -> SupportsMediaType {
        match support::can_play_type(media_type) {
            Answer::No => SupportsMediaType::No,
            Answer::Maybe => SupportsMediaType::Maybe,
            Answer::Probably => SupportsMediaType::Probably,
        }
    }

    fn mute(&self, context: &ClientContextId, is_muted: bool) {
        self.for_each_instance(context, |instance| {
            let _ = instance.mute(is_muted);
        });
    }

    fn suspend(&self, context: &ClientContextId) {
        self.for_each_instance(context, |instance| {
            let _ = instance.suspend();
        });
    }

    fn resume(&self, context: &ClientContextId) {
        self.for_each_instance(context, |instance| {
            let _ = instance.resume();
        });
    }

    fn create_audiostream(&self) -> MediaStreamId {
        DummyBackend.create_audiostream()
    }

    fn create_videostream(&self) -> MediaStreamId {
        DummyBackend.create_videostream()
    }

    fn create_stream_output(&self) -> Box<dyn MediaOutput> {
        DummyBackend.create_stream_output()
    }

    fn create_stream_and_socket(
        &self,
        stream_type: MediaStreamType,
    ) -> (Box<dyn MediaSocket>, MediaStreamId) {
        DummyBackend.create_stream_and_socket(stream_type)
    }

    fn create_audioinput_stream(&self, set: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        DummyBackend.create_audioinput_stream(set)
    }

    fn create_videoinput_stream(&self, set: MediaTrackConstraintSet) -> Option<MediaStreamId> {
        DummyBackend.create_videoinput_stream(set)
    }

    fn create_webrtc(&self, signaller: Box<dyn WebRtcSignaller>) -> WebRtcController {
        DummyBackend.create_webrtc(signaller)
    }

    fn get_device_monitor(&self) -> Box<dyn MediaDeviceMonitor> {
        DummyBackend.get_device_monitor()
    }
}

impl AudioBackend for WindowsBackend {
    type Sink = WindowsAudioSink;

    fn make_decoder() -> Box<dyn AudioDecoder> {
        Box::new(SoundFileDecoder)
    }

    fn make_sink() -> Result<Self::Sink, AudioSinkError> {
        Ok(WindowsAudioSink::default())
    }

    fn make_streamreader(
        id: MediaStreamId,
        sample_rate: f32,
        quantum_size: usize,
    ) -> Result<Box<dyn AudioStreamReader + Send>, AudioSinkError> {
        DummyBackend::make_streamreader(id, sample_rate, quantum_size)
    }
}

/// Decodes a whole file for `decodeAudioData()`.
struct SoundFileDecoder;

impl AudioDecoder for SoundFileDecoder {
    fn decode(
        &self,
        data: Vec<u8>,
        callbacks: AudioDecoderCallbacks,
        options: Option<AudioDecoderOptions>,
    ) {
        let rate = options.unwrap_or_default().sample_rate as u32;
        let decode = AssertUnwindSafe(|| support::decode_sound_file(data, Some(rate)));
        let result = catch_unwind(decode).unwrap_or_else(|_| Err("internal error".into()));
        match result {
            Ok((channels, _)) => {
                callbacks.ready(channels.len() as u32);
                for (index, samples) in channels.into_iter().enumerate() {
                    callbacks.progress(Box::new(samples), 1 << index);
                }
                callbacks.eos();
            },
            Err(error) => callbacks.error(AudioDecoderError::Backend(error)),
        }
    }
}

/// A panic in one thread must not spread to the others, such as the thread of the page.
fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
