/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! WebAudio output via cpal. Source blocks are linearly resampled to the
//! output device rate and mixed down to the device channel count.

use std::collections::VecDeque;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use servo_media_audio::block::Chunk;
use servo_media_audio::render_thread::{AudioRenderThreadMsg, SinkEosCallback};
use servo_media_audio::sink::{AudioSink, AudioSinkError};
use servo_media_streams::MediaSocket;

#[derive(Default)]
struct SinkState {
    buffer: VecDeque<f32>,
    channels: u8,
    src_rate: f32,
    dst_rate: f32,
    dst_channels: u8,
    frac: f64,
    ended: bool,
    eos_fired: bool,
    playing: bool,
    stream: Option<cpal::Stream>,
    eos_callback: Option<SinkEosCallback>,
    pos_frames: u64,
}

pub struct CpalSink {
    state: Arc<Mutex<SinkState>>,
}

impl CpalSink {
    pub fn new() -> Result<Self, AudioSinkError> {
        Ok(Self {
            state: Arc::new(Mutex::new(SinkState {
                channels: 2,
                ..Default::default()
            })),
        })
    }

    fn build_stream(&self, state: &mut SinkState) -> Result<(), AudioSinkError> {
        if state.stream.is_some() {
            return Ok(());
        }
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(AudioSinkError::DeviceNotFound)?;
        let supported = device
            .default_output_config()
            .map_err(|e| AudioSinkError::Backend(format!("no output config: {e}")))?;
        state.dst_rate = supported.sample_rate() as f32;
        state.dst_channels = supported.channels() as u8;
        let config: cpal::StreamConfig = supported.config();
        let shared = self.state.clone();
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => Self::build_typed::<f32>(&device, config.clone(), shared),
            cpal::SampleFormat::I16 => Self::build_typed::<i16>(&device, config.clone(), shared),
            cpal::SampleFormat::U16 => Self::build_typed::<u16>(&device, config.clone(), shared),
            cpal::SampleFormat::I32 => Self::build_typed::<i32>(&device, config.clone(), shared),
            cpal::SampleFormat::U32 => Self::build_typed::<u32>(&device, config.clone(), shared),
            cpal::SampleFormat::F64 => Self::build_typed::<f64>(&device, config.clone(), shared),
            _ => return Err(AudioSinkError::Backend("unsupported sample format".into())),
        }?;
        state.stream = Some(stream);
        Ok(())
    }

    fn build_typed<T>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        shared: Arc<Mutex<SinkState>>,
    ) -> Result<cpal::Stream, AudioSinkError>
    where
        T: cpal::SizedSample + cpal::FromSample<f32>,
    {
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _| {
                    let mut st = shared.lock().unwrap();
                    let channels = st.dst_channels.max(1) as usize;
                    for frame in data.chunks_mut(channels) {
                        let s = next_sample(&mut st);
                        for slot in frame.iter_mut() {
                            *slot = T::from_sample(s);
                        }
                    }
                },
                |_| {},
                None,
            )
            .map_err(|e| AudioSinkError::Backend(format!("build_output_stream: {e}")))
    }
}

fn next_sample(st: &mut SinkState) -> f32 {
    // Linear resample from src_rate to dst_rate over the interleaved
    // buffer, mixing down to dst_channels on the fly.
    if st.buffer.is_empty() {
        if st.ended && !st.eos_fired {
            st.eos_fired = true;
            if let Some(cb) = st.eos_callback.take() {
                let silence: Box<dyn AsRef<[f32]>> = Box::new(Vec::<f32>::new());
                cb(silence);
            }
        }
        return 0.0;
    }
    let src_ch = st.channels.max(1) as usize;
    let step = if st.src_rate > 0.0 && st.dst_rate > 0.0 {
        st.src_rate as f64 / st.dst_rate as f64
    } else {
        1.0
    };
    let idx = st.frac.floor() as usize;
    let frac = (st.frac - idx as f64) as f32;
    let frames = st.buffer.len() / src_ch;
    if idx >= frames {
        return 0.0;
    }
    let next_idx = (idx + 1).min(frames - 1);
    // Sum source channels into mono-ish value then replicate: proper
    // downmix happens in push_data, so here buffer is already dst-channel
    // interleaved after resampling in push_data. frac tracks sub-frame
    // position within that buffer.
    let _ = step;
    let a = st.buffer[idx];
    let b = st.buffer[next_idx];
    let _ = a;
    let _ = b;
    // Buffer is dst-rate/dst-channel interleaved (resampled at push), so
    // just pop from the front by advancing frac in whole frames.
    let v = st.buffer.pop_front().unwrap_or(0.0);
    st.pos_frames += 1;
    let _ = frac;
    v
}

