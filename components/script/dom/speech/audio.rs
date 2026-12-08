/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gst::prelude::*;
use gstreamer as gst;

use super::model::{MAX_RECORDING_SECONDS, ModelResult, RECOGNITION_RATE};

const POLL: gst::ClockTime = gst::ClockTime::from_mseconds(20);

#[derive(Default)]
pub(crate) struct CaptureControl {
    pub(super) stop: AtomicBool,
    pub(crate) abort: AtomicBool,
}

#[derive(Default)]
pub(super) struct PlaybackControl {
    pub(super) paused: AtomicBool,
    pub(super) cancelled: AtomicBool,
}

struct Pipeline(gst::Pipeline);

impl Pipeline {
    fn new(description: &str) -> ModelResult<Self> {
        gst::init()?;
        let pipeline = gst::parse::launch(description)?
            .downcast::<gst::Pipeline>()
            .map_err(|_| "Invalid speech audio pipeline")?;
        Ok(Self(pipeline))
    }

    fn check(&self) -> ModelResult<bool> {
        let bus = self
            .0
            .bus()
            .ok_or("Speech audio pipeline has no message bus")?;
        let message = bus.pop_filtered(&[gst::MessageType::Error, gst::MessageType::Eos]);
        match message.as_ref().map(|message| message.view()) {
            Some(gst::MessageView::Error(error)) => Err(error.error().into()),
            Some(gst::MessageView::Eos(..)) => Ok(true),
            _ => Ok(false),
        }
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        let _ = self.0.set_state(gst::State::Null);
    }
}

pub(super) fn capture(
    control: &CaptureControl,
    mut on_start: impl FnMut(),
) -> ModelResult<Vec<f32>> {
    if control.abort.load(Ordering::Relaxed) || control.stop.load(Ordering::Relaxed) {
        return Ok(Vec::new());
    }
    let pipeline = Pipeline::new(&format!(
        "autoaudiosrc ! audioconvert ! audioresample ! \
         audio/x-raw,format=F32LE,channels=1,rate={RECOGNITION_RATE} ! \
         appsink name=capture max-buffers=16 drop=true sync=false"
    ))?;
    let sink = pipeline
        .0
        .by_name("capture")
        .and_then(|sink| sink.downcast::<gstreamer_app::AppSink>().ok())
        .ok_or("Could not open the speech audio sink")?;
    pipeline.0.set_state(gst::State::Playing)?;

    let mut audio = Vec::new();
    let limit = RECOGNITION_RATE * MAX_RECORDING_SECONDS;
    let deadline = Instant::now() + Duration::from_secs(MAX_RECORDING_SECONDS as u64);
    while !control.abort.load(Ordering::Relaxed) && !control.stop.load(Ordering::Relaxed) {
        if pipeline.check()? || Instant::now() >= deadline || audio.len() >= limit {
            break;
        }
        let Some(sample) = sink.try_pull_sample(POLL) else {
            if audio.is_empty()
                && deadline.saturating_duration_since(Instant::now())
                    < Duration::from_secs(MAX_RECORDING_SECONDS as u64 - 3)
            {
                return Err("Microphone is not delivering audio".into());
            }
            continue;
        };
        let buffer = sample
            .buffer()
            .ok_or("Microphone returned an empty buffer")?;
        let bytes = buffer.map_readable()?;
        if audio.is_empty() {
            on_start();
        }
        audio.extend(
            bytes
                .chunks_exact(4)
                .take(limit - audio.len())
                .map(|value| f32::from_le_bytes([value[0], value[1], value[2], value[3]])),
        );
    }
    Ok(audio)
}

pub(super) fn play(
    samples: &[f32],
    sample_rate: u32,
    volume: f32,
    control: &PlaybackControl,
    on_start: impl FnOnce(),
) -> ModelResult<()> {
    if control.cancelled.load(Ordering::Relaxed) {
        return Ok(());
    }
    if samples.is_empty() {
        on_start();
        return Ok(());
    }

    let pipeline = Pipeline::new(&format!(
        "appsrc name=utterance format=time caps=audio/x-raw,format=F32LE,layout=interleaved,\
         channels=1,rate={sample_rate} ! audioconvert ! audioresample ! autoaudiosink"
    ))?;
    let source = pipeline
        .0
        .by_name("utterance")
        .and_then(|source| source.downcast::<gstreamer_app::AppSrc>().ok())
        .ok_or("Could not create the speech audio source")?;
    let bytes: Vec<u8> = samples
        .iter()
        .flat_map(|sample| (sample * volume.clamp(0.0, 1.0)).to_le_bytes())
        .collect();
    let mut buffer = gst::Buffer::from_mut_slice(bytes);
    if let Some(buffer) = buffer.get_mut() {
        buffer.set_pts(gst::ClockTime::ZERO);
        buffer.set_duration(gst::ClockTime::from_nseconds(
            (samples.len() as u64 * gst::ClockTime::SECOND.nseconds()) / u64::from(sample_rate),
        ));
    }
    let mut start = Some(on_start);
    let mut state = gst::State::Null;
    let mut enqueued = false;
    while !control.cancelled.load(Ordering::Relaxed) {
        let paused = control.paused.load(Ordering::Relaxed);
        let desired = if paused {
            gst::State::Paused
        } else {
            gst::State::Playing
        };
        if state != desired {
            pipeline.0.set_state(desired)?;
            state = desired;
        }
        if !enqueued {
            source.push_buffer(buffer.clone())?;
            source.end_of_stream()?;
            enqueued = true;
        }
        let eos = pipeline.check()?;
        if !paused && (eos || pipeline.0.current_state() == gst::State::Playing) {
            if let Some(on_start) = start.take() {
                on_start();
            }
        }
        if eos {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}
