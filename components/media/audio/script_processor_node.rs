/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, OnceLock};

use malloc_size_of_derive::MallocSizeOf;

use crate::audio_node::{AudioNodeEngine, AudioNodeType, BlockInfo, ChannelInfo};
use crate::block::{Block, Chunk, FRAMES_PER_BLOCK_USIZE};
use crate::buffer_source_node::AudioBuffer;
use crate::render_thread::AudioRenderThreadMsg;

pub type ScriptProcessorCallback = Box<dyn Fn(ScriptProcessorInput) + Send + Sync>;

#[derive(MallocSizeOf)]
pub struct ScriptProcessorOptions {
    pub buffer_size: usize,
    pub inputs: u8,
    pub outputs: u8,
    #[ignore_malloc_size_of = "Fn"]
    pub callback: Arc<OnceLock<ScriptProcessorCallback>>,
}

pub struct ScriptProcessorInput {
    pub channels: Vec<Vec<f32>>,
    pub playback_time: f64,
    pub response: ScriptProcessorResponse,
}

pub struct ScriptProcessorResponse {
    output: Option<Sender<Arc<AudioBuffer>>>,
    wake: Sender<AudioRenderThreadMsg>,
}

impl ScriptProcessorResponse {
    pub fn send(mut self, output: Arc<AudioBuffer>) {
        if let Some(sender) = self.output.take() {
            let _ = sender.send(output);
        }
    }
}

impl Drop for ScriptProcessorResponse {
    fn drop(&mut self) {
        // Wake offline rendering even if the document discarded the task or
        // the handler left no usable output.
        drop(self.output.take());
        let _ = self.wake.send(AudioRenderThreadMsg::SinkNeedData);
    }
}

#[derive(AudioNodeCommon)]
pub(crate) struct ScriptProcessorNode {
    channel_info: ChannelInfo,
    options: ScriptProcessorOptions,
    wake: Sender<AudioRenderThreadMsg>,
    input: Vec<Vec<f32>>,
    offset: usize,
    buffer_index: u64,
    pending: Option<(u64, Receiver<Arc<AudioBuffer>>)>,
    ready: VecDeque<(u64, Arc<AudioBuffer>)>,
    playing: Option<Arc<AudioBuffer>>,
}

impl ScriptProcessorNode {
    pub(crate) fn new(
        mut channel_info: ChannelInfo,
        options: ScriptProcessorOptions,
        wake: Sender<AudioRenderThreadMsg>,
    ) -> Self {
        channel_info.count = channel_info.count.max(1);
        Self {
            channel_info,
            input: vec![vec![0.; options.buffer_size]; options.inputs as usize],
            options,
            wake,
            offset: 0,
            buffer_index: 0,
            pending: None,
            ready: VecDeque::new(),
            playing: None,
        }
    }

    /// Poll the single outstanding callback without blocking the render thread.
    fn poll_response(&mut self) -> bool {
        let Some((play_at, receiver)) = &self.pending else {
            return false;
        };
        match receiver.try_recv() {
            Ok(output) => self.ready.push_back((*play_at, output)),
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => {},
        }
        self.pending = None;
        false
    }
}

impl AudioNodeEngine for ScriptProcessorNode {
    fn node_type(&self) -> AudioNodeType {
        AudioNodeType::ScriptProcessorNode
    }

    fn waiting_for_script(&mut self) -> bool {
        self.poll_response()
    }

    fn process(&mut self, mut inputs: Chunk, info: &BlockInfo) -> Chunk {
        let pending = self.poll_response();
        if self.offset == 0 {
            self.playing = None;
            while let Some((index, buffer)) = self
                .ready
                .pop_front_if(|(index, _)| *index <= self.buffer_index)
            {
                if index == self.buffer_index {
                    self.playing = Some(buffer);
                }
            }
        }

        let block_end = self.offset + FRAMES_PER_BLOCK_USIZE;
        let block_range = self.offset..block_end;
        let mut output = Block::for_channels_explicit(self.options.outputs.max(1));
        if let Some(buffer) = &self.playing {
            for (index, channel) in buffer.buffers.iter().enumerate() {
                if let Some(samples) = channel.get(block_range.clone()) {
                    output.data_chan_mut(index as u8).copy_from_slice(samples);
                }
            }
        }

        if self.options.inputs != 0 {
            let input = &mut inputs.blocks[0];
            input.explicit_silence();
            for (index, channel) in self.input.iter_mut().enumerate() {
                channel[block_range.clone()].copy_from_slice(input.data_chan(index as u8));
            }
        }

        self.offset = block_end;
        if self.offset == self.options.buffer_size {
            if !pending && let Some(callback) = self.options.callback.get() {
                let (tx, rx) = mpsc::channel();
                let channels = std::mem::replace(
                    &mut self.input,
                    vec![vec![0.; self.options.buffer_size]; self.options.inputs as usize],
                );
                // The output buffer plays two buffer lengths after its input.
                let playback_frame =
                    info.frame.0 + (FRAMES_PER_BLOCK_USIZE + self.options.buffer_size) as u64;
                self.pending = Some((self.buffer_index + 2, rx));
                callback(ScriptProcessorInput {
                    channels,
                    playback_time: playback_frame as f64 / info.sample_rate as f64,
                    response: ScriptProcessorResponse {
                        output: Some(tx),
                        wake: self.wake.clone(),
                    },
                });
            }
            self.offset = 0;
            self.buffer_index += 1;
        }

        Chunk::new(output)
    }
}
