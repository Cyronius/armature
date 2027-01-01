/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Plays the sound of Web Audio. The device is open only while the audio context runs.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use servo_config::pref;
use servo_media_audio::block::{Chunk, DEFAULT_QUANTUM_SIZE};
use servo_media_audio::render_thread::{AudioRenderThreadMsg, SinkEosCallback};
use servo_media_audio::sink::{AudioOutputDevice, AudioSink, AudioSinkError};
use servo_media_demux::time::Duration as MediaTime;
use servo_media_streams::MediaSocket;

use crate::decoder::Sound;
use crate::lock;
use crate::sound::{Converter, Mixer, Output, Target};

/// Web Audio must react fast, so it renders only this much sound ahead.
const SECONDS_AHEAD: f64 = 0.05;
const SECONDS_TO_RESTART: f64 = 0.02;

#[derive(Default)]
pub struct WindowsAudioSink(Mutex<State>);

#[derive(Default)]
struct State {
    is_silent: bool,
    sample_rate: u32,
    render_thread: Option<Sender<AudioRenderThreadMsg>>,
    running: Option<Running>,
    /// The seconds that earlier outputs played.
    seconds_before: f64,
}

struct Running {
    mixer: Arc<Mixer>,
    converter: Converter,
    /// The frames that came from Web Audio.
    frames: u64,
    // The output thread uses the mixer, so this stops first.
    _output: Output,
}

impl AudioSink for WindowsAudioSink {
    fn configure_output(&self, device: AudioOutputDevice) -> Result<(), AudioSinkError> {
        match device {
            AudioOutputDevice::Default => lock(&self.0).is_silent = false,
            AudioOutputDevice::Silent => lock(&self.0).is_silent = true,
            AudioOutputDevice::Named(_) => return Err(AudioSinkError::DeviceNotFound),
        }
        Ok(())
    }

    fn init(
        &self,
        sample_rate: f32,
        render_thread: Sender<AudioRenderThreadMsg>,
    ) -> Result<(), AudioSinkError> {
        let mut state = lock(&self.0);
        state.sample_rate = sample_rate as u32;
        state.render_thread = Some(render_thread);
        Ok(())
    }

    fn init_stream(&self, _: u8, _: f32, _: Box<dyn MediaSocket>) -> Result<(), AudioSinkError> {
        // Media streams have no Windows version, so this sink never runs.
        Ok(())
    }

    fn play(&self) -> Result<(), AudioSinkError> {
        let mut state = lock(&self.0);
        let Some(render_thread) = state.render_thread.clone() else {
            return Ok(());
        };
        if state.running.is_some() {
            return Ok(());
        }
        let target = if state.is_silent || !pref!(media_sound_device_enabled) {
            Target::Silence
        } else {
            Target::Device
        };
        let format = target.format();
        let mixer = Mixer::new(format);
        mixer.set_low_latency(
            SECONDS_TO_RESTART,
            Box::new(move || {
                let _ = render_thread.send(AudioRenderThreadMsg::SinkNeedData);
            }),
        );
        let output = Output::open(&mixer, &target);
        mixer.set_playing(true);
        output.set_playing(true);
        state.running = Some(Running {
            converter: Converter::new(format),
            mixer,
            frames: 0,
            _output: output,
        });
        Ok(())
    }

    fn stop(&self) -> Result<(), AudioSinkError> {
        let mut state = lock(&self.0);
        if let Some(running) = state.running.take() {
            state.seconds_before += running.mixer.position();
        }
        Ok(())
    }

    fn has_enough_data(&self) -> bool {
        lock(&self.0)
            .running
            .as_ref()
            .is_none_or(|running| running.mixer.buffered_seconds() >= SECONDS_AHEAD)
    }

    fn push_data(&self, mut chunk: Chunk) -> Result<(), AudioSinkError> {
        let mut state = lock(&self.0);
        let rate = state.sample_rate;
        let Some(running) = state.running.as_mut() else {
            return Ok(());
        };
        let (samples, channels) = match chunk.blocks.first_mut() {
            Some(block) if !block.is_silence() => (block.interleave(), block.chan_count()),
            block => {
                let frames = block.map_or(DEFAULT_QUANTUM_SIZE, |block| block.frames());
                (vec![0.0; frames], 1)
            },
        };
        let time = running.frames as f64 / f64::from(rate);
        running.frames += (samples.len() / usize::from(channels)) as u64;
        let sound = Sound {
            time: MediaTime::from_seconds_f64(time),
            samples,
            channels: channels.into(),
            rate,
        };
        let (_, samples) = running.converter.convert(sound);
        running.mixer.append(samples);
        Ok(())
    }

    fn output_position(&self) -> Option<f64> {
        let state = lock(&self.0);
        let running = state.running.as_ref()?;
        Some(state.seconds_before + running.mixer.position())
    }

    fn set_eos_callback(&self, _: SinkEosCallback) {
        // Only offline contexts reach an end, and they have their own sink.
    }
}
