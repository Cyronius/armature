/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Plays one file. One thread asks the page for data, one thread decodes each track, and one
//! thread keeps the time and shows the pictures.

use std::collections::VecDeque;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use log::{debug, warn};
use servo_media_demux::coded_frame::CodedFrame;
use servo_media_demux::decoder_error::DecoderErrorCategory;
use servo_media_demux::demuxer::{
    Demuxer, DemuxerSeekOptions, DemuxerTrackControl, DemuxerTrackReader,
};
use servo_media_demux::demuxer_registry::create_demuxer;
use servo_media_demux::media_stream::MediaStream;
use servo_media_demux::time::Duration as MediaTime;
use servo_media_demux::track::Track;
use servo_media_demux::track_type::TrackType;

use crate::decoder::{Picture, Planes, SoundDecoder, TrackFormat, VideoDecoder, is_supported};
use crate::lock;
use crate::sound::{Converter, Mixer, Output, OutputFormat, Target};
use crate::stream::{PushResult, SharedStream, WindowedStream, Work};

/// Each 1080p picture takes 3 MB.
const PICTURES_AHEAD: usize = 3;
const SOUND_SECONDS_AHEAD: f64 = 0.5;
const SOUND_SECONDS_TO_START: f64 = 0.1;
/// A paused player gives back its decoders and the sound device after this time.
const SLEEP_AFTER: Duration = Duration::from_secs(10);
const POSITION_INTERVAL: Duration = Duration::from_millis(40);
const MAX_ERRORS_IN_A_ROW: u32 = 30;
/// When the sound and the pictures end this close to the stated duration, the duration is right.
const DURATION_TOLERANCE: f64 = 0.5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Description {
    pub duration: Option<Duration>,
    pub width: u32,
    pub height: u32,
    pub video_tracks: Vec<String>,
    pub audio_tracks: Vec<String>,
}

pub enum Event {
    Described(Description),
    DurationChanged(Option<Duration>),
    /// The player is ready, and it plays or waits.
    PlayingChanged(bool),
    Picture(Planes),
    Position(f64),
    SeekDone(f64),
    Ended,
    Failed(String),
}

/// The page side of the player.
pub trait Host: Send + Sync + 'static {
    fn send(&self, event: Event);
    /// Asks for the data from `position`. Calls `started` before the first new data comes.
    fn request(&self, position: u64, started: &mut dyn FnMut(bool));
}

#[derive(Default)]
struct Feed {
    tracks: Vec<Track>,
    /// The track that plays.
    selected: Option<usize>,
    has_ended: bool,
    control: Option<Arc<dyn DemuxerTrackControl>>,
}

impl Feed {
    fn is_active(&self) -> bool {
        self.selected.is_some()
    }
}

#[derive(Default)]
struct State {
    is_closing: bool,
    is_playing: bool,
    has_started: bool,
    speed: f64,
    wanted_position: Option<f64>,
    /// Each seek gets a new number, and the decoder threads throw away older work.
    generation: u64,
    target: MediaTime,
    /// The decoders are closed until the player plays or seeks again.
    is_asleep: bool,
    must_restart: bool,
    video: Feed,
    sound: Feed,
    pictures: VecDeque<Picture>,
    failure: Option<String>,
    duration: Option<f64>,
    demuxer: Option<Arc<dyn Demuxer>>,
    volume: f32,
    is_muted: bool,
}

struct Shared {
    host: Box<dyn Host>,
    stream: Arc<WindowedStream>,
    state: Mutex<State>,
    wake: Condvar,
    mixer: Arc<Mixer>,
    target: Target,
}

pub struct Player {
    shared: Arc<Shared>,
}

