/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;
use std::sync::Arc;

use f32;
use malloc_size_of_derive::MallocSizeOf;
use parking_lot::RwLock;

use crate::audio_node::{
    AudioNodeEngine, AudioNodeType, BlockInfo, ChannelInfo, ChannelInterpretation,
};
use crate::block::{Block, Chunk};
use crate::param::{Param, ParamType};

mod delay_reader;
mod delay_writer;
pub(crate) use delay_reader::DelayReader;
pub(crate) use delay_writer::DelayWriter;

// Share with internal nodes. Use Arc because AudioNodeEngine requires Send
type DelayBuffer = Arc<RwLock<VecDeque<Block>>>;
type CachedUpmixedBlock = Arc<RwLock<Option<UpmixedBlock>>>;

#[derive(Copy, Clone, Debug, MallocSizeOf)]
pub struct DelayNodeOptions {
    pub max_delay_time: f64,
    pub delay_time: f64,
}

impl Default for DelayNodeOptions {
    fn default() -> Self {
        DelayNodeOptions {
            max_delay_time: 1.,
            delay_time: 0.,
        }
    }
}

#[derive(AudioNodeCommon)]
pub(crate) struct DelayNode {
    channel_info: ChannelInfo,
    delay_writer: DelayWriter,
    delay_reader: DelayReader,
}

/// UpmixedBlock is a Block that has been upmixed to the output channel count of the DelayReader
#[derive(Debug)]
struct UpmixedBlock {
    // The index of the upmixed block in the delay line
    index: usize,
    block: Block,
    interpretation: ChannelInterpretation,
}

impl UpmixedBlock {
    fn new(
        index: usize,
        channel_count: u8,
        channel_interpretation: ChannelInterpretation,
        block: &Block,
    ) -> Self {
        let mut block = block.clone();
        block.mix(channel_count, channel_interpretation);
        UpmixedBlock {
            index,
            block,
            interpretation: channel_interpretation,
        }
    }

    fn index(&self) -> usize {
        self.index
    }

    fn block(&self) -> &Block {
        &self.block
    }

    fn increment_index(&mut self) {
        self.index += 1;
    }
}

impl DelayNode {
    pub fn new(options: DelayNodeOptions, channel_info: ChannelInfo) -> Self {
        let delay_line = Arc::new(RwLock::new(VecDeque::with_capacity(0)));
        let upmixed_block = Arc::new(RwLock::new(None));
        DelayNode {
            channel_info,
            delay_writer: DelayWriter::new(
                delay_line.clone(),
                upmixed_block.clone(),
                channel_info,
                options.max_delay_time,
            ),
            delay_reader: DelayReader::new(
                delay_line,
                upmixed_block,
                Param::new(options.delay_time as f32),
                channel_info,
            ),
        }
    }
    pub(crate) fn read_feedback(&mut self, info: &BlockInfo) -> Chunk {
        self.delay_reader.channel_info = self.channel_info;
        self.delay_reader.process_delay(info, true)
    }

    pub(crate) fn write_feedback(&mut self, inputs: Chunk, info: &BlockInfo) {
        self.delay_writer.process(inputs, info);
    }
}

impl AudioNodeEngine for DelayNode {
    fn node_type(&self) -> AudioNodeType {
        AudioNodeType::DelayNode
    }

    fn process(&mut self, inputs: Chunk, info: &BlockInfo) -> Chunk {
        self.delay_writer.process(inputs, info);
        self.delay_reader.channel_info = self.channel_info;
        self.delay_reader.process_delay(info, false)
    }

    fn as_delay_node(&mut self) -> Option<&mut DelayNode> {
        Some(self)
    }

    fn get_param(&mut self, id: ParamType) -> &mut Param {
        self.delay_reader.get_param(id)
    }
}
