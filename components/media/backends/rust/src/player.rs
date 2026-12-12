/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Whole-buffer player: pushed bytes are accumulated and decoded at
//! end-of-stream (Symphonia/rav1d via the supplied decode function, or
//! FFmpeg in the ffmpeg backend), then played with cpal with position
//! tracking, basic seek, and timestamped video frame delivery.

use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use servo_base::generic_channel::GenericCallback;
use servo_media_player::audio::AudioRenderer;
use servo_media_player::context::PlayerGLContext;
use servo_media_player::metadata::Metadata;
use servo_media_player::video::{Buffer, VideoFrame, VideoFrameData, VideoFrameRenderer};
use servo_media_player::{PlaybackState, Player, PlayerError, PlayerEvent};
use servo_media_traits::{ClientContextId, MediaInstance, MediaInstanceError};

use crate::decode::{DecodeFn, DecodedMedia};

struct RawBuffer {
    data: Arc<Vec<u8>>,
}

impl Buffer for RawBuffer {
    fn to_vec(&self) -> Option<VideoFrameData> {
        Some(VideoFrameData::Raw(self.data.clone()))
    }
}

struct Playback {
    samples: Vec<f32>,
    rate: u32,
    channels: u8,
    pos_frames: f64,
    playing: bool,
    volume: f32,
    muted: bool,
    rate_factor: f64,
    delivered_frames: usize,
}

struct Inner {
    data: Vec<u8>,
    media: Option<DecodedMedia>,
    decoding: bool,
    state: PlaybackState,
    want_playing: bool,
    volume: f64,
    muted: bool,
    playback_rate: f64,
    pending_seek: Option<f64>,
    stream: Option<cpal::Stream>,
}

pub struct RustPlayer {
    id: ClientContextId,
    observer: Arc<Mutex<GenericCallback<PlayerEvent>>>,
    inner: Arc<Mutex<Inner>>,
    playback: Arc<Mutex<Playback>>,
    decode: DecodeFn,
    renderer: Arc<Mutex<Option<Arc<Mutex<dyn VideoFrameRenderer>>>>>,
    ticker_running: Arc<AtomicBool>,
    weak_self: Mutex<Option<Arc<Mutex<RustPlayer>>>>,
}

impl RustPlayer {
    pub fn new(
        id: ClientContextId,
        events: GenericCallback<PlayerEvent>,
        video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
        _audio_renderer: Option<Arc<Mutex<dyn AudioRenderer>>>,
        _gl_context: Box<dyn PlayerGLContext>,
        decode: DecodeFn,
    ) -> Arc<Mutex<Self>> {
        let player = Arc::new(Mutex::new(Self {
            id,
            observer: Arc::new(Mutex::new(events)),
            inner: Arc::new(Mutex::new(Inner {
                data: Vec::new(),
                media: None,
                decoding: false,
                state: PlaybackState::Stopped,
                want_playing: false,
                volume: 1.0,
                muted: false,
                playback_rate: 1.0,
                pending_seek: None,
                stream: None,
            })),
            playback: Arc::new(Mutex::new(Playback {
                samples: Vec::new(),
                rate: 0,
                channels: 1,
                pos_frames: 0.0,
                playing: false,
                volume: 1.0,
                muted: false,
                rate_factor: 1.0,
                delivered_frames: 0,
            })),
            decode,
            renderer: Arc::new(Mutex::new(video_renderer)),
            ticker_running: Arc::new(AtomicBool::new(false)),
            weak_self: Mutex::new(None),
        }));
        *player.lock().unwrap().weak_self.lock().unwrap() = Some(player.clone());
        player
    }

    fn notify(&self, event: PlayerEvent) {
        let _ = self.observer.lock().unwrap().send(event);
    }

    fn set_state(&self, state: PlaybackState) {
        {
            let mut inner = self.inner.lock().unwrap();
            let same = matches!(
                (&inner.state, &state),
                (PlaybackState::Stopped, PlaybackState::Stopped) |
                    (PlaybackState::Buffering, PlaybackState::Buffering) |
                    (PlaybackState::Paused, PlaybackState::Paused) |
                    (PlaybackState::Playing, PlaybackState::Playing)
            );
            if same {
                return;
            }
            inner.state = state.clone();
        }
        self.notify(PlayerEvent::StateChanged(state));
    }

