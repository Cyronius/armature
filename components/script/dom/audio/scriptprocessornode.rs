/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::{Arc, Mutex, OnceLock};

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::codegen::GenericBindings::EventBinding::EventInit;
use script_bindings::codegen::GenericBindings::ScriptProcessorNodeBinding::ScriptProcessorNodeMethods;
use script_bindings::reflector::reflect_dom_object;
use servo_media::audio::audio_node::AudioNodeInit;
use servo_media::audio::script_processor_node::{
    ScriptProcessorCallback, ScriptProcessorInput, ScriptProcessorOptions,
};
use stylo_atoms::Atom;

use crate::dom::audio::audiobuffer::AudioBuffer;
use crate::dom::audio::audionode::{AudioNode, MAX_CHANNEL_COUNT, UnwrappedAudioNodeOptions};
use crate::dom::audio::audioprocessingevent::AudioProcessingEvent;
use crate::dom::audio::baseaudiocontext::BaseAudioContext;
use crate::dom::bindings::codegen::Bindings::AudioNodeBinding::{
    AudioNodeMethods, ChannelCountMode, ChannelInterpretation,
};
use crate::dom::bindings::codegen::Bindings::AudioProcessingEventBinding::AudioProcessingEventInit;
use crate::dom::bindings::codegen::Bindings::BaseAudioContextBinding::BaseAudioContextMethods;
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::DomRoot;
use crate::dom::event::Event;
use crate::dom::eventtarget::EventTarget;

#[dom_struct]
pub(crate) struct ScriptProcessorNode {
    node: AudioNode,
    buffer_size: u32,
    outputs: u32,
}

impl ScriptProcessorNode {
    /// <https://webaudio.github.io/web-audio-api/#dom-baseaudiocontext-createscriptprocessor>
    pub(crate) fn new(
        cx: &mut JSContext,
        context: &BaseAudioContext,
        buffer_size: u32,
        inputs: u32,
        outputs: u32,
    ) -> Fallible<DomRoot<Self>> {
        let buffer_size = match buffer_size {
            0 => 1024,
            256 | 512 | 1024 | 2048 | 4096 | 8192 | 16384 => buffer_size,
            _ => {
                return Err(Error::IndexSize(Some(
                    "Invalid script processor buffer size".into(),
                )));
            },
        };
        if !buffer_size.is_multiple_of(context.RenderQuantumSize()) {
            return Err(Error::NotSupported(Some(
                "The script processor buffer size must be a multiple of the render quantum".into(),
            )));
        }
        if inputs > MAX_CHANNEL_COUNT ||
            outputs > MAX_CHANNEL_COUNT ||
            (inputs == 0 && outputs == 0)
        {
            return Err(Error::IndexSize(Some(
                "Invalid script processor channel counts".into(),
            )));
        }

        let callback = Arc::new(OnceLock::new());
        let node_options = UnwrappedAudioNodeOptions {
            count: inputs,
            mode: ChannelCountMode::Explicit,
            interpretation: ChannelInterpretation::Speakers,
        };
        let node_id = AudioNode::generate_audio_node_id(
            cx,
            &node_options,
            AudioNodeInit::ScriptProcessorNode(ScriptProcessorOptions {
                buffer_size: buffer_size as usize,
                inputs: inputs as u8,
                outputs: outputs as u8,
                callback: callback.clone(),
            }),
            context,
        );
        let node = reflect_dom_object(
            cx,
            Box::new(Self {
                node: AudioNode::new_inherited(node_id, context, node_options, 1, 1),
                buffer_size,
                outputs,
            }),
            &*context.global(),
        );

        let task_source = context
            .global()
            .task_manager()
            .media_element_task_source()
            .to_sendable();
        let script_target = Mutex::new((Trusted::new(&*node), task_source));
        let dispatch: ScriptProcessorCallback = Box::new(move |input| {
            let (trusted, task_source) = &*script_target.lock().unwrap();
            let trusted = trusted.clone();
            task_source.queue(task!(dispatch_audio_process: move |cx| {
                trusted.root().process(cx, input);
            }));
        });
        let _ = callback.set(dispatch);
        Ok(node)
    }

    fn process(&self, cx: &mut JSContext, input: ScriptProcessorInput) {
        let global = self.global();
        let window = global.as_window();
        let sample_rate = *self.node.Context().SampleRate();
        let input_buffer = AudioBuffer::new_with_channel_data(
            cx,
            window,
            self.buffer_size,
            sample_rate,
            input.channels,
        );
        let output_buffer = AudioBuffer::new_with_channel_data(
            cx,
            window,
            self.buffer_size,
            sample_rate,
            vec![vec![0.; self.buffer_size as usize]; self.outputs as usize],
        );
        let event = AudioProcessingEvent::new(
            cx,
            window,
            None,
            Atom::from("audioprocess"),
            &AudioProcessingEventInit {
                parent: EventInit::empty(),
                playbackTime: Finite::wrap(input.playback_time),
                inputBuffer: input_buffer,
                outputBuffer: output_buffer.clone(),
            },
        );
        event
            .upcast::<Event>()
            .fire(cx, self.upcast::<EventTarget>());
        if let Some(output) = output_buffer.get_channels(cx) {
            input.response.send(output);
        }
    }
}

impl ScriptProcessorNodeMethods<crate::DomTypeHolder> for ScriptProcessorNode {
    event_handler!(audioprocess, GetOnaudioprocess, SetOnaudioprocess);

    fn BufferSize(&self) -> i32 {
        self.buffer_size as i32
    }
}
