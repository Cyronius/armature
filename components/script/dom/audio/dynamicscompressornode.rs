/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use dom_struct::dom_struct;
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::reflector::reflect_dom_object_with_proto;
use servo_media::audio::audio_node::{AudioNodeInit, AudioNodeType};
use servo_media::audio::dynamics_compressor_node::DynamicsCompressorOptions as MediaOptions;
use servo_media::audio::param::ParamType;

use crate::dom::audio::audionode::{AudioNode, AudioNodeOptionsHelper};
use crate::dom::audio::audioparam::AudioParam;
use crate::dom::audio::baseaudiocontext::BaseAudioContext;
use crate::dom::bindings::codegen::Bindings::AudioNodeBinding::{
    ChannelCountMode, ChannelInterpretation,
};
use crate::dom::bindings::codegen::Bindings::AudioParamBinding::AutomationRate;
use crate::dom::bindings::codegen::Bindings::DynamicsCompressorNodeBinding::{
    DynamicsCompressorNodeMethods, DynamicsCompressorOptions,
};
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct DynamicsCompressorNode {
    node: AudioNode,
    threshold: Dom<AudioParam>,
    knee: Dom<AudioParam>,
    ratio: Dom<AudioParam>,
    attack: Dom<AudioParam>,
    release: Dom<AudioParam>,
    #[no_trace]
    #[conditional_malloc_size_of]
    reduction: Arc<AtomicU32>,
}

impl DynamicsCompressorNodeMethods<crate::DomTypeHolder> for DynamicsCompressorNode {
    /// <https://webaudio.github.io/web-audio-api/#dom-dynamicscompressornode-dynamicscompressornode>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        context: &BaseAudioContext,
        options: &DynamicsCompressorOptions,
    ) -> Fallible<DomRoot<Self>> {
        let channels = options.parent.unwrap_or(
            2,
            ChannelCountMode::Clamped_max,
            ChannelInterpretation::Speakers,
        );
        if !(1..=2).contains(&channels.count) || channels.mode == ChannelCountMode::Max {
            return Err(Error::NotSupported(Some(
                "A compressor supports one or two channels in explicit or clamped-max mode".into(),
            )));
        }
        let reduction = Arc::new(AtomicU32::new(0));
        let init = AudioNodeInit::DynamicsCompressorNode(MediaOptions {
            threshold: *options.threshold,
            knee: *options.knee,
            ratio: *options.ratio,
            attack: *options.attack,
            release: *options.release,
            reduction: reduction.clone(),
        });
        let id = AudioNode::generate_audio_node_id(cx, &channels, init, context);
        let mut param = |kind, default, min, max| {
            AudioParam::new(
                cx,
                window,
                context,
                id,
                AudioNodeType::DynamicsCompressorNode,
                kind,
                AutomationRate::K_rate,
                default,
                min,
                max,
            )
        };
        let threshold = param(ParamType::Threshold, -24., -100., 0.);
        let knee = param(ParamType::Knee, 30., 0., 40.);
        let ratio = param(ParamType::Ratio, 12., 1., 20.);
        let attack = param(ParamType::Attack, 0.003, 0., 1.);
        let release = param(ParamType::Release, 0.25, 0., 1.);
        Ok(reflect_dom_object_with_proto(
            cx,
            Box::new(Self {
                node: AudioNode::new_inherited(id, context, channels, 1, 1),
                threshold: Dom::from_ref(&threshold),
                knee: Dom::from_ref(&knee),
                ratio: Dom::from_ref(&ratio),
                attack: Dom::from_ref(&attack),
                release: Dom::from_ref(&release),
                reduction,
            }),
            window,
            proto,
        ))
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-dynamicscompressornode-threshold>
    fn Threshold(&self) -> DomRoot<AudioParam> {
        DomRoot::from_ref(&self.threshold)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-dynamicscompressornode-knee>
    fn Knee(&self) -> DomRoot<AudioParam> {
        DomRoot::from_ref(&self.knee)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-dynamicscompressornode-ratio>
    fn Ratio(&self) -> DomRoot<AudioParam> {
        DomRoot::from_ref(&self.ratio)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-dynamicscompressornode-attack>
    fn Attack(&self) -> DomRoot<AudioParam> {
        DomRoot::from_ref(&self.attack)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-dynamicscompressornode-release>
    fn Release(&self) -> DomRoot<AudioParam> {
        DomRoot::from_ref(&self.release)
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-dynamicscompressornode-reduction>
    fn Reduction(&self) -> Finite<f32> {
        Finite::wrap(f32::from_bits(self.reduction.load(Ordering::Relaxed)))
    }
}