impl Player {
    pub fn new(host: Box<dyn Host>, target: Target) -> Self {
        Self {
            shared: Arc::new(Shared {
                host,
                stream: WindowedStream::new(),
                state: Mutex::new(State {
                    speed: 1.0,
                    volume: 1.0,
                    ..Default::default()
                }),
                wake: Condvar::new(),
                mixer: Mixer::new(OutputFormat::default()),
                target,
            }),
        }
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut lock(&self.shared.state));
        self.shared.wake.notify_all();
    }

    /// The threads start with the first data, so an element without a file costs nothing.
    fn start_threads(&self) {
        {
            let mut state = lock(&self.shared.state);
            if state.has_started || state.is_closing {
                return;
            }
            state.has_started = true;
        }
        let source = self.shared.clone();
        self.shared
            .spawn("MediaSource", move || source.run_source());
        let clock = self.shared.clone();
        self.shared.spawn("MediaPlayer", move || clock.run());
    }

    pub fn set_size(&self, size: u64) {
        self.shared.stream.set_size(size);
        self.start_threads();
    }

    pub fn set_ranges_supported(&self, are_supported: bool) {
        self.shared.stream.set_ranges_supported(are_supported);
    }

    pub fn push(&self, data: &[u8]) -> PushResult {
        self.start_threads();
        self.shared.stream.push(data)
    }

    pub fn end_of_response(&self) {
        self.start_threads();
        self.shared.stream.end_of_response();
    }

    pub fn set_playing(&self, is_playing: bool) {
        if is_playing {
            self.shared.stream.set_has_played();
        }
        self.update(|state| state.is_playing = is_playing);
    }

    pub fn is_playing(&self) -> bool {
        lock(&self.shared.state).is_playing
    }

    pub fn seek(&self, seconds: f64) {
        self.update(|state| state.wanted_position = Some(seconds));
    }

    pub fn set_speed(&self, speed: f64) {
        self.shared.mixer.set_speed(speed.max(0.0));
        self.update(|state| state.speed = speed.max(0.0));
    }

    pub fn speed(&self) -> f64 {
        lock(&self.shared.state).speed
    }

    pub fn set_volume(&self, volume: f64) {
        self.update(|state| state.volume = volume.clamp(0.0, 1.0) as f32);
        self.apply_volume();
    }

    pub fn volume(&self) -> f64 {
        lock(&self.shared.state).volume.into()
    }

    pub fn set_muted(&self, is_muted: bool) {
        self.update(|state| state.is_muted = is_muted);
        self.apply_volume();
    }

    fn apply_volume(&self) {
        let state = lock(&self.shared.state);
        self.shared
            .mixer
            .set_volume(if state.is_muted { 0.0 } else { state.volume });
    }

    /// Selects a track, or turns the kind off when no track of it is on.
    pub fn select_track(&self, is_video: bool, index: usize, is_enabled: bool) {
        self.update(|state| {
            let feed = if is_video {
                &mut state.video
            } else {
                &mut state.sound
            };
            let selected = if is_enabled {
                Some(index)
            } else if feed.selected == Some(index) {
                None
            } else {
                feed.selected
            };
            if index < feed.tracks.len() && selected != feed.selected {
                feed.selected = selected;
                state.must_restart = true;
            }
        });
    }

    pub fn buffered(&self) -> Vec<Range<f64>> {
        let state = lock(&self.shared.state);
        let Some(demuxer) = state.demuxer.clone() else {
            return vec![];
        };
        let tracks: Vec<u64> = [&state.video, &state.sound]
            .iter()
            .filter_map(|feed| Some(feed.tracks.get(feed.selected?)?.identifier() as u64))
            .collect();
        let duration = state.duration;
        drop(state);
        let scan = demuxer
            .scan_state()
            .combined_scan_state(&|track| tracks.contains(&track));
        if scan.resource_is_complete &&
            let Some(duration) = duration
        {
            return vec![0.0..duration];
        }
        scan.time_ranges
            .iter()
            .map(|range| {
                range.start.to_seconds_f64().max(0.0)..
                    range
                        .end
                        .to_seconds_f64()
                        .min(duration.unwrap_or(f64::INFINITY))
            })
            .filter(|range| range.start < range.end)
            .collect()
    }

    pub fn seekable(&self) -> Vec<Range<f64>> {
        let duration = lock(&self.shared.state).duration;
        duration.map(|duration| 0.0..duration).into_iter().collect()
    }

    /// Stops all work. The threads end soon after this.
    pub fn close(&self) {
        self.update(|state| {
            state.is_closing = true;
            state.abort_reads();
        });
        self.shared.stream.close();
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.close();
    }
}

impl Shared {
    /// A panic in one thread stops only this player.
    fn spawn(self: &Arc<Self>, name: &str, run: impl FnOnce() + Send + 'static) {
        let shared = self.clone();
        spawn(name, move || {
            if catch_unwind(AssertUnwindSafe(run)).is_err() {
                let mut state = lock(&shared.state);
                state.is_closing = true;
                state.abort_reads();
                drop(state);
                shared.wake.notify_all();
                shared.stream.close();
                shared
                    .host
                    .send(Event::Failed("the player has an internal error".into()));
            }
        });
    }
}

fn spawn(name: &str, run: impl FnOnce() + Send + 'static) {
    if let Err(error) = std::thread::Builder::new().name(name.into()).spawn(run) {
        warn!("The thread {name} does not start: {error}");
    }
}

impl State {
    fn abort_reads(&self) {
        for feed in [&self.video, &self.sound] {
            if let Some(control) = &feed.control {
                control.set_blocking_reads_aborted_for_track();
            }
        }
    }

    fn restart_at(&mut self, seconds: f64, mixer: &Mixer, format: OutputFormat) {
        self.generation += 1;
        self.target = MediaTime::from_seconds_f64(seconds);
        self.is_asleep = false;
        self.must_restart = false;
        self.pictures.clear();
        self.video.has_ended = false;
        self.sound.has_ended = false;
        mixer.restart(seconds, format);
        self.abort_reads();
    }

    fn feed(&mut self, kind: TrackType) -> &mut Feed {
        if kind == TrackType::Video {
            &mut self.video
        } else {
            &mut self.sound
        }
    }
}

/// The time without sound. It stands still while the next picture is missing.
struct PictureClock {
    media: f64,
    since: Option<Instant>,
}

impl PictureClock {
    fn now(&self, speed: f64) -> f64 {
        self.media +
            self.since
                .map_or(0.0, |since| since.elapsed().as_secs_f64() * speed)
    }

    fn set(&mut self, media: f64, is_running: bool) {
        self.media = media;
        self.since = is_running.then(Instant::now);
    }
}

#[derive(PartialEq)]
enum Phase {
    /// Waits for the first picture and the first sound after a start or a seek.
    Filling {
        report: Option<f64>,
    },
    Ready,
    AtEnd,
}

