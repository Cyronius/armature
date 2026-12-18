/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use dom_struct::dom_struct;
use js::context::JSContext;
use js::gc::CustomAutoRooterGuard;
use js::jsapi::{HandleValueArray, Heap, IsCallable, IsConstructor, JSObject, Value};
use js::jsval::{JSVal, ObjectValue, UndefinedValue};
use js::rust::wrappers2::{
    Call, Construct1, JS_DefineUCProperty2, JS_FreezeObject, JS_NewPlainObject, NewArrayObject,
};
use js::rust::{HandleObject, MutableHandleValue, ToBoolean};
use js::typedarray::{CreateWith, Float32Array};
use js::{auto_root, rooted};
use malloc_size_of_derive::MallocSizeOf;
use script_bindings::callback::HasCallbackHolder;
use script_bindings::cell::DomRefCell;
use script_bindings::interfaces::HasOrigin;
use servo_base::id::PipelineId;
use servo_constellation_traits::StructuredSerializedData;
use servo_media::audio::audio_worklet_node::{WorkletRenderQuantum, WorkletRenderResult};
use servo_media::audio::block::{Block, Chunk};
use servo_url::{MutableOrigin, ServoUrl};
use stylo_atoms::Atom;

use crate::dom::audio::audioworkletprocessor::AudioWorkletProcessor;
use crate::dom::bindings::callback::RootedCallback;
use crate::dom::bindings::codegen::Bindings::AudioParamBinding::AutomationRate;
use crate::dom::bindings::codegen::Bindings::AudioWorkletGlobalScopeBinding::{
    self, AudioParamDescriptor, AudioWorkletGlobalScopeMethods, AudioWorkletProcessorConstructor,
};
use crate::dom::bindings::conversions::{get_property, get_property_jsval, root_from_handleobject};
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::root::{DomRoot, MutNullableDom};
use crate::dom::bindings::str::DOMString;
use crate::dom::bindings::structuredclone;
use crate::dom::bindings::trace::HashMapTracedValues;
use crate::dom::messageport::MessagePort;
use crate::dom::worklet::worklet::WorkletExecutor;
use crate::dom::worklet::workletglobalscope::{WorkletGlobalScope, WorkletGlobalScopeInit};

#[derive(Clone, MallocSizeOf)]
pub(crate) struct WorkletParameter {
    pub name: Atom,
    pub default: f32,
    pub minimum: f32,
    pub maximum: f32,
    pub rate: AutomationRate,
}

#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
struct ProcessorDefinition {
    #[ignore_malloc_size_of = "mozjs"]
    constructor: Heap<*mut JSObject>,
    #[no_trace]
    parameters: Vec<WorkletParameter>,
}

#[dom_struct]
pub(crate) struct AudioWorkletGlobalScope {
    worklet_global: WorkletGlobalScope,
    processors: DomRefCell<HashMapTracedValues<Atom, Box<ProcessorDefinition>>>,
    construction_port: MutNullableDom<MessagePort>,
    worklet_port: MutNullableDom<MessagePort>,
    #[ignore_malloc_size_of = "mozjs"]
    instances: DomRefCell<HashMapTracedValues<u64, Box<Heap<JSVal>>>>,
    #[no_trace]
    #[ignore_malloc_size_of = "Shared with the rendering thread"]
    render_frame: Arc<AtomicU64>,
    sample_rate: f32,
    quantum_size: usize,
}

impl AudioWorkletGlobalScope {
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn new(
        cx: &mut JSContext,
        pipeline_id: PipelineId,
        base_url: ServoUrl,
        inherited_secure_context: Option<bool>,
        executor: WorkletExecutor,
        init: &WorkletGlobalScopeInit,
        closing: Arc<AtomicBool>,
        sample_rate: f32,
        quantum_size: usize,
    ) -> DomRoot<Self> {
        let global = Box::new(Self {
            worklet_global: WorkletGlobalScope::new_inherited(
                pipeline_id,
                base_url,
                inherited_secure_context,
                executor,
                init,
                closing,
            ),
            processors: Default::default(),
            construction_port: Default::default(),
            worklet_port: Default::default(),
            instances: Default::default(),
            render_frame: init
                .audio_render_frame
                .clone()
                .expect("AudioWorklet requires a rendering clock"),
            sample_rate,
            quantum_size,
        });
        let global = AudioWorkletGlobalScopeBinding::Wrap::<crate::DomTypeHolder>(
            cx,
            &global.origin(),
            global,
        );
        if let Some(data) = init
            .audio_message_port
            .as_ref()
            .and_then(|port| port.lock().unwrap().take())
        {
            rooted!(&in(cx) let mut value = UndefinedValue());
            if let Ok(ports) = structuredclone::read(cx, global.upcast(), data, value.handle_mut())
            {
                global.worklet_port.set(ports.first().map(|port| &**port));
            }
        }
        global
    }