    fn start_playback(&self) {
        // Build (or rebuild) the cpal stream from the decoded media.
        let (samples, rate, channels) = {
            let inner = self.inner.lock().unwrap();
            match &inner.media {
                Some(media) => match &media.audio {
                    Some((s, r, c)) => (s.clone(), *r, *c),
                    None => (Vec::new(), 0, 1),
                },
                None => return,
            }
        };
        {
            let mut pb = self.playback.lock().unwrap();
            pb.samples = samples;
            pb.rate = rate;
            pb.channels = channels.max(1);
            pb.playing = true;
            if let Some(seek) = self.inner.lock().unwrap().pending_seek.take() {
                pb.pos_frames = seek * rate as f64;
                self.notify(PlayerEvent::SeekDone(seek));
            }
        }
        if self.inner.lock().unwrap().stream.is_none() {
            match self.build_stream() {
                Ok(stream) => {
                    let _ = stream.play();
                    self.inner.lock().unwrap().stream = Some(stream);
                },
                Err(e) => {
                    self.notify(PlayerEvent::Error(e));
                    return;
                },
            }
        } else if let Some(stream) = &self.inner.lock().unwrap().stream {
            let _ = stream.play();
        }
        self.spawn_ticker();
    }

    fn build_stream(&self) -> Result<cpal::Stream, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no output device".to_string())?;
        let supported = device
            .default_output_config()
            .map_err(|e| format!("no output config: {e}"))?;
        let config: cpal::StreamConfig = supported.config();
        let playback = self.playback.clone();
        match supported.sample_format() {
            cpal::SampleFormat::F32 => Self::build_typed::<f32>(&device, config, playback),
            cpal::SampleFormat::I16 => Self::build_typed::<i16>(&device, config, playback),
            cpal::SampleFormat::U16 => Self::build_typed::<u16>(&device, config, playback),
            cpal::SampleFormat::I32 => Self::build_typed::<i32>(&device, config, playback),
            cpal::SampleFormat::U32 => Self::build_typed::<u32>(&device, config, playback),
            cpal::SampleFormat::F64 => Self::build_typed::<f64>(&device, config, playback),
            _ => Err("only common output formats supported".to_string()),
        }
    }

    fn build_typed<T>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        playback: Arc<Mutex<Playback>>,
    ) -> Result<cpal::Stream, String>
    where
        T: cpal::SizedSample + cpal::FromSample<f32>,
    {
        let channels = config.channels.max(1) as usize;
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _| {
                    let mut pb = match playback.try_lock() {
                        Ok(g) => g,
                        Err(_) => {
                            data.fill(T::from_sample(0.0));
                            return;
                        },
                    };
                    if !pb.playing || pb.rate == 0 {
                        data.fill(T::from_sample(0.0));
                        return;
                    }
                    let src_ch = pb.channels.max(1) as usize;
                    let gain = if pb.muted { 0.0 } else { pb.volume };
                    for frame in data.chunks_mut(channels) {
                        let pos = pb.pos_frames;
                        let idx = pos.floor() as usize;
                        let frac = (pos - idx as f64) as f32;
                        let total_frames = pb.samples.len() / src_ch;
                        if idx >= total_frames {
                            frame.fill(T::from_sample(0.0));
                            continue;
                        }
                        let next = (idx + 1).min(total_frames - 1);
                        for (out_ch, slot) in frame.iter_mut().enumerate() {
                            let sc = out_ch.min(src_ch - 1);
                            let a = pb.samples[idx * src_ch + sc];
                            let b = pb.samples[next * src_ch + sc];
                            *slot = T::from_sample((a + (b - a) * frac) * gain);
                        }
                        pb.pos_frames += pb.rate_factor;
                    }
                },
                |_| {},
                None,
            )
            .map_err(|e| format!("build stream: {e}"))
    }

    fn spawn_ticker(&self) {
        if self.ticker_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let inner = self.inner.clone();
        let playback = self.playback.clone();
        let observer = self.observer.clone();
        let renderer = self.renderer.clone();
        let running = self.ticker_running.clone();
        thread::spawn(move || {
            let mut last_pos: Option<f64> = None;
            loop {
                thread::sleep(Duration::from_millis(50));
                let (pos_sec, duration, done) = {
                    let pb = playback.lock().unwrap();
                    if !pb.playing {
                        (0.0, 0.0, false)
                    } else {
                        let rate = pb.rate.max(1) as f64;
                        let pos = pb.pos_frames / rate;
                        let dur = if pb.rate > 0 {
                            pb.samples.len() as f64 / pb.channels.max(1) as f64 / pb.rate as f64
                        } else {
                            0.0
                        };
                        (pos, dur, pb.pos_frames >= (dur * rate) && dur > 0.0)
                    }
                };
                if !running.load(Ordering::SeqCst) {
                    break;
                }
                // Deliver due video frames.
                {
                    let media_frames: Vec<(f64, i32, i32, Arc<Vec<u8>>)> = {
                        let inner = inner.lock().unwrap();
                        match &inner.media {
                            Some(media) => media
                                .frames
                                .iter()
                                .map(|(pts, f)| {
                                    (
                                        *pts,
                                        f.width as i32,
                                        f.height as i32,
                                        Arc::new(f.rgba.clone()),
                                    )
                                })
                                .collect(),
                            None => Vec::new(),
                        }
                    };
                    let mut pb = playback.lock().unwrap();
                    while pb.delivered_frames < media_frames.len() {
                        let (pts, w, h, rgba) = &media_frames[pb.delivered_frames];
                        let pts = *pts;
                        if pts > pos_sec && !done {
                            break;
                        }
                        if let Some(renderer) = renderer.lock().unwrap().as_ref() &&
                            let Some(frame) = VideoFrame::new(
                                *w,
                                *h,
                                Arc::new(RawBuffer { data: rgba.clone() }),
                            )
                        {
                            renderer.lock().unwrap().render(frame);
                        }
                        pb.delivered_frames += 1;
                    }
                }
                if done {
                    playback.lock().unwrap().playing = false;
                    {
                        let mut inner = inner.lock().unwrap();
                        inner.want_playing = false;
                        inner.state = PlaybackState::Stopped;
                    }
                    let _ = observer
                        .lock()
                        .unwrap()
                        .send(PlayerEvent::StateChanged(PlaybackState::Stopped));
                    let _ = observer.lock().unwrap().send(PlayerEvent::EndOfStream);
                    break;
                }
                if last_pos != Some(pos_sec) {
                    last_pos = Some(pos_sec);
                    let _ = observer
                        .lock()
                        .unwrap()
                        .send(PlayerEvent::PositionChanged(pos_sec));
                    let _ = duration;
                }
                if !playback.lock().unwrap().playing && !inner.lock().unwrap().want_playing {
                    break;
                }
            }
            running.store(false, Ordering::SeqCst);
        });
    }

    fn pause_stream(&self) {
        if let Some(stream) = &self.inner.lock().unwrap().stream {
            let _ = stream.pause();
        }
        self.playback.lock().unwrap().playing = false;
    }
}

