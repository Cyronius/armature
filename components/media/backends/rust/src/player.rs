/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Streaming player: pushed bytes go into an `AppendingBuffer` decoded
//! incrementally on a decode thread (Symphonia/rav1d via the supplied
//! decode function, or FFmpeg in the ffmpeg backend), so playback can
//! start before end-of-stream. Decoded audio plays through cpal with
//! position tracking and basic seek; video frames are delivered to the
//! renderer by pts. Live capture/receive streams (`set_stream`) are
//! delivered by dedicated threads: latest video frame to the renderer,
//! pulled audio samples into the cpal playback buffer.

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
use servo_media_streams::{MediaStream, MediaStreamType};
use servo_media_traits::{ClientContextId, MediaInstance, MediaInstanceError};

use crate::decode::{
    AppendingBuffer, DecodeFn, DecodedChunk, DecodedMedia, PollStatus, StreamingDecoder,
    StreamingFactory, prefix_factory,
};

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
    /// Wall-clock position for video-only media (no audio clock).
    wall_pos: f64,
    playing: bool,
    volume: f32,
    muted: bool,
    rate_factor: f64,
    delivered_frames: usize,
}

type LiveStream = Arc<Mutex<dyn MediaStream>>;

struct Inner {
    buffer: Arc<AppendingBuffer>,
    media: Option<DecodedMedia>,
    decode_thread_running: bool,
    info_sent: bool,
    prerolled: bool,
    eos_decoded: bool,
    playback_started: bool,
    state: PlaybackState,
    want_playing: bool,
    volume: f64,
    muted: bool,
    playback_rate: f64,
    pending_seek: Option<f64>,
    stream: Option<cpal::Stream>,
    mse_source: Option<crate::mse::RustMediaSource>,
    live_video: Option<LiveStream>,
    live_audio: Option<LiveStream>,
    live_gen: u64,
}

/// The DOM renderer uploads BGRA pixels. Notify the document after the
/// upload so it can paint the new image, including the first paused frame.
fn present_frame(
    renderer: &Mutex<Option<Arc<Mutex<dyn VideoFrameRenderer>>>>,
    observer: &Mutex<GenericCallback<PlayerEvent>>,
    mut frame: crate::video::DecodedFrame,
) {
    let Some(renderer) = renderer.lock().unwrap().clone() else {
        return;
    };
    for pixel in frame.rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    if let Some(video_frame) = VideoFrame::new(
        frame.width as i32,
        frame.height as i32,
        Arc::new(RawBuffer {
            data: Arc::new(frame.rgba),
        }),
    ) {
        renderer.lock().unwrap().render(video_frame);
        let _ = observer
            .lock()
            .unwrap()
            .send(PlayerEvent::VideoFrameUpdated);
    }
}

