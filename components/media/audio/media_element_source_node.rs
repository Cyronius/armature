/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use malloc_size_of_derive::MallocSizeOf;
use player::audio::AudioRenderer;

use crate::audio_node::{AudioNodeEngine, AudioNodeType, BlockInfo, ChannelInfo};
use crate::block::{Block, Chunk, FRAMES_PER_BLOCK_USIZE};

#[derive(Debug, Clone, MallocSizeOf)]
pub enum MediaElementSourceNodeMessage {
    GetAudioRenderer(Sender<Arc<Mutex<dyn AudioRenderer>>>),
}

#[derive(Default)]
struct MediaElementAudioQueue {
    channel_count: u8,
    samples: VecDeque<f32>,
}

#[derive(AudioNodeCommon)]
pub(crate) struct MediaElementSourceNode {
    channel_info: ChannelInfo,
    renderer: Arc<Mutex<dyn AudioRenderer>>,
    queue: Arc<Mutex<MediaElementAudioQueue>>,
}

impl MediaElementSourceNode {
    pub fn new(channel_info: ChannelInfo, sample_rate: f32) -> Self {
        let queue = Arc::new(Mutex::new(MediaElementAudioQueue::default()));
        let renderer = Arc::new(Mutex::new(MediaElementSourceNodeRenderer {
            queue: queue.clone(),
            sample_rate: sample_rate as u32,
        }));
        Self {
            channel_info,
            renderer,
            queue,
        }
    }

    pub fn handle_message(&mut self, message: MediaElementSourceNodeMessage, _: f32) {
        match message {
            MediaElementSourceNodeMessage::GetAudioRenderer(sender) => {
                let _ = sender.send(self.renderer.clone());
            },
        }
    }
}

impl AudioNodeEngine for MediaElementSourceNode {
    fn node_type(&self) -> AudioNodeType {
        AudioNodeType::MediaElementSourceNode
    }

    fn process(&mut self, _: Chunk, _: &BlockInfo) -> Chunk {
        let mut queue = self.queue.lock().unwrap();
        let channels = queue.channel_count;
        if channels == 0 || queue.samples.is_empty() {
            let mut block = Block::default();
            block.repeat(channels.max(1));
            return Chunk::new(block);
        }

        let frames = (queue.samples.len() / channels as usize).min(FRAMES_PER_BLOCK_USIZE);
        let mut block = Block::for_channels_explicit(channels);
        for frame in 0..frames {
            for channel in 0..channels {
                block.data_chan_mut(channel)[frame] = queue.samples.pop_front().unwrap();
            }
        }
        Chunk::new(block)
    }

    fn input_count(&self) -> u32 {
        0
    }

    make_message_handler!(MediaElementSourceNode: handle_message);
}

struct MediaElementSourceNodeRenderer {
    queue: Arc<Mutex<MediaElementAudioQueue>>,
    sample_rate: u32,
}

impl AudioRenderer for MediaElementSourceNodeRenderer {
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn render(&mut self, samples: &[f32], channels: u8) {
        if channels == 0 {
            return;
        }

        let mut queue = self.queue.lock().unwrap();
        if queue.channel_count != channels {
            queue.channel_count = channels;
            queue.samples.clear();
        }
        // Avoid retaining a media file in memory if the graph is disconnected
        // or the audio context is suspended while the media element plays.
        let channels = channels as usize;
        let capacity = self.sample_rate as usize * channels * 2;
        let complete_frames = samples.len() / channels * channels;
        let samples = &samples[complete_frames.saturating_sub(capacity)..complete_frames];
        let remove = (queue.samples.len() + samples.len()).saturating_sub(capacity);
        queue.samples.drain(..remove);
        queue.samples.extend(samples);
    }

    fn reset(&mut self) {
        *self.queue.lock().unwrap() = MediaElementAudioQueue::default();
    }
}