impl Shared {
    fn run_source(&self) {
        while let Work::Request(position) = self.stream.wait_for_work() {
            let mut was_answered = false;
            self.host.request(position, &mut |is_ok| {
                was_answered = true;
                self.stream.request_started(position, is_ok);
            });
            if !was_answered {
                self.stream.request_started(position, false);
            }
        }
    }

    fn fail(&self, message: String) {
        let mut state = lock(&self.state);
        if state.is_closing {
            return;
        }
        state.failure.get_or_insert(message);
        drop(state);
        self.wake.notify_all();
    }

    fn open(self: &Arc<Self>) -> Result<(), String> {
        let stream: Arc<dyn MediaStream> = Arc::new(SharedStream(self.stream.clone()));
        let demuxer = create_demuxer(&stream).map_err(|error| error.description().to_owned())?;
        let mut feeds = [Feed::default(), Feed::default()];
        let mut is_unsupported = false;
        for (feed, kind) in feeds.iter_mut().zip([TrackType::Video, TrackType::Audio]) {
            let tracks = demuxer.get_tracks_for_type(kind).unwrap_or_default();
            let count = tracks.len();
            feed.tracks = tracks
                .into_iter()
                .filter(|track| is_supported(track.parsed_codec().codec_id()))
                .collect();
            is_unsupported |= feed.tracks.len() != count;
            let preferred = demuxer.get_preferred_track_for_type(kind).ok().flatten();
            feed.selected = (!feed.tracks.is_empty()).then(|| {
                feed.tracks
                    .iter()
                    .position(|track| {
                        preferred
                            .as_ref()
                            .is_some_and(|preferred| preferred.identifier() == track.identifier())
                    })
                    .unwrap_or(0)
            });
        }
        let [video, sound] = feeds;
        if !video.is_active() && !sound.is_active() {
            return Err(if is_unsupported {
                "this computer has no decoder for the file".into()
            } else {
                "the file has no video and no sound".into()
            });
        }
        let duration = demuxer
            .total_duration()
            .ok()
            .map(|duration| duration.to_seconds_f64())
            .filter(|duration| *duration > 0.0 && *duration < 1e9);
        let name = |track: &Track| format!("{:?}", track.parsed_codec().codec_id());
        let (width, height) = video.selected.map_or((0, 0), |index| {
            let data = video.tracks[index].video_data();
            (data.pixel_width as u32, data.pixel_height as u32)
        });
        let description = Description {
            duration: duration.map(Duration::from_secs_f64),
            width,
            height,
            video_tracks: video.tracks.iter().map(name).collect(),
            audio_tracks: sound.tracks.iter().map(name).collect(),
        };
        let format = self.output_format(sound.is_active());
        {
            let mut state = lock(&self.state);
            state.duration = duration;
            state.video = video;
            state.sound = sound;
            state.demuxer = Some(demuxer.clone());
            let start = demuxer.earliest_possible_position().to_seconds_f64();
            state.restart_at(start, &self.mixer, format);
        }
        self.host.send(Event::Described(description));
        self.host.send(Event::DurationChanged(
            duration.map(Duration::from_secs_f64),
        ));
        for (name, kind) in [
            ("MediaVideo", TrackType::Video),
            ("MediaSound", TrackType::Audio),
        ] {
            if lock(&self.state).feed(kind).tracks.is_empty() {
                continue;
            }
            let (shared, demuxer) = (self.clone(), demuxer.clone());
            self.spawn(name, move || Worker::new(&shared, kind).run(&*demuxer));
        }
        Ok(())
    }

    fn output_format(&self, has_sound: bool) -> OutputFormat {
        if has_sound {
            self.target.format()
        } else {
            OutputFormat::default()
        }
    }

