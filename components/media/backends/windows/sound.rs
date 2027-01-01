/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Plays decoded sound, and tells the player which moment the user hears now.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use log::warn;
use speexdsp_resampler::State as Resampler;

use crate::decoder::Sound;
use crate::lock;

/// A smaller hole or overlap between two parts comes from rounding, and nobody hears it.
const LARGEST_IGNORED_GAP: f64 = 0.04;
/// After the sound ran out, this much must be there before it goes on.
const RESTART_SECONDS: f64 = 0.1;
const FADE_SECONDS: f32 = 0.005;
const RESAMPLER_QUALITY: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputFormat {
    pub rate: u32,
    pub channels: usize,
}

impl Default for OutputFormat {
    fn default() -> Self {
        Self {
            rate: 48000,
            channels: 2,
        }
    }
}

struct Segment {
    silent_frames: usize,
    samples: Vec<f32>,
    position: usize,
}

/// What the user heard at a moment.
#[derive(Clone, Copy)]
struct Anchor {
    at: Instant,
    media: f64,
}

struct MixerState {
    format: OutputFormat,
    segments: VecDeque<Segment>,
    /// The media time of the next frame that the output takes, and of the end of the last segment.
    front: f64,
    end: f64,
    /// Nothing before this time is played.
    start: f64,
    frame: Vec<f32>,
    previous_frame: Vec<f32>,
    fraction: f64,
    is_playing: bool,
    has_ended: bool,
    is_starved: bool,
    volume: f32,
    gain: f32,
    speed: f64,
    anchor: Option<Anchor>,
    last_position: f64,
    restart_seconds: f64,
    after_fill: Option<Box<dyn Fn() + Send>>,
}

impl MixerState {
    fn has_sound(&self) -> bool {
        !self.segments.is_empty()
    }

    fn next_frame(&mut self) -> bool {
        let channels = self.format.channels;
        let Some(segment) = self.segments.front_mut() else {
            return false;
        };
        if segment.silent_frames > 0 {
            segment.silent_frames -= 1;
            self.frame.fill(0.0);
        } else {
            let at = segment.position * channels;
            self.frame
                .copy_from_slice(&segment.samples[at..at + channels]);
            segment.position += 1;
        }
        if segment.silent_frames == 0 && (segment.position + 1) * channels > segment.samples.len() {
            self.segments.pop_front();
        }
        self.front += 1.0 / f64::from(self.format.rate);
        true
    }

    fn position(&mut self, now: Instant) -> f64 {
        if let Some(anchor) = self.anchor {
            let seconds = if now >= anchor.at {
                (now - anchor.at).as_secs_f64()
            } else {
                -(anchor.at - now).as_secs_f64()
            };
            let position = anchor.media + seconds * self.speed;
            // The output cannot play more than it took, and time never goes back.
            self.last_position = position.min(self.front).max(self.last_position);
        }
        self.last_position
    }
}

pub struct Mixer(Mutex<MixerState>);

impl Mixer {
    pub fn new(format: OutputFormat) -> Arc<Self> {
        Arc::new(Self(Mutex::new(MixerState {
            format,
            segments: VecDeque::new(),
            front: 0.0,
            end: 0.0,
            start: 0.0,
            frame: vec![0.0; format.channels],
            previous_frame: vec![0.0; format.channels],
            fraction: 0.0,
            is_playing: false,
            has_ended: false,
            is_starved: false,
            volume: 1.0,
            gain: 0.0,
            speed: 1.0,
            anchor: None,
            last_position: 0.0,
            restart_seconds: RESTART_SECONDS,
            after_fill: None,
        })))
    }

    /// Calls `after_fill` each time the output took sound, and waits for less sound after a hole.
    pub fn set_low_latency(&self, restart_seconds: f64, after_fill: Box<dyn Fn() + Send>) {
        let mut state = lock(&self.0);
        state.restart_seconds = restart_seconds;
        state.after_fill = Some(after_fill);
    }

