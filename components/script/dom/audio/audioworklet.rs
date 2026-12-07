/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use dom_struct::dom_struct;
use js::context::JSContext;
use js::jsval::UndefinedValue;
use js::{auto_root, rooted};
use script_bindings::reflector::{DomObject, reflect_dom_object};
use servo_media::audio::context::AudioContext;

use crate::dom::bindings::codegen::Bindings::AudioWorkletBinding::AudioWorkletMethods;
use crate::dom::bindings::codegen::Bindings::MessageChannelBinding::MessageChannelMethods;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::structuredclone;
use crate::dom::messagechannel::MessageChannel;
use crate::dom::messageport::MessagePort;
use crate::dom::window::Window;
use crate::dom::worklet::worklet::{StatefulWorkletThreadPool, Worklet, WorkletTaskSender};
use crate::dom::worklet::workletglobalscope::{WorkletGlobalScopeInit, WorkletGlobalScopeType};

#[dom_struct]
pub(crate) struct AudioWorklet {
    worklet: Worklet,
    port: Dom<MessagePort>,
    #[no_trace]
    #[ignore_malloc_size_of = "Shared with the rendering thread"]
    quantum_needs_checkpoint: OnceCell<Arc<AtomicBool>>,
}

impl AudioWorklet {
    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        sample_rate: f32,
        quantum_size: usize,
        render_frame: Arc<AtomicU64>,
    ) -> DomRoot<Self> {
        let mut global_init = WorkletGlobalScopeInit::from(window);
        global_init.audio_render_frame = Some(render_frame);
        let channel = MessageChannel::Constructor(cx, window.as_global_scope(), None);
        let port = channel.Port1();
        let rendered = channel.Port2();
        rooted!(&in(cx) let value = UndefinedValue());
        auto_root!(&in(cx) let transfer = vec![rendered.reflector().get_jsobject().get()]);
        let data = structuredclone::write(cx, value.handle(), Some(transfer))
            .expect("Transferring the audio worklet message port");
        global_init.audio_message_port = Some(Arc::new(Mutex::new(Some(data))));
        let worklet = Box::new(Self {
            worklet: Worklet::new_inherited(
                window,
                WorkletGlobalScopeType::Audio {
                    sample_rate,
                    quantum_size,
                },
                Box::new(move || Rc::new(StatefulWorkletThreadPool::spawn(global_init))),
            ),
            port: Dom::from_ref(&port),
            quantum_needs_checkpoint: OnceCell::new(),
        });
        reflect_dom_object(cx, worklet, window)
    }

    pub(crate) fn processor_task_sender(
        &self,
        context: &AudioContext,
    ) -> (WorkletTaskSender, Arc<AtomicBool>) {
        let sender = self.worklet.task_sender();
        let needs_checkpoint = self.quantum_needs_checkpoint.get_or_init(|| {
            let needs_checkpoint = Arc::new(AtomicBool::new(false));
            let pending = needs_checkpoint.clone();
            let sender = sender.clone();
            context.set_worklet_quantum_end_callback(Box::new(move || {
                if pending.swap(false, Ordering::Relaxed) {
                    sender.complete_audio_quantum();
                }
            }));
            needs_checkpoint
        });
        (sender, needs_checkpoint.clone())
    }
}

impl AudioWorkletMethods<crate::DomTypeHolder> for AudioWorklet {
    fn Port(&self) -> DomRoot<MessagePort> {
        DomRoot::from_ref(&self.port)
    }
}