impl MediaInstance for RustPlayer {
    fn get_id(&self) -> usize {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.id.hash(&mut hasher);
        hasher.finish() as usize
    }

    fn mute(&self, val: bool) -> Result<(), MediaInstanceError> {
        let _ = self.set_mute(val);
        Ok(())
    }
    fn suspend(&self) -> Result<(), MediaInstanceError> {
        let _ = self.pause();
        Ok(())
    }
    fn resume(&self) -> Result<(), MediaInstanceError> {
        let _ = self.play();
        Ok(())
    }
}

impl Player for RustPlayer {
    fn play(&self) -> Result<(), PlayerError> {
        self.inner.lock().unwrap().want_playing = true;
        self.set_state(PlaybackState::Playing);
        if self.inner.lock().unwrap().media.is_some() {
            self.start_playback();
        }
        Ok(())
    }

    fn pause(&self) -> Result<(), PlayerError> {
        self.inner.lock().unwrap().want_playing = false;
        self.pause_stream();
        self.set_state(PlaybackState::Paused);
        Ok(())
    }

    fn paused(&self) -> bool {
        matches!(self.inner.lock().unwrap().state, PlaybackState::Paused)
    }

    fn can_resume(&self) -> bool {
        self.inner.lock().unwrap().media.is_some()
    }

    fn stop(&self) -> Result<(), PlayerError> {
        self.inner.lock().unwrap().want_playing = false;
        self.pause_stream();
        self.playback.lock().unwrap().pos_frames = 0.0;
        self.playback.lock().unwrap().delivered_frames = 0;
        self.set_state(PlaybackState::Stopped);
        Ok(())
    }

    fn seek(&self, time: f64) -> Result<(), PlayerError> {
        let mut inner = self.inner.lock().unwrap();
        if inner.media.is_none() {
            inner.pending_seek = Some(time);
            return Ok(());
        }
        let rate = inner
            .media
            .as_ref()
            .unwrap()
            .audio
            .as_ref()
            .map(|(_, r, _)| *r as f64)
            .unwrap_or(0.0);
        drop(inner);
        let mut pb = self.playback.lock().unwrap();
        pb.pos_frames = (time * rate).max(0.0);
        pb.delivered_frames = 0;
        drop(pb);
        self.notify(PlayerEvent::SeekDone(time));
        Ok(())
    }

