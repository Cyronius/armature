/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Duration;

use dom_struct::dom_struct;
use embedder_traits::JavaScriptErrorInfo;
use js::context::JSContext;
use js::conversions::ToJSValConvertible;
use js::jsval::UndefinedValue;
use js::rust::HandleObject;
use js::{auto_root, rooted};
use script_bindings::reflector::{DomObject, reflect_weak_referenceable_dom_object_with_proto};
use servo_media::audio::audio_node::{AudioNodeInit, AudioNodeType};
use servo_media::audio::audio_worklet_node::{
    AudioWorkletNodeInit, WorkletParameterOptions, WorkletRenderQuantum, WorkletRenderResult,
};
use servo_media::audio::block::{Block, Chunk};
use servo_media::audio::param::ParamType;
use stylo_atoms::Atom;

use crate::conversions::Convert;
use crate::dom::audio::audionode::{AudioNode, AudioNodeOptionsHelper, MAX_CHANNEL_COUNT};
use crate::dom::audio::audioparam::AudioParam;
use crate::dom::audio::audioparammap::AudioParamMap;
use crate::dom::audio::audioworkletglobalscope::AudioWorkletGlobalScope;
use crate::dom::audio::baseaudiocontext::BaseAudioContext;
use crate::dom::bindings::codegen::Bindings::AudioNodeBinding::{
    ChannelCountMode, ChannelInterpretation,
};
use crate::dom::bindings::codegen::Bindings::AudioWorkletNodeBinding::{
    AudioWorkletNodeMethods, AudioWorkletNodeOptions,
};
use crate::dom::bindings::codegen::Bindings::BaseAudioContextBinding::BaseAudioContextMethods;
use crate::dom::bindings::codegen::Bindings::MessageChannelBinding::MessageChannelMethods;
use crate::dom::bindings::error::{Error, Fallible, take_and_report_pending_exception_for_api};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::bindings::structuredclone;
use crate::dom::bindings::weakref::WeakRef;
use crate::dom::errorevent::ErrorEvent;
use crate::dom::event::{Event, EventBubbles, EventCancelable};
use crate::dom::eventtarget::EventTarget;
use crate::dom::messagechannel::MessageChannel;
use crate::dom::messageport::MessagePort;
use crate::dom::window::Window;
use crate::dom::worklet::worklet::WorkletTaskSender;
use crate::realms::enter_auto_realm;
use crate::tasks::task_source::SendableTaskSource;

static NEXT_PROCESSOR_ID: AtomicU64 = AtomicU64::new(0);

thread_local! {
    // The render graph can outlive a node's JS wrapper. Its error callback
    // must not keep the node and its owning audio context alive.
    static PROCESSOR_NODES: RefCell<HashMap<u64, WeakRef<AudioWorkletNode>>> =
        RefCell::new(HashMap::new());
}

#[dom_struct]
pub(crate) struct AudioWorkletNode {
    node: AudioNode,
    parameters: Dom<AudioParamMap>,
    port: Dom<MessagePort>,
    _registration: ProcessorRegistration,
}

#[derive(JSTraceable, MallocSizeOf)]
struct ProcessorRegistration(u64);

impl Drop for ProcessorRegistration {
    fn drop(&mut self) {
        let _ = PROCESSOR_NODES.try_with(|nodes| nodes.borrow_mut().remove(&self.0));
    }
}

struct ProcessorErrorReporter {
    processor_id: u64,
    tasks: Mutex<SendableTaskSource>,
    reported: AtomicBool,
}

impl ProcessorErrorReporter {
    fn fire(&self, info: Option<JavaScriptErrorInfo>) {
        if self.reported.swap(true, Ordering::Relaxed) {
            return;
        }
        let id = self.processor_id;
        self.tasks.lock().unwrap().queue(task!(audio_worklet_processor_error: move |cx| {
            let node = PROCESSOR_NODES.with(|nodes| nodes.borrow().get(&id).and_then(WeakRef::root));
            if let Some(node) = node {
                node.processor_error(cx, info);
            }
        }));
    }
}

struct ProcessorHandle {
    sender: WorkletTaskSender,
    quantum_needs_checkpoint: Arc<AtomicBool>,
    id: u64,
    construction_queued: Arc<AtomicBool>,
    constructed: Arc<OnceLock<bool>>,
    errors: Arc<ProcessorErrorReporter>,
}