    pub(crate) fn parameters(&self, name: &Atom) -> Option<Vec<WorkletParameter>> {
        self.processors
            .borrow()
            .get(name)
            .map(|definition| definition.parameters.clone())
    }

    #[expect(unsafe_code)]
    pub(crate) fn construct_processor(
        &self,
        cx: &mut JSContext,
        name: &Atom,
        id: u64,
        data: StructuredSerializedData,
    ) -> Fallible<()> {
        rooted!(&in(cx) let mut constructor = UndefinedValue());
        {
            let definitions = self.processors.borrow();
            let definition = definitions.get(name).ok_or_else(|| {
                Error::InvalidState(Some("The audio worklet processor is not registered".into()))
            })?;
            constructor.set(ObjectValue(definition.constructor.get()));
        }

        rooted!(&in(cx) let mut options = UndefinedValue());
        let mut ports = structuredclone::read(cx, self.upcast(), data, options.handle_mut())?;
        let port = ports.pop().ok_or_else(|| {
            Error::InvalidState(Some(
                "The audio worklet message port was not transferred".into(),
            ))
        })?;
        self.construction_port.set(Some(&port));
        auto_root!(&in(cx) let arguments = vec![options.get()]);
        rooted!(&in(cx) let mut instance = ptr::null_mut::<JSObject>());
        let constructed = unsafe {
            Construct1(
                cx,
                constructor.handle(),
                &rooted_value_array(&arguments),
                instance.handle_mut(),
            )
        };
        self.construction_port.take();

        if !constructed {
            return Err(Error::JSFailed);
        }
        // A constructor can return a processor that it previously created.
        // That object keeps its original port.
        root_from_handleobject::<AudioWorkletProcessor>(cx, instance.handle()).map_err(|()| {
            Error::Type(c"The constructor did not return an AudioWorkletProcessor".to_owned())
        })?;

        self.instances
            .borrow_mut()
            .insert(id, Box::new(Heap::default()));
        if let Some(heap) = self.instances.borrow().get(&id) {
            heap.set(ObjectValue(instance.get()));
        }
        Ok(())
    }

    pub(crate) fn drop_processor(&self, id: u64) {
        self.instances.borrow_mut().remove(&id);
    }

