/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use malloc_size_of_derive::MallocSizeOf;

use crate::audio_node::{AudioNodeEngine, AudioNodeType, BlockInfo, ChannelInfo};
use crate::block::{Chunk, FRAMES_PER_BLOCK_USIZE, Tick};
use crate::param::{Param, ParamType};

#[derive(MallocSizeOf)]
pub struct DynamicsCompressorOptions {
    pub threshold: f32,
    pub knee: f32,
    pub ratio: f32,
    pub attack: f32,
    pub release: f32,
    #[conditional_malloc_size_of]
    pub reduction: Arc<AtomicU32>,
}

#[derive(AudioNodeCommon)]
pub(crate) struct DynamicsCompressorNode {
    channel_info: ChannelInfo,
    threshold: Param,
    knee: Param,
    ratio: Param,
    attack: Param,
    release: Param,
    reduction: Arc<AtomicU32>,
    gain: f32,
    delay: Vec<[f32; 2]>,
    cursor: usize,
}

impl DynamicsCompressorNode {
    pub(crate) fn new(
        options: DynamicsCompressorOptions,
        channel_info: ChannelInfo,
        sample_rate: f32,
    ) -> Self {
        Self {
            channel_info,
            threshold: Param::new_krate(options.threshold),
            knee: Param::new_krate(options.knee),
            ratio: Param::new_krate(options.ratio),
            attack: Param::new_krate(options.attack),
            release: Param::new_krate(options.release),
            reduction: options.reduction,
            gain: 1.,
            delay: vec![[0.; 2]; (0.006 * sample_rate).round().max(1.) as usize],
            cursor: 0,
        }
    }
}

/// Reduction in decibels. Through the knee the slope changes continuously
/// from unity to 1/ratio, then remains constant above the knee.
fn reduction_db(level: f32, threshold: f32, knee: f32, ratio: f32) -> f32 {
    let over = (level - threshold).max(0.);
    let slope_change = 1. / ratio - 1.;
    if over < knee {
        slope_change * over * over / (2. * knee)
    } else {
        slope_change * (over - knee / 2.)
    }
}

impl AudioNodeEngine for DynamicsCompressorNode {
    fn node_type(&self) -> AudioNodeType {
        AudioNodeType::DynamicsCompressorNode
    }

    /// <https://webaudio.github.io/web-audio-api/#DynamicsCompressorNode-processing>
    fn process(&mut self, mut inputs: Chunk, info: &BlockInfo) -> Chunk {
        let sample_param = |p: &mut Param| {
            p.update(info, Tick(0));
            p.value()
        };
        let threshold = sample_param(&mut self.threshold);
        let knee = sample_param(&mut self.knee);
        let ratio = sample_param(&mut self.ratio);
        // The time constants specify the time for a 10 dB change in gain.
        let coefficient = |seconds: f32| {
            if seconds == 0. {
                0.
            } else {
                10_f32.powf(-0.5 / (seconds * info.sample_rate))
            }
        };
        let attack = coefficient(sample_param(&mut self.attack));
        let release = coefficient(sample_param(&mut self.release));
        let makeup_gain = 10_f32.powf(-0.6 * reduction_db(0., threshold, knee, ratio) / 20.);
        let block = &mut inputs.blocks[0];
        block.explicit_repeat();
        let (left, right) = block.data_mut().split_at_mut(FRAMES_PER_BLOCK_USIZE);
        for (i, sample) in left.iter_mut().enumerate() {
            let frame = [*sample, right.get(i).copied().unwrap_or(*sample)];
            let peak = frame[0].abs().max(frame[1].abs()).min(f32::MAX);
            let db = reduction_db(20. * peak.log10(), threshold, knee, ratio);
            let target = 10_f32.powf(db / 20.);
            let decay = if target < self.gain { attack } else { release };
            self.gain = target + decay * (self.gain - target);
            let delayed = std::mem::replace(&mut self.delay[self.cursor], frame);
            self.cursor = (self.cursor + 1) % self.delay.len();
            let gain = self.gain * makeup_gain;
            *sample = delayed[0] * gain;
            if let Some(sample) = right.get_mut(i) {
                *sample = delayed[1] * gain;
            }
        }
        self.reduction
            .store((20. * self.gain.log10()).to_bits(), Ordering::Relaxed);
        inputs
    }

    fn get_param(&mut self, id: ParamType) -> &mut Param {
        match id {
            ParamType::Threshold => &mut self.threshold,
            ParamType::Knee => &mut self.knee,
            ParamType::Ratio => &mut self.ratio,
            ParamType::Attack => &mut self.attack,
            ParamType::Release => &mut self.release,
            _ => unreachable!("Unknown compressor parameter {id:?}"),
        }
    }
}