    /// Shows the pictures, keeps the time, and carries out seeks.
    fn run(self: Arc<Self>) {
        if let Err(error) = self.open() {
            if !lock(&self.state).is_closing {
                self.host.send(Event::Failed(error));
            }
            return;
        }
        let mut phase = Phase::Filling { report: None };
        let mut output: Option<Output> = None;
        let mut position = lock(&self.state).target.to_seconds_f64();
        let mut clock = PictureClock {
            media: position,
            since: None,
        };
        let mut was_playing = None;
        let mut picture_end = position;
        let mut last_position_event = Instant::now();
        let mut paused_since = Instant::now();
        let mut is_first = true;
        if position > 0.0 {
            self.host.send(Event::Position(position));
        }
        loop {
            let mut state = lock(&self.state);
            if state.is_closing {
                return;
            }
            if let Some(failure) = state.failure.take() {
                state.is_closing = true;
                state.abort_reads();
                drop(state);
                self.wake.notify_all();
                self.stream.close();
                self.host.send(Event::Failed(failure));
                return;
            }

            let is_playing = state.is_playing;
            let has_failed_output = output.as_ref().is_some_and(Output::has_failed);
            let seek = state.wanted_position.take();
            let must_wake = state.is_asleep && is_playing;
            if seek.is_some() || state.must_restart || must_wake || has_failed_output {
                let limit = state.duration.unwrap_or(f64::MAX);
                let report = seek.map(|seek| seek.clamp(0.0, limit)).or(match phase {
                    Phase::Filling { report } => report,
                    _ => None,
                });
                position = report.unwrap_or(position);
                let has_sound = state.sound.is_active();
                let old_format = self.mixer.format();
                if has_failed_output || output.is_none() {
                    output = None;
                    drop(state);
                    let format = self.output_format(has_sound);
                    state = lock(&self.state);
                    state.restart_at(position, &self.mixer, format);
                } else {
                    state.restart_at(position, &self.mixer, old_format);
                }
                self.mixer.set_playing(false);
                clock.set(position, false);
                picture_end = position;
                phase = Phase::Filling { report };
                self.wake.notify_all();
            }

            if is_first || was_playing != Some(is_playing) {
                paused_since = Instant::now();
            }
            is_first = false;

            if let Phase::Filling { report } = phase {
                let has_picture =
                    !state.video.is_active() || state.video.has_ended || !state.pictures.is_empty();
                let has_sound = !state.sound.is_active() ||
                    state.sound.has_ended ||
                    self.mixer.buffered_seconds() >= SOUND_SECONDS_TO_START;
                if !has_picture || !has_sound {
                    drop(self.wait(state, Duration::from_millis(200)));
                    continue;
                }
                let picture = state.pictures.pop_front();
                drop(state);
                self.wake.notify_all();
                if let Some(picture) = picture {
                    picture_end = end_of(&picture);
                    self.show(picture);
                }
                phase = Phase::Ready;
                was_playing = None;
                if let Some(report) = report {
                    self.host.send(Event::SeekDone(report));
                }
                continue;
            }

            if was_playing != Some(is_playing) {
                was_playing = Some(is_playing);
                let has_sound = state.sound.is_active();
                position = self.time(&mut clock, &state, has_sound).max(position);
                drop(state);
                if is_playing && has_sound && output.is_none() && phase != Phase::AtEnd {
                    output = Some(Output::open(&self.mixer, &self.target));
                }
                let is_running = is_playing && phase != Phase::AtEnd;
                clock.set(position, is_running);
                self.mixer.set_playing(is_running);
                if is_running && let Some(output) = &output {
                    output.set_playing(true);
                }
                self.host.send(Event::PlayingChanged(is_playing));
                continue;
            }

            if !is_playing || phase == Phase::AtEnd {
                if state.is_asleep {
                    drop(self.wait(state, Duration::from_secs(60)));
                    continue;
                }
                let idle = paused_since.elapsed();
                if idle >= SLEEP_AFTER {
                    debug!("The player sleeps");
                    state.is_asleep = true;
                    state.pictures.clear();
                    state.abort_reads();
                    drop(state);
                    self.wake.notify_all();
                    self.mixer.restart(position, self.mixer.format());
                    output = None;
                    continue;
                }
                if idle >= Duration::from_millis(100) &&
                    let Some(output) = &output
                {
                    output.set_playing(false);
                }
                let wait = if idle < Duration::from_millis(100) {
                    Duration::from_millis(110)
                } else {
                    SLEEP_AFTER - idle
                };
                drop(self.wait(state, wait));
                continue;
            }

            let has_sound = state.sound.is_active();
            let now = self.time(&mut clock, &state, has_sound);
            let mut due = None;
            while state
                .pictures
                .front()
                .is_some_and(|picture| picture.time.to_seconds_f64() <= now + 0.002)
            {
                due = state.pictures.pop_front();
            }
            let speed = state.speed;
            let next_picture = state
                .pictures
                .front()
                .map(|picture| (picture.time.to_seconds_f64() - now) / speed.max(0.01));
            let video_is_done =
                !state.video.is_active() || (state.video.has_ended && state.pictures.is_empty());
            let sound_end = has_sound.then(|| self.mixer.finished());
            let duration = state.duration;
            // Without a next picture the time of a video without sound must wait.
            let is_starved = !video_is_done && state.pictures.is_empty() && due.is_none();
            drop(state);

            if due.is_some() {
                self.wake.notify_all();
            }
            if let Some(picture) = due {
                picture_end = end_of(&picture);
                self.show(picture);
            }
            if sound_end.is_none_or(|end| end.is_some()) && is_starved && now >= picture_end {
                clock.set(picture_end.max(position), true);
            }
            position = now.max(position);
            let sound_is_done = sound_end.is_none_or(|end| end.is_some());
            if video_is_done && sound_is_done && now >= picture_end - 0.001 {
                let end = sound_end.flatten().unwrap_or(0.0).max(picture_end);
                phase = Phase::AtEnd;
                paused_since = Instant::now();
                position = match duration {
                    Some(duration) if (duration - end).abs() < DURATION_TOLERANCE => duration,
                    _ => {
                        lock(&self.state).duration = Some(end);
                        let duration = Duration::try_from_secs_f64(end).unwrap_or_default();
                        self.host.send(Event::DurationChanged(Some(duration)));
                        end
                    },
                };
                self.mixer.set_playing(false);
                clock.set(position, false);
                self.host.send(Event::Position(position));
                self.host.send(Event::Ended);
                continue;
            }
            if last_position_event.elapsed() >= POSITION_INTERVAL {
                last_position_event = Instant::now();
                self.host
                    .send(Event::Position(position.min(duration.unwrap_or(f64::MAX))));
            }
            let wait = Duration::try_from_secs_f64(next_picture.unwrap_or(1.0).max(0.0))
                .unwrap_or_default()
                .min(POSITION_INTERVAL);
            let state = lock(&self.state);
            if state.is_closing || state.wanted_position.is_some() || state.is_playing != is_playing
            {
                continue;
            }
            drop(self.wait(state, wait));
        }
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>, wait: Duration) -> MutexGuard<'a, State> {
        match self.wake.wait_timeout(state, wait) {
            Ok((state, _)) => state,
            Err(error) => error.into_inner().0,
        }
    }

    /// The media time now. The sound gives it, until the sound ends before the pictures.
    fn time(&self, clock: &mut PictureClock, state: &State, has_sound: bool) -> f64 {
        if !has_sound {
            return clock.now(state.speed);
        }
        let Some(end) = self.mixer.finished() else {
            let now = self.mixer.position();
            clock.set(now, clock.since.is_some());
            return now;
        };
        if clock.media < end {
            clock.set(end, clock.since.is_some());
        }
        clock.now(state.speed)
    }

    fn show(&self, picture: Picture) {
        self.host.send(Event::Picture(picture.planes));
    }
}