    #[expect(unsafe_code)]
    pub(crate) fn render_quantum(
        &self,
        cx: &mut JSContext,
        id: u64,
        quantum: WorkletRenderQuantum,
    ) -> Fallible<WorkletRenderResult> {
        rooted!(&in(cx) let mut instance = UndefinedValue());
        {
            let instances = self.instances.borrow();
            let object = instances.get(&id).ok_or_else(|| {
                Error::InvalidState(Some(
                    "The audio worklet processor could not be created".into(),
                ))
            })?;
            instance.set(object.get());
        }
        rooted!(&in(cx) let object = instance.to_object());
        rooted!(&in(cx) let mut process = UndefinedValue());
        get_property_jsval(cx, object.handle(), c"process", process.handle_mut())?;
        if !process.is_object() || !unsafe { IsCallable(process.to_object()) } {
            return Err(Error::Type(
                c"The audio worklet process property is not callable".to_owned(),
            ));
        }

        rooted!(&in(cx) let mut js_inputs = UndefinedValue());
        auto_root!(&in(cx) let mut input_arrays = Vec::new());
        worklet_port_array(
            cx,
            &quantum.inputs.blocks,
            &mut input_arrays,
            js_inputs.handle_mut(),
        )?;

        let output_blocks: Vec<_> = quantum
            .output_channels
            .iter()
            .map(|channels| {
                let mut block = Block::silence(quantum.frames);
                block.repeat(*channels);
                block
            })
            .collect();
        rooted!(&in(cx) let mut js_outputs = UndefinedValue());
        auto_root!(&in(cx) let mut output_arrays = Vec::new());
        worklet_port_array(
            cx,
            &output_blocks,
            &mut output_arrays,
            js_outputs.handle_mut(),
        )?;

        rooted!(&in(cx) let parameters = unsafe { JS_NewPlainObject(cx) });
        if parameters.get().is_null() {
            return Err(Error::JSFailed);
        }
        for (name, values) in &quantum.parameters {
            rooted!(&in(cx) let mut array = ptr::null_mut::<JSObject>());
            unsafe { Float32Array::create(cx, CreateWith::Slice(values), array.handle_mut()) }
                .map_err(|()| Error::JSFailed)?;
            let name: Vec<_> = name.encode_utf16().collect();
            rooted!(&in(cx) let value = ObjectValue(array.get()));
            if !unsafe {
                JS_DefineUCProperty2(
                    cx,
                    parameters.handle(),
                    name.as_ptr(),
                    name.len(),
                    value.handle(),
                    js::jsapi::JSPROP_ENUMERATE as u32,
                )
            } {
                return Err(Error::JSFailed);
            }
        }
        if !unsafe { JS_FreezeObject(cx, parameters.handle()) } {
            return Err(Error::JSFailed);
        }

        auto_root!(&in(cx) let arguments = vec![js_inputs.get(), js_outputs.get(), ObjectValue(parameters.get())]);
        rooted!(&in(cx) let mut result = UndefinedValue());
        if !unsafe {
            Call(
                cx,
                instance.handle(),
                process.handle(),
                &rooted_value_array(&arguments),
                result.handle_mut(),
            )
        } {
            return Err(Error::JSFailed);
        }

        let mut outputs = Chunk::default();
        let mut arrays = output_arrays.iter();
        for channels in quantum.output_channels {
            let mut block = Block::for_channels_explicit(quantum.frames, channels);
            for channel in 0..channels {
                let array = Float32Array::from(arrays.next().unwrap().to_object()).unwrap();
                if let Some(samples) = array.as_slice_safe(cx.no_gc()) {
                    block.data_chan_mut(channel).copy_from_slice(samples);
                }
            }
            outputs.blocks.push(block);
        }
        Ok(WorkletRenderResult {
            outputs,
            keep_alive: unsafe { ToBoolean(result.handle()) },
        })
    }

    pub(crate) fn take_construction_port(&self) -> Option<DomRoot<MessagePort>> {
        self.construction_port.take()
    }
}

impl AudioWorkletGlobalScopeMethods<crate::DomTypeHolder> for AudioWorkletGlobalScope {
    /// <https://webaudio.github.io/web-audio-api/#dom-audioworkletglobalscope-registerprocessor>
    #[expect(unsafe_code)]
    fn RegisterProcessor(
        &self,
        cx: &mut JSContext,
        name: DOMString,
        constructor: RootedCallback<AudioWorkletProcessorConstructor>,
    ) -> Fallible<()> {
        let name = Atom::from(name);
        if name.is_empty() || self.processors.borrow().contains_key(&name) {
            return Err(Error::NotSupported(Some(
                "The processor name is empty or already registered".into(),
            )));
        }

        rooted!(&in(cx) let constructor = constructor.callback_holder().get());
        if !unsafe { IsConstructor(constructor.get()) } {
            return Err(Error::Type(
                c"The processor is not a constructor".to_owned(),
            ));
        }
        rooted!(&in(cx) let mut prototype = UndefinedValue());
        get_property_jsval(
            cx,
            constructor.handle(),
            c"prototype",
            prototype.handle_mut(),
        )?;
        if !prototype.is_object() {
            return Err(Error::Type(
                c"The processor prototype is not an object".to_owned(),
            ));
        }

        let descriptors: Vec<AudioParamDescriptor> =
            get_property(cx, constructor.handle(), c"parameterDescriptors", ())?
                .unwrap_or_default();
        let mut parameters: Vec<WorkletParameter> = Vec::with_capacity(descriptors.len());
        for descriptor in descriptors {
            let name = Atom::from(descriptor.name);
            if parameters.iter().any(|parameter| parameter.name == name) {
                return Err(Error::NotSupported(Some(
                    "Duplicate audio parameter name".into(),
                )));
            }
            if !(*descriptor.minValue <= *descriptor.defaultValue &&
                *descriptor.defaultValue <= *descriptor.maxValue)
            {
                return Err(Error::InvalidState(Some(
                    "Invalid audio parameter range".into(),
                )));
            }
            parameters.push(WorkletParameter {
                name,
                default: *descriptor.defaultValue,
                minimum: *descriptor.minValue,
                maximum: *descriptor.maxValue,
                rate: descriptor.automationRate,
            });
        }

        self.processors.borrow_mut().insert(
            name.clone(),
            Box::new(ProcessorDefinition {
                constructor: Heap::default(),
                parameters,
            }),
        );
        if let Some(definition) = self.processors.borrow().get(&name) {
            definition.constructor.set(constructor.get());
        }
        Ok(())
    }