pub struct RustPlayer {
    id: ClientContextId,
    observer: Arc<Mutex<GenericCallback<PlayerEvent>>>,
    inner: Arc<Mutex<Inner>>,
    playback: Arc<Mutex<Playback>>,
    decode: DecodeFn,
    factory: StreamingFactory,
    renderer: Arc<Mutex<Option<Arc<Mutex<dyn VideoFrameRenderer>>>>>,
    ticker_running: Arc<AtomicBool>,
    weak_ref: Mutex<Option<std::sync::Weak<Mutex<RustPlayer>>>>,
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
                buffer: Arc::new(AppendingBuffer::new()),
                media: None,
                decode_thread_running: false,
                info_sent: false,
                prerolled: false,
                eos_decoded: false,
                playback_started: false,
                state: PlaybackState::Stopped,
                want_playing: false,
                volume: 1.0,
                muted: false,
                playback_rate: 1.0,
                pending_seek: None,
                stream: None,
                mse_source: None,
                live_video: None,
                live_audio: None,
                live_gen: 0,
            })),
            playback: Arc::new(Mutex::new(Playback {
                samples: Vec::new(),
                rate: 0,
                channels: 1,
                pos_frames: 0.0,
                wall_pos: 0.0,
                playing: false,
                volume: 1.0,
                muted: false,
                rate_factor: 1.0,
                delivered_frames: 0,
            })),
            factory: prefix_factory(decode.clone()),
            decode,
            renderer: Arc::new(Mutex::new(video_renderer)),
            ticker_running: Arc::new(AtomicBool::new(false)),
            weak_ref: Mutex::new(None),
        }));
        {
            let locked = player.lock().unwrap();
            *locked.weak_ref.lock().unwrap() = Some(Arc::downgrade(&player));
        }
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
        // Build (or rebuild) the cpal stream from the decoded media. For
        // live-audio-only players, set up an empty queue the feeder
        // thread fills.
        let live_only = {
            let inner = self.inner.lock().unwrap();
            inner.media.is_none() && inner.live_audio.is_some()
        };
        let (samples, rate, channels) = if live_only {
            let settings = self
                .inner
                .lock()
                .unwrap()
                .live_audio
                .as_ref()
                .map(|s| s.lock().unwrap().capture_settings())
                .unwrap_or_default();
            (
                Vec::new(),
                settings.sample_rate,
                settings.channel_count.max(1) as u8,
            )
        } else {
            let inner = self.inner.lock().unwrap();
            match &inner.media {
                Some(media) => match &media.audio {
                    Some((s, r, c)) => (s.clone(), *r, *c),
                    None => (Vec::new(), 0, 1),
                },
                None => return,
            }
        };
        let pending_seek = self.inner.lock().unwrap().pending_seek.take();
        {
            let mut pb = self.playback.lock().unwrap();
            if !live_only {
                pb.samples = samples;
            }
            pb.rate = rate;
            pb.channels = channels.max(1);
            pb.playing = true;
            if let Some(seek) = pending_seek {
                pb.pos_frames = seek * rate as f64;
                pb.wall_pos = seek;
                self.notify(PlayerEvent::SeekDone(seek));
            }
        }
        self.inner.lock().unwrap().playback_started = true;
        // The ticker advances the wall clock for video-only streams. An
        // unavailable audio output must not prevent silent playback.
        if rate == 0 {
            self.spawn_ticker();
            return;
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
                            // Underrun: stay silent without advancing so
                            // playback resumes at the same position once
                            // the decode/feeder thread supplies samples.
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
                if !running.load(Ordering::SeqCst) {
                    break;
                }
                let (pos_sec, duration, eos, is_live) = {
                    let mut pb = playback.lock().unwrap();
                    let rate = pb.rate.max(1) as f64;
                    let has_audio = pb.rate > 0 && !pb.samples.is_empty();
                    if pb.playing && !has_audio {
                        pb.wall_pos += 0.05 * pb.rate_factor.max(0.0);
                    }
                    let pos = if has_audio {
                        pb.pos_frames / rate
                    } else {
                        pb.wall_pos
                    };
                    drop(pb);
                    let inner_g = inner.lock().unwrap();
                    let dur = inner_g.media.as_ref().map_or(0.0, |m| m.duration);
                    (
                        pos,
                        dur,
                        inner_g.eos_decoded,
                        inner_g.live_video.is_some() || inner_g.live_audio.is_some(),
                    )
                };
                // Never hold the player state across a decoder or renderer call.
                let track = inner
                    .lock()
                    .unwrap()
                    .media
                    .as_ref()
                    .and_then(|m| m.video.clone());
                if let Some(track) = track &&
                    pos_sec >= track.offset
                {
                    let result = track
                        .reader
                        .lock()
                        .unwrap()
                        .frame_at(pos_sec - track.offset);
                    match result {
                        Ok(Some(frame)) => present_frame(&renderer, &observer, frame),
                        Ok(None) => {},
                        Err(error) => {
                            let _ = observer.lock().unwrap().send(PlayerEvent::Error(error));
                            break;
                        },
                    }
                }
                // Deliver due video frames, one at a time without
                // holding locks across the render call.
                loop {
                    let next_idx = playback.lock().unwrap().delivered_frames;
                    let frame = {
                        let inner_g = inner.lock().unwrap();
                        inner_g
                            .media
                            .as_ref()
                            .and_then(|media| media.frames.get(next_idx))
                            .filter(|(pts, _)| *pts <= pos_sec)
                            .map(|(_, frame)| frame.clone())
                    };
                    let Some(frame) = frame else {
                        break;
                    };
                    present_frame(&renderer, &observer, frame);
                    let mut pb = playback.lock().unwrap();
                    if pb.delivered_frames <= next_idx {
                        pb.delivered_frames = next_idx + 1;
                    }
                }
                let done = eos && !is_live && duration > 0.0 && pos_sec >= duration;
                if done {
                    playback.lock().unwrap().playing = false;
                    {
                        let mut inner_g = inner.lock().unwrap();
                        inner_g.want_playing = false;
                        inner_g.state = PlaybackState::Stopped;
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
                }
                if !playback.lock().unwrap().playing && !inner.lock().unwrap().want_playing {
                    break;
                }
            }
            running.store(false, Ordering::SeqCst);
        });
    }

    fn fire_metadata(&self) {
        let (metadata, duration) = {
            let inner = self.inner.lock().unwrap();
            let media = inner.media.as_ref();
            let duration = media.map_or(0.0, |m| m.duration);
            let metadata = Metadata {
                duration: if duration > 0.0 {
                    Some(Duration::from_secs_f64(duration))
                } else {
                    None
                },
                width: media.map_or(0, |m| m.width),
                height: media.map_or(0, |m| m.height),
                format: media.map_or_else(String::new, |m| m.format.clone()),
                is_seekable: duration > 0.0,
                video_tracks: if media.is_some_and(|m| m.width > 0) {
                    vec!["video".to_string()]
                } else {
                    Vec::new()
                },
                audio_tracks: if media.is_some_and(|m| m.audio.is_some()) {
                    vec!["audio".to_string()]
                } else {
                    Vec::new()
                },
                is_live: false,
                title: None,
            };
            (metadata, duration)
        };
        self.notify(PlayerEvent::MetadataUpdated(metadata));
        self.notify(PlayerEvent::DurationChanged(if duration > 0.0 {
            Some(Duration::from_secs_f64(duration))
        } else {
            None
        }));
    }

    /// Apply decoded chunks to the accumulated media (and, for MSE, to
    /// the owning source buffer's reported duration).
    fn apply_chunks(
        &self,
        chunks: Vec<DecodedChunk>,
        timestamp_offset: f64,
        buffer_state: Option<Arc<Mutex<crate::mse::SourceBufferState>>>,
    ) {
        if chunks.is_empty() {
            return;
        }
        let mut fire_info = false;
        let mut ready = None;
        let mut buffer_duration = 0.0f64;
        {
            let mut inner = self.inner.lock().unwrap();
            let mut info_sent = inner.info_sent;
            let playback_started = inner.playback_started;
            let media = inner.media.get_or_insert_with(|| DecodedMedia {
                audio: None,
                frames: Vec::new(),
                video: None,
                duration: 0.0,
                width: 0,
                height: 0,
                format: String::new(),
                eos: false,
            });
            for chunk in chunks {
                match chunk {
                    DecodedChunk::Info {
                        duration,
                        width,
                        height,
                        format,
                    } => {
                        if width > 0 {
                            media.width = width;
                            media.height = height;
                        }
                        if !format.is_empty() && media.format.is_empty() {
                            media.format = format;
                        }
                        if duration > media.duration {
                            media.duration = duration;
                        }
                        buffer_duration = buffer_duration.max(duration);
                        if !info_sent {
                            info_sent = true;
                            fire_info = true;
                        }
                    },
                    DecodedChunk::Audio {
                        samples,
                        rate,
                        channels,
                    } => {
                        let append_to_pb = playback_started;
                        match &mut media.audio {
                            Some((existing, erate, ech)) if *erate == rate && *ech == channels => {
                                existing.extend_from_slice(&samples);
                            },
                            Some(_) => continue,
                            None => {
                                media.audio = Some((samples.clone(), rate, channels));
                            },
                        }
                        let dur = media.audio.as_ref().map_or(0.0, |(s, r, c)| {
                            if *r > 0 {
                                s.len() as f64 / *c as f64 / *r as f64
                            } else {
                                0.0
                            }
                        });
                        if dur > media.duration {
                            media.duration = dur;
                        }
                        buffer_duration = buffer_duration.max(dur);
                        if append_to_pb {
                            let mut pb = self.playback.lock().unwrap();
                            if pb.rate == rate && pb.channels == channels {
                                pb.samples.extend_from_slice(&samples);
                            }
                        }
                    },
                    DecodedChunk::VideoTrack {
                        mut track,
                        duration,
                        width,
                        height,
                    } => {
                        track.offset = timestamp_offset;
                        media.video = Some(track);
                        media.width = width;
                        media.height = height;
                        media.duration = media.duration.max(timestamp_offset + duration);
                        buffer_duration = buffer_duration.max(media.duration);
                    },
                    DecodedChunk::Video { pts, frame } => {
                        let pts = pts + timestamp_offset;
                        if media.width == 0 {
                            media.width = frame.width;
                            media.height = frame.height;
                        }
                        if pts > media.duration {
                            media.duration = pts;
                        }
                        buffer_duration = buffer_duration.max(pts);
                        media.frames.push((pts, frame));
                    },
                }
            }
            let has_data = if media.width > 0 {
                media.video.is_some() || !media.frames.is_empty()
            } else {
                media
                    .audio
                    .as_ref()
                    .is_some_and(|(samples, _, _)| !samples.is_empty())
            };
            if info_sent {
                inner.info_sent = true;
                if has_data && !inner.prerolled {
                    inner.prerolled = true;
                    inner.state = if inner.want_playing {
                        PlaybackState::Playing
                    } else {
                        PlaybackState::Paused
                    };
                    ready = Some(inner.state.clone());
                }
            }
        }
        if let Some(state) = &buffer_state &&
            buffer_duration > 0.0
        {
            let mut st = state.lock().unwrap();
            if buffer_duration > st.duration {
                st.duration = buffer_duration;
            }
        }
        if fire_info {
            self.fire_metadata();
        }
        if ready.is_some() {
            let track = self
                .inner
                .lock()
                .unwrap()
                .media
                .as_ref()
                .and_then(|m| m.video.clone());
            if let Some(track) = track &&
                track.offset <= 0.0
            {
                let result = track.reader.lock().unwrap().frame_at(-track.offset);
                match result {
                    Ok(Some(frame)) => present_frame(&self.renderer, &self.observer, frame),
                    Ok(None) => {},
                    Err(error) => self.notify(PlayerEvent::Error(error)),
                }
            }
        }
        // A state signal after metadata tells the element the first sample
        // is available, even if play() was requested before decoding began.
        if let Some(state) = ready {
            self.notify(PlayerEvent::StateChanged(state));
        }
    }

    /// Ensure the decode thread is running. It polls the plain appending
    /// buffer (or every MSE source buffer) and applies chunks as they
    /// arrive until end-of-stream is fully decoded.
    fn ensure_decode_thread(&self) {
        {
            let mut inner = self.inner.lock().unwrap();
            if inner.decode_thread_running {
                return;
            }
            inner.decode_thread_running = true;
        }
        let Some(weak) = self.weak_ref.lock().unwrap().clone() else {
            self.inner.lock().unwrap().decode_thread_running = false;
            return;
        };
        thread::spawn(move || {
            let factory = {
                let Some(player) = weak.upgrade() else { return };
                player.lock().unwrap().factory.clone()
            };
            let mut plain_decoder: Option<Box<dyn StreamingDecoder>> = None;
            let mut mse_decoders: std::collections::HashMap<usize, Box<dyn StreamingDecoder>> =
                std::collections::HashMap::new();
            let mut mse_done: std::collections::HashSet<usize> = std::collections::HashSet::new();
            loop {
                let Some(player_arc) = weak.upgrade() else {
                    break;
                };
                let player = player_arc.lock().unwrap();
                let (mse_source, buffer) = {
                    let inner = player.inner.lock().unwrap();
                    (inner.mse_source.clone(), inner.buffer.clone())
                };
                // Script can be appending or pausing this player while the
                // backend is reading the previous prefix.
                drop(player);
                let mut all_done = true;
                let mut had_error: Option<String> = None;
                if let Some(source) = &mse_source {
                    let count = source.buffer_count();
                    for idx in 0..count {
                        if mse_done.contains(&idx) {
                            continue;
                        }
                        let Some(state) = source.buffer_state(idx) else {
                            continue;
                        };
                        let decoder = mse_decoders.entry(idx).or_insert_with(|| factory());
                        let (offset, appending) = {
                            let st = state.lock().unwrap();
                            (st.timestamp_offset, st.buffer.clone())
                        };
                        let mut chunks = Vec::new();
                        match decoder.poll(&appending, &mut chunks) {
                            Ok(PollStatus::Done) => {
                                mse_done.insert(idx);
                            },
                            Ok(PollStatus::Working) => {
                                all_done = false;
                            },
                            Err(e) => {
                                had_error = Some(e);
                                mse_done.insert(idx);
                            },
                        }
                        if !chunks.is_empty() {
                            player_arc
                                .lock()
                                .unwrap()
                                .apply_chunks(chunks, offset, Some(state));
                        }
                    }
                    if !source.is_ended() {
                        all_done = false;
                    }
                    if count == 0 {
                        all_done = false;
                    }
                } else {
                    let decoder = plain_decoder.get_or_insert_with(|| factory());
                    let mut chunks = Vec::new();
                    match decoder.poll(&buffer, &mut chunks) {
                        Ok(PollStatus::Done) => {},
                        Ok(PollStatus::Working) => {
                            all_done = false;
                        },
                        Err(e) => {
                            had_error = Some(e);
                            all_done = true;
                        },
                    }
                    if !chunks.is_empty() {
                        player_arc.lock().unwrap().apply_chunks(chunks, 0.0, None);
                    }
                }
                // Start playback once media is available and wanted.
                {
                    let Some(player_arc) = weak.upgrade() else {
                        break;
                    };
                    let player = player_arc.lock().unwrap();
                    let (want, started, has_media, has_live) = {
                        let inner = player.inner.lock().unwrap();
                        (
                            inner.want_playing,
                            inner.playback_started,
                            inner.media.is_some(),
                            inner.live_audio.is_some(),
                        )
                    };
                    if want && !started && (has_media || has_live) {
                        player.start_playback();
                    }
                }
                if let Some(e) = had_error {
                    let Some(player_arc) = weak.upgrade() else {
                        break;
                    };
                    let player = player_arc.lock().unwrap();
                    player.notify(PlayerEvent::Error(e));
                }
                if all_done {
                    let Some(player_arc) = weak.upgrade() else {
                        break;
                    };
                    let player = player_arc.lock().unwrap();
                    let mut inner = player.inner.lock().unwrap();
                    inner.eos_decoded = true;
                    inner.decode_thread_running = false;
                    if let Some(media) = &mut inner.media {
                        media.eos = true;
                    }
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
        });
    }

    fn pause_stream(&self) {
        if let Some(stream) = &self.inner.lock().unwrap().stream {
            let _ = stream.pause();
        }
        self.playback.lock().unwrap().playing = false;
    }
}

impl Drop for RustPlayer {
    fn drop(&mut self) {
        self.ticker_running.store(false, Ordering::SeqCst);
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
        self.ensure_decode_thread();
        {
            let inner = self.inner.lock().unwrap();
            if inner.media.is_some() || inner.live_audio.is_some() {
                drop(inner);
                self.start_playback();
            }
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
        let inner = self.inner.lock().unwrap();
        inner.media.is_some() ||
            inner.live_video.is_some() ||
            inner.live_audio.is_some() ||
            inner.buffer.len() > 0
    }

    fn stop(&self) -> Result<(), PlayerError> {
        self.inner.lock().unwrap().want_playing = false;
        self.pause_stream();
        self.playback.lock().unwrap().pos_frames = 0.0;
        self.playback.lock().unwrap().wall_pos = 0.0;
        self.playback.lock().unwrap().delivered_frames = 0;
        self.set_state(PlaybackState::Stopped);
        Ok(())
    }

    fn seek(&self, time: f64) -> Result<(), PlayerError> {
        let (rate, frame_idx) = {
            let inner = self.inner.lock().unwrap();
            if inner.live_video.is_some() || inner.live_audio.is_some() {
                return Ok(());
            }
            match &inner.media {
                None => {
                    drop(inner);
                    self.inner.lock().unwrap().pending_seek = Some(time);
                    return Ok(());
                },
                Some(media) => {
                    let rate = media
                        .audio
                        .as_ref()
                        .map(|(_, r, _)| *r as f64)
                        .unwrap_or(0.0);
                    let idx = media
                        .frames
                        .iter()
                        .position(|(pts, _)| *pts >= time)
                        .unwrap_or(media.frames.len());
                    (rate, idx)
                },
            }
        };
        let mut pb = self.playback.lock().unwrap();
        pb.pos_frames = (time * rate).max(0.0);
        pb.wall_pos = time.max(0.0);
        pb.delivered_frames = frame_idx;
        drop(pb);
        self.notify(PlayerEvent::SeekDone(time));
        Ok(())
    }

    fn seekable(&self) -> Vec<Range<f64>> {
        let inner = self.inner.lock().unwrap();
        if inner.live_video.is_some() || inner.live_audio.is_some() {
            return Vec::new();
        }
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
        // The element sets seekability once response headers arrive, including
        // for streams with unknown length. Its byte queue is locked until the
        // backend asks for data. Requesting it in new() can precede the fetch.
        self.notify(PlayerEvent::NeedData);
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
        self.inner.lock().unwrap().buffer.push(&data);
        self.ensure_decode_thread();
        Ok(())
    }

    fn end_of_stream(&self) -> Result<(), PlayerError> {
        self.inner.lock().unwrap().buffer.set_eos();
        self.ensure_decode_thread();
        Ok(())
    }

    fn set_media_source(
        &self,
        source: &dyn servo_media_player::mse::MediaSource,
    ) -> Result<(), PlayerError> {
        let Some(source) = source
            .as_any()
            .downcast_ref::<crate::mse::RustMediaSource>()
        else {
            return Err(PlayerError::SetStreamFailed);
        };
        self.inner.lock().unwrap().mse_source = Some(source.clone());
        let weak_self = self.weak_ref.lock().unwrap().clone();
        source.set_on_append(Box::new(move || {
            if let Some(player) = weak_self.as_ref().and_then(|weak| weak.upgrade()) {
                player.lock().unwrap().ensure_decode_thread();
            }
        }));
        self.ensure_decode_thread();
        Ok(())
    }

    fn buffered(&self) -> Vec<Range<f64>> {
        let mse_source = self.inner.lock().unwrap().mse_source.clone();
        if let Some(source) = mse_source {
            let mut end = 0.0f64;
            for state in source.buffer_states() {
                let d = state.lock().unwrap().duration;
                if d > end {
                    end = d;
                }
            }
            return if end > 0.0 {
                vec![0.0..end]
            } else {
                Vec::new()
            };
        }
        self.seekable()
    }

    fn set_stream(
        &self,
        stream: &servo_media_streams::registry::MediaStreamId,
        _only_stream: bool,
    ) -> Result<(), PlayerError> {
        let registered = servo_media_streams::registry::get_stream(stream)
            .ok_or(PlayerError::SetStreamFailed)?;
        let ty = registered.lock().unwrap().ty();
        let (generation, inner_clone, playback_clone, renderer_clone, observer_clone) = {
            let mut inner = self.inner.lock().unwrap();
            inner.live_gen += 1;
            let generation = inner.live_gen;
            match ty {
                MediaStreamType::Video => inner.live_video = Some(registered.clone()),
                MediaStreamType::Audio => inner.live_audio = Some(registered.clone()),
            }
            (
                generation,
                self.inner.clone(),
                self.playback.clone(),
                self.renderer.clone(),
                self.observer.clone(),
            )
        };
        match ty {
            MediaStreamType::Video => {
                let weak = self.weak_ref.lock().unwrap().clone();
                thread::spawn(move || {
                    let mut last_seq = 0u64;
                    let mut meta_sent = false;
                    loop {
                        thread::sleep(Duration::from_millis(10));
                        {
                            let inner = inner_clone.lock().unwrap();
                            if inner.live_gen != generation || !inner.want_playing {
                                if inner.live_gen != generation {
                                    break;
                                }
                                continue;
                            }
                        }
                        let frame = registered.lock().unwrap().latest_video_frame();
                        let Some(frame) = frame else { continue };
                        if frame.sequence == last_seq {
                            continue;
                        }
                        last_seq = frame.sequence;
                        // RGBA -> BGRA for the DOM renderer.
                        let mut bgra = frame.rgba.to_vec();
                        for px in bgra.chunks_exact_mut(4) {
                            px.swap(0, 2);
                        }
                        if !meta_sent {
                            meta_sent = true;
                            let metadata = Metadata {
                                duration: None,
                                width: frame.width,
                                height: frame.height,
                                format: String::new(),
                                is_seekable: false,
                                video_tracks: vec!["video".to_string()],
                                audio_tracks: Vec::new(),
                                is_live: true,
                                title: None,
                            };
                            let _ = observer_clone
                                .lock()
                                .unwrap()
                                .send(PlayerEvent::MetadataUpdated(metadata));
                            let _ = observer_clone
                                .lock()
                                .unwrap()
                                .send(PlayerEvent::DurationChanged(None));
                        }
                        if let Some(renderer) = renderer_clone.lock().unwrap().as_ref() &&
                            let Some(vf) = VideoFrame::new(
                                frame.width as i32,
                                frame.height as i32,
                                Arc::new(RawBuffer {
                                    data: Arc::new(bgra),
                                }),
                            )
                        {
                            renderer.lock().unwrap().render(vf);
                            let _ = observer_clone
                                .lock()
                                .unwrap()
                                .send(PlayerEvent::VideoFrameUpdated);
                        }
                        let _ = &weak;
                    }
                });
            },
            MediaStreamType::Audio => {
                thread::spawn(move || {
                    loop {
                        thread::sleep(Duration::from_millis(10));
                        let (rate, channels) = {
                            let st = registered.lock().unwrap();
                            let s = st.capture_settings();
                            (s.sample_rate, s.channel_count.max(1))
                        };
                        {
                            let inner = inner_clone.lock().unwrap();
                            if inner.live_gen != generation {
                                break;
                            }
                            if !inner.want_playing {
                                continue;
                            }
                        }
                        if rate == 0 {
                            continue;
                        }
                        // Backpressure: don't queue more than ~5 s ahead.
                        {
                            let pb = playback_clone.lock().unwrap();
                            let total = pb.samples.len() as f64 / pb.channels.max(1) as f64;
                            let pos = if pb.rate > 0 {
                                pb.pos_frames / pb.rate as f64
                            } else {
                                0.0
                            };
                            if total - pos > 5.0 {
                                continue;
                            }
                        }
                        let Some(samples) =
                            registered.lock().unwrap().pull_live_audio(480, rate as f32)
                        else {
                            continue;
                        };
                        if samples.is_empty() {
                            continue;
                        }
                        let mut pb = playback_clone.lock().unwrap();
                        if pb.rate == 0 {
                            pb.rate = rate;
                            pb.channels = channels as u8;
                        }
                        if pb.rate == rate {
                            pb.samples.extend_from_slice(&samples);
                        }
                    }
                });
            },
        }
        Ok(())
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

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use servo_media_player::PlayerEvent;
    use servo_media_player::context::{GlApi, GlContext, NativeDisplay, PlayerGLContext};
    use servo_media_player::mse::MediaSource;

    use super::*;

    struct RecordingRenderer {
        frames: Arc<Mutex<Vec<(i32, i32, Vec<u8>)>>>,
    }
    impl servo_media_player::video::VideoFrameRenderer for RecordingRenderer {
        fn render(&mut self, frame: servo_media_player::video::VideoFrame) {
            self.frames.lock().unwrap().push((
                frame.get_width(),
                frame.get_height(),
                frame.get_data().to_vec(),
            ));
        }
    }

    fn stub_callback(
        events: Arc<Mutex<Vec<PlayerEvent>>>,
    ) -> servo_base::generic_channel::GenericCallback<PlayerEvent> {
        servo_base::generic_channel::GenericCallback::new(move |res| {
            if let Ok(event) = res {
                events.lock().unwrap().push(event);
            }
        })
        .unwrap()
    }

    #[test]
    fn video_only_advances_without_an_audio_device() {
        let frames = Arc::new(Mutex::new(Vec::new()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let player = RustPlayer::new(
            ClientContextId::build(2, 2),
            stub_callback(events.clone()),
            Some(Arc::new(Mutex::new(RecordingRenderer {
                frames: frames.clone(),
            }))),
            None,
            Box::new(StubGl),
            Arc::new(crate::decode::decode_rust),
        );
        let player = player.lock().unwrap();
        player.apply_chunks(
            vec![DecodedChunk::Video {
                pts: 0.1,
                frame: crate::video::DecodedFrame {
                    width: 2,
                    height: 2,
                    rgba: [255, 110, 0, 255].repeat(4),
                },
            }],
            0.0,
            None,
        );
        player.start_playback();
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while !events
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, PlayerEvent::VideoFrameUpdated))
        {
            assert!(
                std::time::Instant::now() < deadline,
                "no video frame rendered"
            );
            thread::sleep(Duration::from_millis(10));
        }
        assert!(player.inner.lock().unwrap().stream.is_none());
        assert_eq!(
            frames.lock().unwrap()[0],
            (2, 2, [0, 110, 255, 255].repeat(4))
        );
    }

    #[test]
    fn requests_input_and_releases_the_player() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let player = RustPlayer::new(
            ClientContextId::build(2, 2),
            stub_callback(events.clone()),
            None,
            None,
            Box::new(StubGl),
            Arc::new(crate::decode::decode_rust),
        );
        let weak = Arc::downgrade(&player);
        player.lock().unwrap().set_seekable(false).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while !events
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, PlayerEvent::NeedData))
        {
            assert!(
                std::time::Instant::now() < deadline,
                "player never requested input"
            );
            thread::sleep(Duration::from_millis(10));
        }
        drop(player);
        assert!(weak.upgrade().is_none(), "player retained its own buffers");
    }

    #[test]
    fn chunked_push_data_streams_before_eos() {
        let events: Arc<Mutex<Vec<PlayerEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let player = RustPlayer::new(
            ClientContextId::build(2, 1),
            stub_callback(events.clone()),
            None,
            None,
            Box::new(StubGl),
            Arc::new(crate::decode::decode_rust),
        );
        let data = include_bytes!("../tests/fixtures/sine.wav");
        {
            let player = player.lock().unwrap();
            // Push only the first fifth; metadata should arrive from the
            // streaming decode thread before end_of_stream.
            player
                .push_data(data[..data.len() / 5].to_vec())
                .expect("push_data");
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut saw = false;
        while std::time::Instant::now() < deadline {
            if events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, PlayerEvent::MetadataUpdated(_)))
            {
                saw = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(saw, "expected MetadataUpdated before EOS from chunked push");
        {
            let player = player.lock().unwrap();
            player
                .push_data(data[data.len() / 5..].to_vec())
                .expect("push rest");
            player.end_of_stream().expect("eos");
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            if player.lock().unwrap().inner.lock().unwrap().eos_decoded {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            player.lock().unwrap().inner.lock().unwrap().eos_decoded,
            "expected decode to finish at EOS"
        );
    }

    #[test]
    fn live_video_stream_delivers_bgra_frames() {
        let events: Arc<Mutex<Vec<PlayerEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let frames: Arc<Mutex<Vec<(i32, i32, Vec<u8>)>>> = Arc::new(Mutex::new(Vec::new()));
        let renderer: Arc<Mutex<dyn servo_media_player::video::VideoFrameRenderer>> =
            Arc::new(Mutex::new(RecordingRenderer {
                frames: frames.clone(),
            }));
        let player = RustPlayer::new(
            ClientContextId::build(3, 1),
            stub_callback(events.clone()),
            Some(renderer),
            None,
            Box::new(StubGl),
            Arc::new(crate::decode::decode_rust),
        );
        let (stream_id, source) = crate::capture::create_video_frame_source();
        {
            let player = player.lock().unwrap();
            player.set_stream(&stream_id, true).expect("set_stream");
            player.play().expect("play");
        }
        // One red RGBA pixel expanded to 2x2.
        let rgba: Arc<[u8]> = Arc::from(vec![255u8, 0, 0, 255].repeat(4).as_slice());
        assert!(source.push_frame(2, 2, rgba));
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut ok = false;
        while std::time::Instant::now() < deadline {
            {
                let got = frames.lock().unwrap();
                if let Some((w, h, data)) = got.first() &&
                    *w == 2 &&
                    *h == 2 &&
                    data.len() == 16 &&
                    data[0] == 0 &&
                    data[1] == 0 &&
                    data[2] == 255 &&
                    data[3] == 255
                {
                    ok = true;
                }
            }
            if ok {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(ok, "expected BGRA frame delivered from live video stream");
    }

    struct StubGl;
    impl PlayerGLContext for StubGl {
        fn get_gl_context(&self) -> GlContext {
            GlContext::Unknown
        }
        fn get_native_display(&self) -> NativeDisplay {
            NativeDisplay::Headless
        }
        fn get_gl_api(&self) -> GlApi {
            GlApi::None
        }
    }

    #[test]
    fn mse_append_decodes_and_reports_metadata() {
        let events: Arc<Mutex<Vec<PlayerEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let callback = servo_base::generic_channel::GenericCallback::new(move |res| {
            if let Ok(event) = res {
                sink.lock().unwrap().push(event);
            }
        })
        .unwrap();
        let player = RustPlayer::new(
            ClientContextId::build(1, 1),
            callback,
            None,
            None,
            Box::new(StubGl),
            Arc::new(crate::decode::decode_rust),
        );

        let source = crate::mse::RustMediaSource::new();
        let buffer = source
            .add_source_buffer("video/mp4; codecs=\"av01.0.05M.08,mp4a.40.2\"")
            .expect("add_source_buffer");
        {
            let player = player.lock().unwrap();
            player
                .set_media_source(&source as &dyn servo_media_player::mse::MediaSource)
                .expect("set_media_source");
        }
        let data = include_bytes!("../tests/fixtures/test.mp4");
        buffer.append(data.to_vec()).expect("append");

        // Decode runs on a background thread triggered by append.
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut saw_metadata = false;
        while std::time::Instant::now() < deadline {
            {
                let evts = events.lock().unwrap();
                for e in evts.iter() {
                    if let PlayerEvent::MetadataUpdated(m) = e {
                        assert_eq!(m.width, 64);
                        assert_eq!(m.height, 64);
                        assert!(m.duration.is_some_and(|d| d.as_secs_f64() > 0.0));
                        saw_metadata = true;
                    }
                }
            }
            if saw_metadata {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(saw_metadata, "expected MetadataUpdated event");
        let buffered = buffer.buffered().expect("buffered");
        assert!(
            !buffered.is_empty() && buffered[0].end > 0.0,
            "{buffered:?}"
        );
    }
}