    /// Adds sound directly after the sound before it.
    pub fn append(&self, samples: Vec<f32>) {
        let end = lock(&self.0).end;
        self.push(end, samples);
    }

    pub fn format(&self) -> OutputFormat {
        lock(&self.0).format
    }

    /// Drops all sound, and starts again at a media time.
    pub fn restart(&self, at: f64, format: OutputFormat) {
        let mut state = lock(&self.0);
        state.format = format;
        state.frame = vec![0.0; format.channels];
        state.previous_frame = vec![0.0; format.channels];
        state.segments.clear();
        (state.front, state.end, state.start, state.last_position) = (at, at, at, at);
        state.fraction = 0.0;
        state.has_ended = false;
        state.is_starved = false;
        state.anchor = None;
        state.gain = 0.0;
    }

    pub fn push(&self, time: f64, samples: Vec<f32>) {
        let mut state = lock(&self.0);
        let channels = state.format.channels;
        let rate = f64::from(state.format.rate);
        let mut frames = samples.len() / channels;
        let mut position = 0;
        if time + (frames as f64 / rate) <= state.start {
            return;
        }
        let is_first = state.end == state.start;
        let gap = time - state.end;
        let mut silent_frames = 0;
        if is_first || gap.abs() > LARGEST_IGNORED_GAP {
            let gap_frames = (gap * rate).round();
            if gap_frames >= 0.0 {
                silent_frames = gap_frames as usize;
            } else {
                position = (-gap_frames as usize).min(frames);
            }
        }
        frames -= position;
        if frames == 0 {
            return;
        }
        state.end += (silent_frames + frames) as f64 / rate;
        state.segments.push_back(Segment {
            silent_frames,
            samples,
            position,
        });
    }

    /// No more sound comes before the next restart.
    pub fn set_ended(&self) {
        lock(&self.0).has_ended = true;
    }

    pub fn buffered_seconds(&self) -> f64 {
        let state = lock(&self.0);
        state.end - state.front
    }

    pub fn set_playing(&self, is_playing: bool) {
        let mut state = lock(&self.0);
        if state.is_playing != is_playing {
            let now = Instant::now();
            state.position(now);
            state.is_playing = is_playing;
            state.anchor = None;
        }
    }

    pub fn set_volume(&self, volume: f32) {
        lock(&self.0).volume = volume;
    }

    pub fn set_speed(&self, speed: f64) {
        let mut state = lock(&self.0);
        let position = state.position(Instant::now());
        if let Some(anchor) = state.anchor.as_mut() {
            *anchor = Anchor {
                at: Instant::now(),
                media: position,
            };
        }
        state.speed = speed;
    }

    /// The media time that the user hears now.
    pub fn position(&self) -> f64 {
        lock(&self.0).position(Instant::now())
    }

    /// The end of the sound, after the user heard all of it.
    pub fn finished(&self) -> Option<f64> {
        let mut state = lock(&self.0);
        let is_empty = state.has_ended && !state.has_sound();
        let end = state.front;
        (is_empty && (state.anchor.is_none() || state.position(Instant::now()) >= end - 0.001))
            .then_some(end)
    }