    fn seekable(&self) -> Vec<Range<f64>> {
        let inner = self.inner.lock().unwrap();
        match &inner.media {
            Some(media) if media.duration > 0.0 => vec![0.0..media.duration],
            _ => Vec::new(),
        }
    }

    fn set_mute(&self, muted: bool) -> Result<(), PlayerError> {
        self.inner.lock().unwrap().muted = muted;
        self.playback.lock().unwrap().muted = muted;
        Ok(())
    }

    fn muted(&self) -> bool {
        self.inner.lock().unwrap().muted
    }

    fn set_volume(&self, volume: f64) -> Result<(), PlayerError> {
        self.inner.lock().unwrap().volume = volume;
        self.playback.lock().unwrap().volume = volume as f32;
        Ok(())
    }

    fn volume(&self) -> f64 {
        self.inner.lock().unwrap().volume
    }

    fn set_input_size(&self, _size: u64) -> Result<(), PlayerError> {
        Ok(())
    }

    fn set_seekable(&self, _seekable: bool) -> Result<(), PlayerError> {
        Ok(())
    }

    fn set_download_buffering_enabled(&self, _enabled: bool) -> Result<(), PlayerError> {
        Ok(())
    }

    fn set_playback_rate(&self, playback_rate: f64) -> Result<(), PlayerError> {
        self.inner.lock().unwrap().playback_rate = playback_rate;
        self.playback.lock().unwrap().rate_factor = playback_rate.max(0.0);
        Ok(())
    }

    fn playback_rate(&self) -> f64 {
        self.inner.lock().unwrap().playback_rate
    }

    fn push_data(&self, data: Vec<u8>) -> Result<(), PlayerError> {
        self.inner.lock().unwrap().data.extend_from_slice(&data);
        Ok(())
    }

    fn end_of_stream(&self) -> Result<(), PlayerError> {
        {
            let mut inner = self.inner.lock().unwrap();
            if inner.decoding {
                return Ok(());
            }
            inner.decoding = true;
        }
        let inner = self.inner.clone();
        let observer = self.observer.clone();
        let decode = self.decode.clone();
        let weak_self = self.weak_self.lock().unwrap().clone();
        thread::spawn(move || {
            let data = inner.lock().unwrap().data.clone();
            let result = decode(&data);
            match result {
                Ok(media) => {
                    let duration = media.duration;
                    let metadata = Metadata {
                        duration: if duration > 0.0 {
                            Some(Duration::from_secs_f64(duration))
                        } else {
                            None
                        },
                        width: media.width,
                        height: media.height,
                        format: media.format.clone(),
                        is_seekable: true,
                        video_tracks: if media.width > 0 {
                            vec!["video".to_string()]
                        } else {
                            Vec::new()
                        },
                        audio_tracks: if media.audio.is_some() {
                            vec!["audio".to_string()]
                        } else {
                            Vec::new()
                        },
                        is_live: false,
                        title: None,
                    };
                    let _ = observer
                        .lock()
                        .unwrap()
                        .send(PlayerEvent::MetadataUpdated(metadata));
                    let _ = observer.lock().unwrap().send(PlayerEvent::DurationChanged(
                        if duration > 0.0 {
                            Some(Duration::from_secs_f64(duration))
                        } else {
                            None
                        },
                    ));
                    let want_playing = {
                        let mut inner = inner.lock().unwrap();
                        inner.media = Some(media);
                        inner.decoding = false;
                        inner.want_playing
                    };
                    if want_playing && let Some(player) = weak_self {
                        player.lock().unwrap().start_playback();
                    }
                },
                Err(e) => {
                    inner.lock().unwrap().decoding = false;
                    let _ = observer.lock().unwrap().send(PlayerEvent::Error(e));
                },
            }
        });
        Ok(())
    }

    fn buffered(&self) -> Vec<Range<f64>> {
        self.seekable()
    }

    fn set_stream(
        &self,
        _stream: &servo_media_streams::registry::MediaStreamId,
        _only_stream: bool,
    ) -> Result<(), PlayerError> {
        Err(PlayerError::SetStreamFailed)
    }

    fn render_use_gl(&self) -> bool {
        false
    }

    fn set_audio_track(&self, _stream_index: i32, _enabled: bool) -> Result<(), PlayerError> {
        Ok(())
    }

    fn set_video_track(&self, _stream_index: i32, _enabled: bool) -> Result<(), PlayerError> {
        Ok(())
    }
}