fn end_of(picture: &Picture) -> f64 {
    (picture.time + picture.duration).to_seconds_f64()
}

enum Decoder {
    Video(VideoDecoder),
    Sound(Box<SoundDecoder>),
}

struct Source {
    track: usize,
    reader: Box<dyn DemuxerTrackReader>,
    decoder: Decoder,
}

/// Reads and decodes one track.
struct Worker<'a> {
    shared: &'a Shared,
    kind: TrackType,
    source: Option<Source>,
    generation: u64,
    target: MediaTime,
    /// The last picture before the target of a seek. It shows when no picture is exactly there.
    before_target: Option<Picture>,
    converter: Converter,
    errors: u32,
    has_output: bool,
}

enum Job {
    Close,
    Sleep,
    Seek(usize),
    Decode,
}

impl<'a> Worker<'a> {
    fn new(shared: &'a Shared, kind: TrackType) -> Self {
        Self {
            shared,
            kind,
            source: None,
            generation: 0,
            target: MediaTime::zero(),
            before_target: None,
            converter: Converter::new(OutputFormat::default()),
            errors: 0,
            has_output: false,
        }
    }

    fn run(mut self, demuxer: &dyn Demuxer) {
        loop {
            match self.next_job() {
                Job::Close => return,
                Job::Sleep => {
                    self.source = None;
                    self.before_target = None;
                },
                Job::Seek(track) => self.seek(demuxer, track),
                Job::Decode => self.decode(),
            }
        }
    }

    fn next_job(&mut self) -> Job {
        let mut state = lock(&self.shared.state);
        loop {
            if state.is_closing {
                return Job::Close;
            }
            let is_asleep = state.is_asleep;
            let (generation, target) = (state.generation, state.target);
            let pictures = state.pictures.len();
            let feed = state.feed(self.kind);
            match feed.selected {
                Some(track) if !is_asleep => {
                    if generation != self.generation {
                        self.generation = generation;
                        self.target = target;
                        // Under the lock, so that it cannot undo the stop for a newer seek.
                        if let Some(control) = &feed.control {
                            control.reset_blocking_reads_aborted_for_track();
                        }
                        return Job::Seek(track);
                    }
                    let has_room = if self.kind == TrackType::Video {
                        pictures < PICTURES_AHEAD
                    } else {
                        self.shared.mixer.buffered_seconds() < SOUND_SECONDS_AHEAD
                    };
                    if !feed.has_ended && self.source.is_some() && has_room {
                        return Job::Decode;
                    }
                },
                _ => {
                    if self.source.is_some() {
                        feed.control = None;
                        return Job::Sleep;
                    }
                },
            }
            // The sound device says nothing when it takes sound, so look again after some time.
            let wait = if self.kind == TrackType::Audio && state.is_playing && !is_asleep {
                Duration::from_millis(100)
            } else {
                Duration::from_secs(60)
            };
            state = self.shared.wait(state, wait);
        }
    }

    fn seek(&mut self, demuxer: &dyn Demuxer, track: usize) {
        self.before_target = None;
        self.converter = Converter::new(self.shared.mixer.format());
        if self
            .source
            .as_ref()
            .is_none_or(|source| source.track != track)
        {
            match self.open(demuxer, track) {
                Ok(source) => {
                    let mut state = lock(&self.shared.state);
                    state.feed(self.kind).control = Some(source.reader.control());
                    self.source = Some(source);
                    if state.generation != self.generation {
                        return;
                    }
                },
                Err(error) => return self.fail(error),
            }
        }
        let Some(source) = self.source.as_mut() else {
            return;
        };
        match &mut source.decoder {
            Decoder::Video(decoder) => decoder.flush(),
            Decoder::Sound(decoder) => decoder.flush(),
        }
        let options = DemuxerSeekOptions::Force | DemuxerSeekOptions::NeedCodecConfiguration;
        if let Err(error) = source
            .reader
            .seek_to_most_recent_keyframe(self.target, options)
        {
            match error.category() {
                DecoderErrorCategory::Aborted => {},
                DecoderErrorCategory::EndOfStream => self.end(),
                _ => self.fail(error.description().to_owned()),
            }
        }
    }