    /// Writes the next part for the output, which the user hears after `latency`.
    pub fn fill(&self, output: &mut [f32], latency: Duration) {
        let mut state = lock(&self.0);
        let state = &mut *state;
        let channels = state.format.channels;
        let rate = state.format.rate;
        if state.is_starved && (state.has_ended || state.end - state.front >= state.restart_seconds)
        {
            state.is_starved = false;
        }
        let fade = 1.0 / (rate as f32 * FADE_SECONDS);
        let mut is_first_frame = true;
        let mut frames = output.chunks_exact_mut(channels);
        for target in frames.by_ref() {
            let is_audible = state.is_playing && !state.is_starved && state.speed > 0.0;
            // After a pause the sound goes down in some milliseconds, so that it makes no click.
            if !is_audible && state.gain <= 0.0 {
                target.fill(0.0);
                continue;
            }
            // After the last sound the time of the old buffers stays right.
            if is_first_frame && is_audible && state.has_sound() {
                is_first_frame = false;
                state.position(Instant::now());
                state.anchor = Some(Anchor {
                    at: Instant::now() + latency,
                    media: state.front,
                });
            }
            let wanted = if is_audible { state.volume } else { 0.0 };
            state.gain += (wanted - state.gain).clamp(-fade, fade);
            let mut has_sound = true;
            if state.speed == 1.0 || state.speed <= 0.0 {
                has_sound = state.next_frame();
                state.previous_frame.copy_from_slice(&state.frame);
            } else {
                state.fraction += state.speed;
                while state.fraction >= 1.0 && has_sound {
                    state.fraction -= 1.0;
                    state.previous_frame.copy_from_slice(&state.frame);
                    has_sound = state.next_frame();
                }
            }
            if !has_sound {
                state.is_starved = !state.has_ended;
                state.gain = 0.0;
                state.fraction = 0.0;
                target.fill(0.0);
                if state.has_ended {
                    state.is_starved = true;
                }
                continue;
            }
            let part = state.fraction as f32;
            for (channel, target) in target.iter_mut().enumerate() {
                let (from, to) = (state.previous_frame[channel], state.frame[channel]);
                *target = ((from + (to - from) * part) * state.gain).clamp(-1.0, 1.0);
            }
        }
        frames.into_remainder().fill(0.0);
        if let Some(after_fill) = &state.after_fill {
            after_fill();
        }
    }
}

/// Changes decoded sound into the format of the output.
pub struct Converter {
    format: OutputFormat,
    resampler: Option<(Resampler, u32)>,
    /// The time and the number of input frames since the resampler started.
    start: f64,
    input_frames: u64,
    output_frames: u64,
}

impl Converter {
    pub fn new(format: OutputFormat) -> Self {
        Self {
            format,
            resampler: None,
            start: 0.0,
            input_frames: 0,
            output_frames: 0,
        }
    }

    pub fn format(&self) -> OutputFormat {
        self.format
    }

    pub fn convert(&mut self, sound: Sound) -> (f64, Vec<f32>) {
        let time = sound.time.to_seconds_f64();
        let samples = map_channels(sound.samples, sound.channels as usize, self.format.channels);
        if sound.rate == self.format.rate {
            return (time, samples);
        }
        let expected = self.start + self.input_frames as f64 / f64::from(sound.rate);
        let is_usable = self
            .resampler
            .as_ref()
            .is_some_and(|(_, rate)| *rate == sound.rate) &&
            (time - expected).abs() < LARGEST_IGNORED_GAP;
        if !is_usable {
            let Ok(mut resampler) = Resampler::new(
                self.format.channels,
                sound.rate as usize,
                self.format.rate as usize,
                RESAMPLER_QUALITY,
            ) else {
                return (time, vec![]);
            };
            resampler.skip_zeros();
            self.resampler = Some((resampler, sound.rate));
            (self.start, self.input_frames, self.output_frames) = (time, 0, 0);
        }
        let Some((resampler, _)) = self.resampler.as_mut() else {
            return (time, vec![]);
        };
        let frames = samples.len() / self.format.channels;
        let channels = self.format.channels;
        let capacity = frames * self.format.rate as usize / sound.rate as usize + 64;
        let mut output = vec![0.0; capacity * channels];
        let (mut input, mut converted) = (vec![0.0; frames], vec![0.0; capacity]);
        let mut written = 0;
        for channel in 0..channels {
            for (input, sample) in input
                .iter_mut()
                .zip(samples.iter().skip(channel).step_by(channels))
            {
                *input = *sample;
            }
            let Ok((_, count)) = resampler.process_float(channel, &input, &mut converted) else {
                return (time, vec![]);
            };
            for (target, sample) in output
                .iter_mut()
                .skip(channel)
                .step_by(channels)
                .zip(&converted[..count])
            {
                *target = *sample;
            }
            written = count;
        }
        output.truncate(written * channels);
        let at = self.start + self.output_frames as f64 / f64::from(self.format.rate);
        self.input_frames += frames as u64;
        self.output_frames += written as u64;
        (at, output)
    }
}

