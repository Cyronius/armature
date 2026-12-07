/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};
use std::sync::mpsc::Sender;

use servo_media_streams::MediaSocket;

use crate::block::{Block, Chunk};
use crate::render_thread::{AudioRenderThreadMsg, SinkEosCallback};
use crate::sink::{AudioSink, AudioSinkError};

pub struct ProcessedAudio(Box<[f32]>);

impl AsRef<[f32]> for ProcessedAudio {
    fn as_ref(&self) -> &[f32] {
        &self.0
    }
}

pub struct OfflineAudioSink {
    buffer: RefCell<Option<Vec<f32>>>,
    channel_count: usize,
    has_enough_data: Cell<bool>,
    length: usize,
    quantum_size: usize,
    rendered_blocks: Cell<usize>,
    eos_callback: RefCell<Option<SinkEosCallback>>,
}

impl OfflineAudioSink {
    pub fn new(channel_count: usize, length: usize, quantum_size: usize) -> Self {
        Self {
            buffer: RefCell::new(None),
            channel_count,
            has_enough_data: Cell::new(false),
            length,
            quantum_size,
            rendered_blocks: Cell::new(0),
            eos_callback: RefCell::new(None),
        }
    }
}

impl AudioSink for OfflineAudioSink {
    fn init(&self, _: f32, _: Sender<AudioRenderThreadMsg>) -> Result<(), AudioSinkError> {
        Ok(())
    }
    fn init_stream(&self, _: u8, _: f32, _: Box<dyn MediaSocket>) -> Result<(), AudioSinkError> {
        unreachable!("OfflineAudioSink should never be used for MediaStreamDestinationNode")
    }
    fn play(&self) -> Result<(), AudioSinkError> {
        self.has_enough_data.set(false);
        Ok(())
    }

    fn stop(&self) -> Result<(), AudioSinkError> {
        self.has_enough_data.set(true);
        Ok(())
    }

    fn has_enough_data(&self) -> bool {
        self.has_enough_data.get() ||
            (self.rendered_blocks.get() * self.quantum_size >= self.length)
    }

    fn push_data(&self, mut chunk: Chunk) -> Result<(), AudioSinkError> {
        let offset = self.rendered_blocks.get() * self.quantum_size;
        let (last, copy_len) = if self.length - offset <= self.quantum_size {
            (true, self.length - offset)
        } else {
            (false, self.quantum_size)
        };
        let mut buffer = self.buffer.borrow_mut();
        if buffer.is_none() {
            *buffer = Some(vec![0.; self.channel_count * self.length]);
        }
        if chunk.is_empty() {
            chunk.blocks.push(Block::silence(self.quantum_size));
        }
        if chunk.blocks[0].is_empty() {
            chunk.blocks[0].explicit_silence();
        }
        if let Some(ref mut buffer) = *buffer {
            for channel_number in 0..self.channel_count {
                let channel_offset = offset + (channel_number * self.length);
                let channel_data = &mut buffer[channel_offset..channel_offset + copy_len];
                channel_data
                    .copy_from_slice(&chunk.blocks[0].data_chan(channel_number as u8)[0..copy_len]);
            }
        };
        self.rendered_blocks.set(self.rendered_blocks.get() + 1);

        if last && let Some(callback) = self.eos_callback.borrow_mut().take() {
            let processed_audio = ProcessedAudio(buffer.take().unwrap().into_boxed_slice());
            callback(Box::new(processed_audio));
        }

        Ok(())
    }

    fn set_eos_callback(
        &self,
        callback: Box<dyn Fn(Box<dyn AsRef<[f32]>>) + Send + Sync + 'static>,
    ) {
        *self.eos_callback.borrow_mut() = Some(callback);
    }
}
