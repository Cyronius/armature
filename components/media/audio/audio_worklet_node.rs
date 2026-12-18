/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use malloc_size_of_derive::MallocSizeOf;

use crate::audio_node::{AudioNodeEngine, AudioNodeType, BlockInfo, ChannelInfo};
use crate::block::{Block, Chunk, Tick};
use crate::param::{Param, ParamRate, ParamType};

pub struct WorkletParameterOptions {
    pub name: String,
    pub value: f32,
    pub minimum: f32,
    pub maximum: f32,
    pub rate: ParamRate,
}

pub struct WorkletRenderQuantum {
    pub frames: usize,
    pub inputs: Chunk,
    pub output_channels: Vec<u8>,
    pub parameters: Vec<(String, Vec<f32>)>,
}

pub struct WorkletRenderResult {
    pub outputs: Chunk,
    pub keep_alive: bool,
}

pub type WorkletProcessor =
    Box<dyn FnMut(WorkletRenderQuantum) -> Option<WorkletRenderResult> + Send>;

#[derive(MallocSizeOf)]
pub struct AudioWorkletNodeInit {
    pub inputs: u32,
    pub outputs: u32,
    pub output_channels: Option<Vec<u8>>,
    #[ignore_malloc_size_of = "Worklet parameters"]
    pub parameters: Vec<WorkletParameterOptions>,
    #[ignore_malloc_size_of = "Fn"]
    pub processor: WorkletProcessor,
}

#[derive(AudioNodeCommon)]
pub(crate) struct AudioWorkletNode {
    channel_info: ChannelInfo,
    input_count: u32,
    output_count: u32,
    output_channels: Option<Vec<u8>>,
    parameters: Vec<(String, Param)>,
    processor: WorkletProcessor,
    active_source: bool,
    failed: bool,
    output_active: bool,
}

impl AudioWorkletNode {
    pub(crate) fn new(channel_info: ChannelInfo, options: AudioWorkletNodeInit) -> Self {
        Self {
            channel_info,
            input_count: options.inputs,
            output_count: options.outputs,
            output_channels: options.output_channels,
            parameters: options
                .parameters
                .into_iter()
                .map(|options| {
                    let mut param = Param::new(options.value);
                    param.set_rate(options.rate);
                    param.update_range((options.minimum, options.maximum));
                    (options.name, param)
                })
                .collect(),
            processor: options.processor,
            active_source: true,
            failed: false,
            output_active: false,
        }
    }
}

impl AudioNodeEngine for AudioWorkletNode {
    fn node_type(&self) -> AudioNodeType {
        AudioNodeType::AudioWorkletNode
    }

    fn input_count(&self) -> u32 {
        self.input_count
    }

    fn output_count(&self) -> u32 {
        self.output_count
    }

    fn get_param(&mut self, id: ParamType) -> &mut Param {
        let ParamType::Worklet(index) = id else {
            unreachable!("Tried to access a built-in AudioParam on an AudioWorkletNode");
        };
        &mut self.parameters[index as usize].1
    }

    fn output_is_active(&mut self, _active_input: bool, _output: &Chunk) -> bool {
        self.output_active
    }

    fn process(&mut self, inputs: Chunk, info: &BlockInfo) -> Chunk {
        let output_channels = match &self.output_channels {
            Some(channels) => channels.clone(),
            None if self.input_count == 1 && self.output_count == 1 => {
                vec![inputs.blocks[0].chan_count().max(1)]
            },
            None => vec![1; self.output_count as usize],
        };
        let silence = || {
            let mut chunk = Chunk::default();
            for count in &output_channels {
                let mut block = Block::silence(info.frames);
                block.repeat(*count);
                chunk.blocks.push(block);
            }
            chunk
        };
        self.output_active = false;
        if self.failed ||
            (!self.active_source && inputs.blocks.iter().all(|block| block.chan_count() == 0))
        {
            return silence();
        }

        let parameters = self
            .parameters
            .iter_mut()
            .map(|(name, parameter)| {
                let mut values = Vec::with_capacity(info.frames);
                for frame in 0..info.frames {
                    parameter.update(info, Tick(frame as u64));
                    values.push(parameter.value());
                }
                if values.iter().all(|value| *value == values[0]) {
                    values.truncate(1);
                }
                (name.clone(), values)
            })
            .collect();
        let result = (self.processor)(WorkletRenderQuantum {
            frames: info.frames,
            inputs,
            output_channels: output_channels.clone(),
            parameters,
        });
        match result {
            Some(result) => {
                self.active_source = result.keep_alive;
                self.output_active = true;
                result.outputs
            },
            None => {
                self.failed = true;
                silence()
            },
        }
    }
}