/// The matrices of <https://webaudio.github.io/web-audio-api/#channel-up-mixing-and-down-mixing>.
pub fn map_channels(samples: Vec<f32>, from: usize, to: usize) -> Vec<f32> {
    if from == to || from == 0 {
        return samples;
    }
    const HALF_POWER: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let mut output = Vec::with_capacity(samples.len() / from * to);
    for frame in samples.chunks_exact(from) {
        match (from, to) {
            (1, _) => {
                output.extend((0..to).map(|channel| if channel < 2 { frame[0] } else { 0.0 }))
            },
            (_, 1) => {
                let (left, right) = to_stereo(frame);
                output.push((left + right) * 0.5);
            },
            (_, 2) => {
                let (left, right) = to_stereo(frame);
                output.extend([left, right]);
            },
            (_, _) => {
                output.extend((0..to).map(|channel| frame.get(channel).copied().unwrap_or(0.0)))
            },
        }
    }
    return output;

    fn to_stereo(frame: &[f32]) -> (f32, f32) {
        match *frame {
            [left, right] => (left, right),
            [left, right, center] => (left + center * HALF_POWER, right + center * HALF_POWER),
            [left, right, back_left, back_right] => {
                ((left + back_left) * 0.5, (right + back_right) * 0.5)
            },
            [left, right, center, _, back_left, back_right, ..] => (
                left + (center + back_left) * HALF_POWER,
                right + (center + back_right) * HALF_POWER,
            ),
            [left, right, ..] => (left, right),
            _ => (0.0, 0.0),
        }
    }
}

/// Where the sound goes.
#[derive(Clone)]
pub enum Target {
    Device,
    Silence,
    /// A part of the page takes the sound, for example Web Audio.
    Page {
        format: OutputFormat,
        render: Arc<dyn Fn(&[f32]) + Send + Sync>,
    },
}

impl Target {
    pub fn format(&self) -> OutputFormat {
        match self {
            Self::Device => device_format().unwrap_or_default(),
            Self::Silence => OutputFormat::default(),
            Self::Page { format, .. } => *format,
        }
    }
}

/// An open sound output. It stops when this is dropped.
pub enum Output {
    Device {
        stream: cpal::Stream,
        has_failed: Arc<AtomicBool>,
    },
    /// Takes the sound at the right speed, without a device.
    Thread {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    },
}

/// The format of the sound device that Windows uses now.
fn device_format() -> Option<OutputFormat> {
    let config = cpal::default_host()
        .default_output_device()?
        .default_output_config()
        .ok()?;
    let channels = usize::from(config.channels());
    (channels > 0 && config.sample_rate() > 0).then_some(OutputFormat {
        rate: config.sample_rate(),
        channels,
    })
}