    fn open(&self, demuxer: &dyn Demuxer, index: usize) -> Result<Source, String> {
        let track = lock(&self.shared.state).feed(self.kind).tracks[index].clone();
        let reader = demuxer
            .create_context_for_track(&track)
            .map_err(|error| error.description().to_owned())?;
        let codec = track.parsed_codec().codec_id();
        let decoder = if self.kind == TrackType::Video {
            let data = track.video_data();
            let format = TrackFormat {
                width: data.pixel_width as u32,
                height: data.pixel_height as u32,
                color: Some(data.color_metadata.cicp),
                ..Default::default()
            };
            Decoder::Video(VideoDecoder::new(codec, format)?)
        } else {
            let format = &track.audio_data().sample_specification;
            let format = TrackFormat {
                rate: format.sample_rate(),
                channels: format.channel_count().into(),
                ..Default::default()
            };
            Decoder::Sound(Box::new(SoundDecoder::new(codec, format)?))
        };
        Ok(Source {
            track: index,
            reader,
            decoder,
        })
    }

    fn decode(&mut self) {
        let Some(source) = self.source.as_mut() else {
            return;
        };
        match source.reader.get_next_sample_for_track() {
            Ok(frame) => self.decode_frame(&frame),
            Err(error) => match error.category() {
                DecoderErrorCategory::Aborted => {
                    // A newer seek or the end of the player follows, or comes in a moment.
                    let state = lock(&self.shared.state);
                    if state.generation == self.generation && !state.is_closing && !state.is_asleep
                    {
                        drop(self.shared.wait(state, Duration::from_millis(10)));
                    }
                },
                DecoderErrorCategory::EndOfStream => {
                    let result = match &mut source.decoder {
                        Decoder::Video(decoder) => decoder.finish(),
                        Decoder::Sound(decoder) => decoder.finish(),
                    };
                    if let Err(error) = result {
                        debug!("The decoder did not finish: {error}");
                    }
                    self.take_output();
                    self.end();
                },
                _ => self.fail(error.description().to_owned()),
            },
        }
    }

    fn decode_frame(&mut self, frame: &CodedFrame) {
        let Some(source) = self.source.as_mut() else {
            return;
        };
        let result = match &mut source.decoder {
            Decoder::Video(decoder) => decoder.send(frame),
            Decoder::Sound(decoder) => decoder.send(frame),
        };
        let has_output = self.take_output();
        self.has_output |= has_output;
        match result {
            _ if has_output => self.errors = 0,
            Ok(()) => {},
            Err(error) => {
                debug!("A part of the file does not decode: {error}");
                self.errors += 1;
                if self.errors >= MAX_ERRORS_IN_A_ROW {
                    self.fail(error);
                }
            },
        }
    }

    /// Gives the new pictures or the new sound to the player.
    fn take_output(&mut self) -> bool {
        let Some(source) = self.source.as_mut() else {
            return false;
        };
        let mut has_output = false;
        match &mut source.decoder {
            Decoder::Video(decoder) => {
                while let Some(picture) = decoder.receive() {
                    has_output = true;
                    if picture.time <= self.target {
                        self.before_target = Some(picture);
                        continue;
                    }
                    let pictures = self.before_target.take().into_iter().chain([picture]);
                    self.shared.add_pictures(self.generation, pictures);
                }
            },
            Decoder::Sound(decoder) => {
                while let Some(sound) = decoder.receive() {
                    has_output = true;
                    let (time, samples) = self.converter.convert(sound);
                    let state = lock(&self.shared.state);
                    if state.generation == self.generation && !state.is_asleep {
                        self.shared.mixer.push(time, samples);
                    }
                }
                self.shared.wake.notify_all();
            },
        }
        has_output
    }

    fn end(&mut self) {
        let pictures = self.before_target.take();
        self.shared.add_pictures(self.generation, pictures);
        let mut state = lock(&self.shared.state);
        if state.generation == self.generation {
            state.feed(self.kind).has_ended = true;
            if self.kind == TrackType::Audio {
                self.shared.mixer.set_ended();
            }
        }
        drop(state);
        self.shared.wake.notify_all();
    }

    /// A track that never worked does not stop the other one.
    fn fail(&mut self, error: String) {
        let has_other_track = {
            let mut state = lock(&self.shared.state);
            let other = match self.kind {
                TrackType::Video => TrackType::Audio,
                _ => TrackType::Video,
            };
            state.feed(other).is_active()
        };
        if self.has_output || !has_other_track {
            self.shared.fail(error);
        } else {
            warn!("One track of the file does not play: {error}");
            self.end();
        }
    }
}