impl ProcessorHandle {
    fn process(&self, quantum: WorkletRenderQuantum) -> Option<WorkletRenderResult> {
        if self.constructed.get() == Some(&false) {
            return None;
        }
        if !self.construction_queued.load(Ordering::Acquire) {
            let mut outputs = Chunk::default();
            for channel_count in quantum.output_channels {
                let mut block = Block::silence(quantum.frames);
                block.repeat(channel_count);
                outputs.blocks.push(block);
            }
            return Some(WorkletRenderResult {
                outputs,
                keep_alive: true,
            });
        }

        let id = self.id;
        let errors = self.errors.clone();
        let (response, receiver) = mpsc::channel();
        if !self
            .sender
            .send_audio_render_task(Box::new(move |cx, global| {
                let Some(global) = global.downcast::<AudioWorkletGlobalScope>() else {
                    return;
                };
                let mut realm = enter_auto_realm(cx, global);
                let cx = &mut realm.current_realm();
                let result = global.render_quantum(cx, id, quantum);
                if result.is_err() {
                    errors.fire(take_and_report_pending_exception_for_api(cx));
                }
                let _ = response.send(result.ok());
            }))
        {
            return None;
        }

        self.quantum_needs_checkpoint.store(true, Ordering::Relaxed);
        match receiver.recv_timeout(Duration::from_secs(1)) {
            Ok(result) => result,
            Err(_) => {
                self.errors.fire(None);
                None
            },
        }
    }
}

impl Drop for ProcessorHandle {
    fn drop(&mut self) {
        let id = self.id;
        self.sender.send(Box::new(move |_, global| {
            if let Some(global) = global.downcast::<AudioWorkletGlobalScope>() {
                global.drop_processor(id);
            }
        }));
    }
}

impl AudioWorkletNode {
    fn processor_error(&self, cx: &mut JSContext, info: Option<JavaScriptErrorInfo>) {
        let (message, filename, line, column) = info
            .map(|info| {
                (
                    info.message,
                    info.filename,
                    info.line_number as u32,
                    info.column as u32,
                )
            })
            .unwrap_or_else(|| {
                (
                    "Audio worklet processing failed".into(),
                    String::new(),
                    0,
                    0,
                )
            });
        rooted!(&in(cx) let error = UndefinedValue());
        let event = ErrorEvent::new(
            cx,
            &self.global(),
            Atom::from("processorerror"),
            EventBubbles::DoesNotBubble,
            EventCancelable::NotCancelable,
            message.into(),
            filename.into(),
            line,
            column,
            error.handle(),
        );
        event
            .upcast::<Event>()
            .fire(cx, self.upcast::<EventTarget>());
    }
}