impl Output {
    pub fn open(mixer: &Arc<Mixer>, target: &Target) -> Self {
        if matches!(target, Target::Device) {
            match Self::open_device(mixer) {
                Ok(output) => return output,
                Err(error) => warn!("The sound device does not open: {error}"),
            }
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (mixer, should_stop, target) = (mixer.clone(), stop.clone(), target.clone());
        let thread = std::thread::Builder::new()
            .name("MediaSoundOutput".into())
            .spawn(move || {
                let format = mixer.format();
                let (started, mut written) = (Instant::now(), 0_u64);
                let mut buffer = vec![];
                while !should_stop.load(Ordering::Relaxed) {
                    let due = (started.elapsed().as_secs_f64() * f64::from(format.rate)) as u64;
                    buffer.resize((due - written) as usize * format.channels, 0.0);
                    written = due;
                    mixer.fill(&mut buffer, Duration::ZERO);
                    if let Target::Page { render, .. } = &target {
                        render(&buffer);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            })
            .ok();
        Self::Thread { stop, thread }
    }

    fn open_device(mixer: &Arc<Mixer>) -> Result<Self, cpal::Error> {
        let format = mixer.format();
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable))?;
        let config = cpal::StreamConfig {
            channels: format.channels as cpal::ChannelCount,
            sample_rate: format.rate,
            buffer_size: cpal::BufferSize::Default,
        };
        let has_failed = Arc::new(AtomicBool::new(false));
        let (mixer, failed) = (mixer.clone(), has_failed.clone());
        let stream = device.build_output_stream(
            config,
            move |output: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let times = info.timestamp();
                let latency = times
                    .playback
                    .checked_duration_since(times.callback)
                    .unwrap_or_default();
                mixer.fill(output, latency.min(Duration::from_secs(1)));
            },
            move |error| {
                if matches!(
                    error.kind(),
                    cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated
                ) {
                    failed.store(true, Ordering::Relaxed);
                }
            },
            None,
        )?;
        stream.play()?;
        Ok(Self::Device { stream, has_failed })
    }

    /// Says if the device went away, for example because the user removed the headphones.
    pub fn has_failed(&self) -> bool {
        match self {
            Self::Device { has_failed, .. } => has_failed.load(Ordering::Relaxed),
            Self::Thread { .. } => false,
        }
    }