impl Shared {
    fn add_pictures(&self, generation: u64, pictures: impl IntoIterator<Item = Picture>) {
        let mut state = lock(&self.state);
        if state.generation == generation && !state.is_asleep {
            state.pictures.extend(pictures);
            drop(state);
            self.wake.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::*;

    enum Seen {
        Event(Event),
        Request(u64),
    }

    struct TestHost {
        seen: Mutex<Sender<Seen>>,
    }

    impl Host for TestHost {
        fn send(&self, event: Event) {
            let _ = self.seen.lock().unwrap().send(Seen::Event(event));
        }
        fn request(&self, position: u64, started: &mut dyn FnMut(bool)) {
            started(true);
            let _ = self.seen.lock().unwrap().send(Seen::Request(position));
        }
    }

    /// Does what the page does: gives the player data, and collects its messages.
    struct Page {
        player: Player,
        data: Vec<u8>,
        seen: Receiver<Seen>,
        pictures: Vec<(Instant, u8)>,
        positions: Vec<(Instant, f64)>,
        durations: Vec<Option<Duration>>,
        description: Option<Description>,
        failure: Option<String>,
        ends: u32,
        seeks: Vec<f64>,
        states: Vec<bool>,
    }

    fn file(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/tests/media/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    impl Page {
        fn new(data: Vec<u8>) -> Self {
            let (seen, receiver) = channel();
            let host = Box::new(TestHost {
                seen: Mutex::new(seen),
            });
            let mut page = Self {
                player: Player::new(host, Target::Silence),
                data,
                seen: receiver,
                pictures: vec![],
                positions: vec![],
                durations: vec![],
                description: None,
                failure: None,
                ends: 0,
                seeks: vec![],
                states: vec![],
            };
            page.player.set_ranges_supported(true);
            page.player.set_size(page.data.len() as u64);
            page.load(0);
            page
        }

        fn load(&mut self, from: u64) {
            for part in self.data[from as usize..].chunks(20_000) {
                if self.player.push(part) == PushResult::Enough {
                    return;
                }
            }
            self.player.end_of_response();
        }

        fn run_until(&mut self, what: &str, is_done: impl Fn(&Self) -> bool) {
            let start = Instant::now();
            while !is_done(self) {
                assert!(start.elapsed() < Duration::from_secs(8), "no {what}");
                let Ok(seen) = self.seen.recv_timeout(Duration::from_millis(20)) else {
                    continue;
                };
                match seen {
                    Seen::Request(position) => self.load(position),
                    Seen::Event(Event::Picture(planes)) => {
                        let bgra = planes.to_bgra().unwrap();
                        self.pictures.push((Instant::now(), bgra[1]))
                    },
                    Seen::Event(Event::Position(position)) => {
                        self.positions.push((Instant::now(), position))
                    },
                    Seen::Event(Event::Described(description)) => {
                        self.description = Some(description)
                    },
                    Seen::Event(Event::DurationChanged(duration)) => self.durations.push(duration),
                    Seen::Event(Event::Failed(failure)) => self.failure = Some(failure),
                    Seen::Event(Event::Ended) => self.ends += 1,
                    Seen::Event(Event::SeekDone(position)) => self.seeks.push(position),
                    Seen::Event(Event::PlayingChanged(state)) => self.states.push(state),
                }
            }
        }

        fn run_for(&mut self, milliseconds: u64) {
            let start = Instant::now();
            self.run_until("time", |_| {
                start.elapsed() >= Duration::from_millis(milliseconds)
            });
        }

        /// The number of the picture that shows. The gray value of the test files says it.
        fn picture(&self) -> i32 {
            let gray = f64::from(self.pictures.last().unwrap().1);
            (((gray * 219.0 / 255.0 + 16.0) - 20.0) / 3.0).round() as i32
        }
    }

    fn plays_to_the_end(name: &str) {
        let mut page = Page::new(file(name));
        page.run_until("start", |page| !page.states.is_empty());
        assert_eq!(page.states, [false], "{name}");
        let description = page.description.clone().unwrap();
        let has_video = !description.video_tracks.is_empty();
        if has_video {
            assert_eq!(
                (description.width, description.height),
                (322, 182),
                "{name}"
            );
            assert_eq!((page.pictures.len(), page.picture()), (1, 0), "{name}");
        }
        page.player.set_playing(true);
        let start = Instant::now();
        page.run_until("end", |page| page.ends == 1);
        let seconds = start.elapsed().as_secs_f64();
        assert!((1.9..2.5).contains(&seconds), "{name} took {seconds}");
        assert_eq!(page.failure, None, "{name}");
        let end = page.positions.last().unwrap().1;
        assert!((1.95..2.1).contains(&end), "{name} ends at {end}");
        if has_video {
            assert_eq!(page.picture(), 59, "{name}");
            assert!(
                page.pictures.len() > 50,
                "{name} showed {}",
                page.pictures.len()
            );
            // Each picture shows at its time.
            let late = page.pictures[1..]
                .iter()
                .map(|(at, gray)| {
                    let number = ((f64::from(*gray) * 219.0 / 255.0 - 4.0) / 3.0).round();
                    (*at - page.pictures[1].0).as_secs_f64() - (number - 1.0) / 30.0
                })
                .fold(0.0, |late: f64, value| late.max(value.abs()));
            assert!(late < 0.09, "{name}: a picture is {late} s wrong");
        }
        assert!(page.positions.is_sorted_by(|a, b| a.1 <= b.1), "{name}");
        page.run_for(50);
        assert_eq!(page.ends, 1);
    }

    macro_rules! plays {
        ($($test:ident $name:literal)*) => { $(#[test] fn $test() { plays_to_the_end($name); })* };
    }
    plays!(
        plays_h264 "h264-aac.mp4" plays_h264_without_sound "h264.mkv" plays_vp9 "vp9-opus.webm"
        plays_vp8 "vp8-vorbis.webm" plays_av1 "av1-opus.webm" plays_av1_without_sound "av1.mp4"
        plays_mp3 "sound.mp3" plays_flac "sound.flac" plays_wav "sound.wav" plays_opus "opus.ogg"
        plays_vorbis "vorbis.ogg" plays_aac "sound.aac"
    );

    #[test]
    fn a_seek_shows_the_exact_picture() {
        for name in ["h264-aac.mp4", "vp9-opus.webm", "av1.mp4"] {
            let mut page = Page::new(file(name));
            page.run_until("start", |page| !page.states.is_empty());
            for (count, (to, picture)) in [(1.0, 30), (0.52, 15), (1.99, 59), (0.0, 0), (1.5, 45)]
                .into_iter()
                .enumerate()
            {
                page.player.seek(to);
                page.run_until("seek", |page| page.seeks.len() == count + 1);
                assert_eq!(page.seeks[count], to);
                assert!(
                    (page.picture() - picture).abs() <= 1,
                    "{name}: {to} shows {}",
                    page.picture()
                );
            }
            page.player.set_playing(true);
            page.run_until("end", |page| page.ends == 1);
            let end = page.positions.last().unwrap().1;
            page.player.seek(0.0); // What a loop does.
            page.run_until("loop", |page| page.positions.last().unwrap().1 < end);
            page.run_until("second end", |page| page.ends == 2);
        }
    }

    #[test]
    fn a_pause_stops_the_time_and_play_goes_on() {
        let mut page = Page::new(file("h264-aac.mp4"));
        page.player.set_playing(true);
        page.run_until("half", |page| {
            page.positions.last().is_some_and(|last| last.1 > 0.7)
        });
        page.player.set_playing(false);
        page.run_until("pause", |page| page.states.last() == Some(&false));
        page.run_for(50);
        let (count, position) = (page.pictures.len(), page.positions.last().unwrap().1);
        page.run_for(300);
        assert_eq!(page.pictures.len(), count);
        page.player.set_playing(true);
        page.run_until("more", |page| page.positions.last().unwrap().1 > position);
        assert!(page.positions.last().unwrap().1 < position + 0.2);
        page.run_until("end", |page| page.ends == 1);
    }

    #[test]
    fn many_fast_seeks_end_at_the_last_one() {
        let mut page = Page::new(file("vp9-opus.webm"));
        page.player.set_playing(true);
        page.run_until("start", |page| !page.states.is_empty());
        for step in 0..40 {
            page.player.seek(f64::from(step % 20) / 10.0);
            std::thread::sleep(Duration::from_millis(step as u64 % 7));
        }
        page.player.seek(1.25);
        page.run_until("last seek", |page| page.seeks.last() == Some(&1.25));
        page.run_until("end", |page| page.ends == 1);
    }

    #[test]
    fn a_damaged_file_gives_an_error_or_an_end() {
        let mut page = Page::new(vec![7; 300_000]);
        page.run_until("error", |page| page.failure.is_some());
        let mut page = Page::new(vec![]);
        page.run_until("error", |page| page.failure.is_some());
        for name in ["h264-aac.mp4", "vp9-opus.webm", "sound.mp3"] {
            let mut data = file(name);
            let middle = data.len() / 2;
            data[middle..middle + 3000].fill(0xa5);
            let mut page = Page::new(data);
            page.player.set_playing(true);
            page.run_until("end", |page| page.failure.is_some() || page.ends == 1);
            let mut data = file(name);
            data.truncate(middle);
            let mut page = Page::new(data);
            page.player.set_playing(true);
            page.run_until("end", |page| page.failure.is_some() || page.ends == 1);
        }
    }

    #[test]
    fn a_closed_player_ends_its_threads() {
        for wait in [0, 5, 30, 300] {
            let mut page = Page::new(file("h264-aac.mp4"));
            page.player.set_playing(true);
            page.run_for(wait);
            let shared = Arc::downgrade(&page.player.shared);
            drop(page);
            let start = Instant::now();
            while shared.strong_count() > 0 {
                assert!(
                    start.elapsed() < Duration::from_secs(3),
                    "{} left",
                    shared.strong_count()
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    #[test]
    fn the_buffered_part_and_the_tracks_are_right() {
        let mut page = Page::new(file("vp9-opus.webm"));
        page.run_until("start", |page| !page.states.is_empty());
        page.run_for(200);
        let buffered = page.player.buffered();
        assert_eq!(buffered.len(), 1);
        assert!(
            buffered[0].start == 0.0 && buffered[0].end > 1.9,
            "{buffered:?}"
        );
        page.player.select_track(false, 0, false);
        page.player.set_playing(true);
        page.run_until("end", |page| page.ends == 1);
        assert_eq!(page.picture(), 59);
    }

    #[test]
    fn a_double_speed_takes_half_the_time() {
        for name in ["h264-aac.mp4", "av1.mp4"] {
            let mut page = Page::new(file(name));
            page.run_until("start", |page| !page.states.is_empty());
            page.player.set_speed(2.0);
            page.player.set_playing(true);
            let start = Instant::now();
            page.run_until("end", |page| page.ends == 1);
            let seconds = start.elapsed().as_secs_f64();
            assert!((0.9..1.4).contains(&seconds), "{name} took {seconds}");
        }
    }
}