    fn Port(&self, cx: &mut JSContext) -> DomRoot<MessagePort> {
        self.worklet_port
            .or_init(|| MessagePort::new(cx, self.upcast()))
    }

    fn CurrentFrame(&self) -> u64 {
        self.render_frame.load(Ordering::Relaxed)
    }

    fn CurrentTime(&self) -> Finite<f64> {
        Finite::wrap(self.CurrentFrame() as f64 / f64::from(self.sample_rate))
    }

    fn SampleRate(&self) -> Finite<f32> {
        Finite::wrap(self.sample_rate)
    }

    fn RenderQuantumSize(&self) -> u32 {
        self.quantum_size as u32
    }
}

impl HasOrigin for AudioWorkletGlobalScope {
    fn origin(&self) -> MutableOrigin {
        self.upcast::<WorkletGlobalScope>().origin()
    }
}

fn rooted_value_array(values: &CustomAutoRooterGuard<'_, Vec<Value>>) -> HandleValueArray {
    HandleValueArray {
        length_: values.len(),
        elements_: values.as_ptr(),
    }
}

/// Build the frozen outer port array and its frozen channel lists. The typed
/// arrays themselves remain mutable so processors can write output samples.
#[expect(unsafe_code)]
fn worklet_port_array(
    cx: &mut JSContext,
    blocks: &[Block],
    arrays: &mut CustomAutoRooterGuard<'_, Vec<Value>>,
    mut result: MutableHandleValue,
) -> Fallible<()> {
    // Array elements may move during nursery collection while another channel
    // is allocated. Keep their locations on the engine's native root stack.
    auto_root!(&in(cx) let mut ports = Vec::new());
    for block in blocks {
        auto_root!(&in(cx) let mut channels = Vec::new());
        for channel in 0..block.chan_count() {
            let samples = if block.is_silence() {
                CreateWith::Length(block.frames())
            } else {
                CreateWith::Slice(block.data_chan(channel))
            };
            rooted!(&in(cx) let mut array = ptr::null_mut::<JSObject>());
            unsafe { Float32Array::create(cx, samples, array.handle_mut()) }
                .map_err(|()| Error::JSFailed)?;
            channels.push(ObjectValue(array.get()));
            arrays.push(ObjectValue(array.get()));
        }
        let args = rooted_value_array(&channels);
        rooted!(&in(cx) let array = unsafe { NewArrayObject(cx, &args) });
        freeze_array(cx, array.handle())?;
        ports.push(ObjectValue(array.get()));
    }
    let args = rooted_value_array(&ports);
    rooted!(&in(cx) let array = unsafe { NewArrayObject(cx, &args) });
    freeze_array(cx, array.handle())?;
    result.set(ObjectValue(array.get()));
    Ok(())
}

#[expect(unsafe_code)]
fn freeze_array(cx: &mut JSContext, array: HandleObject) -> Fallible<()> {
    if array.get().is_null() || !unsafe { JS_FreezeObject(cx, array) } {
        Err(Error::JSFailed)
    } else {
        Ok(())
    }
}