    pub fn set_playing(&self, is_playing: bool) {
        if let Self::Device { stream, .. } = self {
            let _ = if is_playing {
                stream.play()
            } else {
                stream.pause()
            };
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if let Self::Thread { stop, thread } = self {
            stop.store(true, Ordering::Relaxed);
            if let Some(thread) = thread.take() {
                let _ = thread.join();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMAT: OutputFormat = OutputFormat {
        rate: 1000,
        channels: 2,
    };

    fn stereo(frames: usize, value: f32) -> Vec<f32> {
        vec![value; frames * 2]
    }

    fn take(mixer: &Mixer, frames: usize) -> Vec<f32> {
        let mut output = vec![9.0; frames * 2];
        mixer.fill(&mut output, Duration::ZERO);
        output.chunks(2).map(|frame| frame[0]).collect()
    }

    #[test]
    fn the_end_comes_when_the_device_played_the_last_sound() {
        let mixer = Mixer::new(OutputFormat::default());
        let format = mixer.format();
        mixer.push(0.0, vec![0.1; format.rate as usize / 100 * format.channels]);
        mixer.set_ended();
        mixer.set_playing(true);
        let started = Instant::now();
        let mut buffer = vec![0.0; format.rate as usize / 200 * format.channels];
        while mixer.finished().is_none() && started.elapsed() < Duration::from_secs(2) {
            mixer.fill(&mut buffer, Duration::from_millis(40));
            std::thread::sleep(Duration::from_millis(5));
        }
        let seconds = started.elapsed().as_secs_f64();
        assert!((0.045..0.3).contains(&seconds), "{seconds}");
    }

    #[test]
    fn holes_become_silence_and_overlaps_play_once() {
        let mixer = Mixer::new(FORMAT);
        mixer.restart(1.0, FORMAT);
        mixer.push(0.5, stereo(400, 0.9)); // Before the start.
        mixer.push(0.9, stereo(200, 0.1)); // Half of it is before the start.
        mixer.push(1.2, stereo(100, 0.2)); // After a hole of 100 frames.
        mixer.push(1.25, stereo(100, 0.3)); // Half of it is there already.
        mixer.push(1.36, stereo(50, 0.4)); // 10 frames late, which is not a hole.
        assert!((mixer.buffered_seconds() - 0.4).abs() < 1e-9);
        mixer.set_playing(true);
        let output = take(&mixer, 400);
        assert!((output[50] - 0.1).abs() < 1e-6, "{}", output[50]);
        assert_eq!(output[150], 0.0);
        assert!((output[250] - 0.2).abs() < 1e-6);
        assert!((output[320] - 0.3).abs() < 1e-6);
        assert!((output[370] - 0.4).abs() < 1e-6);
        assert_eq!(mixer.finished(), None);
        mixer.set_ended();
        take(&mixer, 10);
        assert_eq!(mixer.finished(), None); // The device still plays the last part.
        std::thread::sleep(Duration::from_millis(420));
        assert!((mixer.finished().unwrap() - 1.4).abs() < 1e-6);
    }

    #[test]
    fn a_pause_fades_out_and_keeps_the_rest() {
        let mixer = Mixer::new(FORMAT);
        mixer.push(0.0, stereo(1000, 0.5));
        assert_eq!(take(&mixer, 10), [0.0; 10]);
        mixer.set_playing(true);
        assert_eq!(take(&mixer, 100)[50], 0.5);
        mixer.set_volume(0.5);
        assert_eq!(take(&mixer, 100)[50], 0.25);
        mixer.set_playing(false);
        let output = take(&mixer, 100);
        assert!(output[0] > 0.0 && output[20] == 0.0);
        let position = mixer.position();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(mixer.position(), position);
        assert!(mixer.buffered_seconds() > 0.79);
    }

    #[test]
    fn the_clock_stands_still_when_the_sound_runs_out() {
        let mixer = Mixer::new(FORMAT);
        mixer.push(0.0, stereo(50, 0.5));
        mixer.set_playing(true);
        take(&mixer, 80);
        std::thread::sleep(Duration::from_millis(80));
        assert!((mixer.position() - 0.05).abs() < 1e-6);
        mixer.push(0.05, stereo(20, 0.5));
        assert_eq!(take(&mixer, 10), [0.0; 10]); // Too little to go on.
        mixer.push(0.07, stereo(200, 0.5));
        assert!(take(&mixer, 50)[40] > 0.4);
    }

    #[test]
    fn a_double_speed_uses_double_the_sound() {
        let mixer = Mixer::new(FORMAT);
        mixer.push(0.0, stereo(1000, 0.5));
        mixer.set_speed(2.0);
        mixer.set_playing(true);
        take(&mixer, 100);
        assert!((mixer.buffered_seconds() - 0.8).abs() < 0.002);
    }

    #[test]
    fn the_resampler_keeps_the_time_and_the_tone() {
        let mut converter = Converter::new(OutputFormat::default());
        let (mut samples, mut next) = (vec![], 0.0);
        for part in 0..10 {
            let sine = |frame: usize| {
                ((part * 4410 + frame) as f32 * 440.0 * std::f32::consts::TAU / 44100.0).sin()
            };
            let (time, output) = converter.convert(Sound {
                time: servo_media_demux::time::Duration::from_milliseconds(part as i64 * 100),
                rate: 44100,
                channels: 1,
                samples: (0..4410).map(sine).collect(),
            });
            assert!((time - next).abs() < 1e-6);
            next = time + output.len() as f64 / 2.0 / 48000.0;
            samples.extend(output.iter().step_by(2).copied());
        }
        assert!((next - 1.0).abs() < 0.002, "{next}");
        for (index, sample) in samples.iter().enumerate().skip(100).take(40000) {
            let expected = (index as f32 * 440.0 * std::f32::consts::TAU / 48000.0).sin();
            assert!(
                (sample - expected).abs() < 0.01,
                "{index}: {sample} {expected}"
            );
        }
    }

    #[test]
    fn surround_sound_mixes_to_two_channels() {
        let output = map_channels(vec![0.1, 0.2, 0.4, 0.9, 0.0, 0.2], 6, 2);
        assert!((output[0] - 0.3828).abs() < 1e-3 && (output[1] - 0.6243).abs() < 1e-3);
        assert_eq!(
            map_channels(vec![0.5], 1, 6),
            [0.5, 0.5, 0.0, 0.0, 0.0, 0.0]
        );
    }
}