impl AudioWorkletNodeMethods<crate::DomTypeHolder> for AudioWorkletNode {
    /// <https://webaudio.github.io/web-audio-api/#dom-audioworkletnode-audioworkletnode>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        context: &BaseAudioContext,
        name: DOMString,
        options: &AudioWorkletNodeOptions,
    ) -> Fallible<DomRoot<Self>> {
        let inputs = options.numberOfInputs;
        let outputs = options.numberOfOutputs;
        if (inputs == 0 && outputs == 0) ||
            inputs > MAX_CHANNEL_COUNT ||
            outputs > MAX_CHANNEL_COUNT
        {
            return Err(Error::NotSupported(Some(
                "Unsupported audio worklet port counts".into(),
            )));
        }
        let output_channels = if let Some(counts) = &options.outputChannelCount {
            if counts.len() != outputs as usize {
                return Err(Error::IndexSize(Some(
                    "There must be one channel count for each output".into(),
                )));
            }
            if counts
                .iter()
                .any(|count| AudioNode::channel_count_check(*count))
            {
                return Err(Error::NotSupported(Some(
                    "Unsupported output channel count".into(),
                )));
            }
            Some(counts.iter().map(|count| *count as u8).collect())
        } else {
            None
        };
        let node_options =
            options
                .parent
                .unwrap_or(2, ChannelCountMode::Max, ChannelInterpretation::Speakers);
        if AudioNode::channel_count_check(node_options.count) {
            return Err(Error::NotSupported(Some(
                "Unsupported channel count".into(),
            )));
        }

        let worklet = context.AudioWorklet(cx);
        let (sender, quantum_needs_checkpoint) =
            worklet.processor_task_sender(&context.audio_context_impl().lock().unwrap());
        let (response, receiver) = mpsc::channel();
        let name = Atom::from(name);
        let query = name.clone();
        sender.send(Box::new(move |_, global| {
            if let Some(global) = global.downcast::<AudioWorkletGlobalScope>() {
                let _ = response.send(global.parameters(&query));
            }
        }));
        let descriptors = receiver
            .recv_timeout(Duration::from_secs(1))
            .ok()
            .flatten()
            .ok_or_else(|| {
                Error::InvalidState(Some("The audio worklet processor is not registered".into()))
            })?;

        let channel = MessageChannel::Constructor(cx, &context.global(), None);
        let port = channel.Port1();
        let rendering_port = channel.Port2();
        rooted!(&in(cx) let mut data = UndefinedValue());
        options.to_jsval(cx, data.handle_mut());
        auto_root!(&in(cx) let transfer = vec![rendering_port.reflector().get_jsobject().get()]);
        let data = structuredclone::write(cx, data.handle(), Some(transfer))?;

        let parameters = descriptors
            .iter()
            .map(|descriptor| {
                let name = descriptor.name.to_string();
                let value = options
                    .parameterData
                    .as_ref()
                    .and_then(|record| record.get(&DOMString::from(name.clone())))
                    .map_or(descriptor.default, |value| **value as f32)
                    .clamp(descriptor.minimum, descriptor.maximum);
                WorkletParameterOptions {
                    name,
                    value,
                    minimum: descriptor.minimum,
                    maximum: descriptor.maximum,
                    rate: descriptor.rate.convert(),
                }
            })
            .collect();
        let id = NEXT_PROCESSOR_ID.fetch_add(1, Ordering::Relaxed);
        let construction_queued = Arc::new(AtomicBool::new(false));
        let constructed = Arc::new(OnceLock::new());
        let tasks = context
            .global()
            .task_manager()
            .media_element_task_source()
            .to_sendable();
        let errors = Arc::new(ProcessorErrorReporter {
            processor_id: id,
            tasks: Mutex::new(tasks),
            reported: AtomicBool::new(false),
        });
        let handle = ProcessorHandle {
            sender: sender.clone(),
            quantum_needs_checkpoint,
            id,
            construction_queued: construction_queued.clone(),
            constructed: constructed.clone(),
            errors: errors.clone(),
        };
        let node_id = AudioNode::generate_audio_node_id(
            cx,
            &node_options,
            AudioNodeInit::AudioWorkletNode(AudioWorkletNodeInit {
                inputs,
                outputs,
                output_channels,
                parameters,
                processor: Box::new(move |quantum| handle.process(quantum)),
            }),
            context,
        );
        let entries = descriptors
            .into_iter()
            .enumerate()
            .map(|(index, descriptor)| {
                let param = AudioParam::new(
                    cx,
                    window,
                    context,
                    node_id,
                    AudioNodeType::AudioWorkletNode,
                    ParamType::Worklet(index as u32),
                    descriptor.rate,
                    descriptor.default,
                    descriptor.minimum,
                    descriptor.maximum,
                );
                (descriptor.name.to_string().into(), param)
            })
            .collect();
        let parameters = AudioParamMap::new(cx, window, entries);
        let node = reflect_weak_referenceable_dom_object_with_proto(
            cx,
            Rc::new(Self {
                node: AudioNode::new_inherited(node_id, context, node_options, inputs, outputs),
                parameters: Dom::from_ref(&parameters),
                port: Dom::from_ref(&port),
                _registration: ProcessorRegistration(id),
            }),
            window,
            proto,
        );

        PROCESSOR_NODES.with(|nodes| nodes.borrow_mut().insert(id, WeakRef::new(&*node)));
        let processor_errors = errors.clone();
        let processor_constructed = constructed.clone();
        if sender.send(Box::new(move |cx, global| {
            let Some(global) = global.downcast::<AudioWorkletGlobalScope>() else {
                let _ = processor_constructed.set(false);
                processor_errors.fire(None);
                return;
            };
            let mut realm = enter_auto_realm(cx, global);
            let cx = &mut realm.current_realm();
            let result = global.construct_processor(cx, &name, id, data);
            let _ = processor_constructed.set(result.is_ok());
            if result.is_err() {
                processor_errors.fire(take_and_report_pending_exception_for_api(cx));
            }
        })) {
            // Render tasks use the same FIFO, so they can follow construction
            // before the processor has finished running its constructor.
            construction_queued.store(true, Ordering::Release);
        } else {
            let _ = constructed.set(false);
            errors.fire(None);
        }

        Ok(node)
    }

    fn Parameters(&self) -> DomRoot<AudioParamMap> {
        DomRoot::from_ref(&self.parameters)
    }

    fn Port(&self) -> DomRoot<MessagePort> {
        DomRoot::from_ref(&self.port)
    }

    event_handler!(processorerror, GetOnprocessorerror, SetOnprocessorerror);
}