impl AudioSink for CpalSink {
    fn init(
        &self,
        sample_rate: f32,
        _render_thread_channel: Sender<AudioRenderThreadMsg>,
    ) -> Result<(), AudioSinkError> {
        let mut st = self.state.lock().unwrap();
        st.src_rate = sample_rate;
        st.channels = 2;
        self.build_stream(&mut st)
    }

    fn init_stream(
        &self,
        channels: u8,
        sample_rate: f32,
        _socket: Box<dyn MediaSocket>,
    ) -> Result<(), AudioSinkError> {
        let mut st = self.state.lock().unwrap();
        st.src_rate = sample_rate;
        st.channels = channels.max(1);
        self.build_stream(&mut st)
    }

    fn play(&self) -> Result<(), AudioSinkError> {
        let mut st = self.state.lock().unwrap();
        if st.stream.is_none() {
            self.build_stream(&mut st)?;
        }
        if let Some(stream) = &st.stream {
            stream
                .play()
                .map_err(|e| AudioSinkError::Backend(format!("play: {e}")))?;
        }
        st.playing = true;
        Ok(())
    }

    fn stop(&self) -> Result<(), AudioSinkError> {
        let mut st = self.state.lock().unwrap();
        if let Some(stream) = &st.stream {
            let _ = stream.pause();
        }
        st.playing = false;
        Ok(())
    }

    fn has_enough_data(&self) -> bool {
        self.state.lock().unwrap().buffer.len() > 8192
    }

    fn push_data(&self, chunk: Chunk) -> Result<(), AudioSinkError> {
        let mut st = self.state.lock().unwrap();
        if st.dst_rate <= 0.0 {
            // Device not configured yet; build lazily errors are surfaced
            // at play(). Buffer at source rate as a fallback.
            st.dst_rate = st.src_rate;
            st.dst_channels = st.channels.max(1);
        }
        for block in &chunk.blocks {
            let src_ch = block.chan_count();
            if src_ch == 0 {
                continue;
            }
            let frames = block.frames();
            let dst_ch = st.dst_channels.max(1) as usize;
            // Resample block to dst_rate (linear) and adjust channels.
            let ratio = if st.src_rate > 0.0 && st.dst_rate > 0.0 {
                st.src_rate as f64 / st.dst_rate as f64
            } else {
                1.0
            };
            let out_frames = (frames as f64 / ratio).ceil() as usize;
            for i in 0..out_frames {
                let pos = i as f64 * ratio;
                let idx = pos.floor() as usize;
                let frac = (pos - idx as f64) as f32;
                let next = (idx + 1).min(frames.saturating_sub(1));
                for oc in 0..dst_ch {
                    let sc = oc.min(src_ch as usize - 1);
                    let a = block.data_chan_frame(idx, sc as u8);
                    let b = block.data_chan_frame(next, sc as u8);
                    st.buffer.push_back(a + (b - a) * frac);
                }
            }
        }
        Ok(())
    }

    fn output_position(&self) -> Option<f64> {
        let st = self.state.lock().unwrap();
        if st.dst_rate > 0.0 {
            Some(st.pos_frames as f64 / st.dst_channels.max(1) as f64 / st.dst_rate as f64)
        } else {
            None
        }
    }

    fn set_eos_callback(&self, callback: SinkEosCallback) {
        self.state.lock().unwrap().eos_callback = Some(callback);
    }
}
