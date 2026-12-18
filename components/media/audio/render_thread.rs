/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use malloc_size_of_derive::MallocSizeOf;
use servo_base::cross_process_instant::CrossProcessInstant;
use servo_media_streams::{MediaSocket, MediaStreamId};

use crate::analyser_node::AnalyserNode;
use crate::audio_node::{AudioNodeEngine, AudioNodeInit, AudioNodeMessage, BlockInfo, ChannelInfo};
use crate::audio_worklet_node::AudioWorkletNode;
use crate::biquad_filter_node::BiquadFilterNode;
use crate::block::{Chunk, Tick};
use crate::buffer_source_node::AudioBufferSourceNode;
use crate::channel_node::{ChannelMergerNode, ChannelSplitterNode};
use crate::constant_source_node::ConstantSourceNode;
use crate::context::{AudioContextOptions, OutputTimestamp, ProcessingState, StateChangeResult};
use crate::convolver_node::ConvolverNode;
use crate::delay_node::DelayNode;
use crate::dynamics_compressor_node::DynamicsCompressorNode;
use crate::gain_node::GainNode;
use crate::graph::{AudioGraph, InputPort, NodeId, OutputPort, PortId};
use crate::iir_filter_node::IIRFilterNode;
use crate::media_element_source_node::MediaElementSourceNode;
use crate::media_stream_destination_node::MediaStreamDestinationNode;
use crate::media_stream_source_node::MediaStreamSourceNode;
use crate::offline_sink::OfflineAudioSink;
use crate::oscillator_node::OscillatorNode;
use crate::panner_node::PannerNode;
use crate::script_processor_node::ScriptProcessorNode;
use crate::sink::{AudioOutputDevice, AudioSink, AudioSinkError};
use crate::stereo_panner::StereoPannerNode;
use crate::wave_shaper_node::WaveShaperNode;
use crate::{AudioBackend, AudioStreamReader};

pub type SinkEosCallback = Box<dyn Fn(Box<dyn AsRef<[f32]>>) + Send + Sync + 'static>;

/// Called with the frame at which an offline context suspended rendering.
pub type OfflineSuspendCallback = Box<dyn Fn(usize) + Send + Sync + 'static>;
pub type WorkletQuantumEndCallback = Box<dyn Fn() + Send>;

#[derive(MallocSizeOf)]
pub enum AudioRenderThreadMsg {
    CreateNode(AudioNodeInit, Sender<Option<NodeId>>, ChannelInfo),
    ConnectPorts(PortId<OutputPort>, PortId<InputPort>),
    MessageNode(NodeId, AudioNodeMessage),
    Resume(Sender<StateChangeResult>),
    Suspend(Sender<StateChangeResult>),
    Close(Sender<StateChangeResult>),
    SinkNeedData,
    UpdateOutputTimestamp(Sender<()>),
    SelectOutput(AudioOutputDevice, Sender<Result<(), AudioSinkError>>),

    DisconnectAllFrom(NodeId),
    DisconnectOutput(PortId<OutputPort>),
    DisconnectBetween(NodeId, NodeId),
    DisconnectTo(NodeId, PortId<InputPort>),
    DisconnectOutputBetween(PortId<OutputPort>, NodeId),
    DisconnectOutputBetweenTo(PortId<OutputPort>, PortId<InputPort>),

    SetSinkEosCallback(#[ignore_malloc_size_of = "Fn"] SinkEosCallback),

    SetMute(bool),
    SetWorkletQuantumEndCallback(#[ignore_malloc_size_of = "Fn"] WorkletQuantumEndCallback),

    /// Suspend rendering of an offline context once it has rendered up to the given frame.
    ScheduleOfflineSuspend(usize),
    SetOfflineSuspendCallback(#[ignore_malloc_size_of = "Fn"] OfflineSuspendCallback),
}

pub enum Sink {
    RealTime(Box<dyn AudioSink>),
    Offline(OfflineAudioSink),
}

impl AudioSink for Sink {
    fn init(
        &self,
        sample_rate: f32,
        sender: Sender<AudioRenderThreadMsg>,
    ) -> Result<(), AudioSinkError> {
        match *self {
            Sink::RealTime(ref sink) => sink.init(sample_rate, sender),
            Sink::Offline(ref sink) => {
                sink.init(sample_rate, sender).unwrap();
                Ok(())
            },
        }
    }

    fn init_stream(&self, _: u8, _: f32, _: Box<dyn MediaSocket>) -> Result<(), AudioSinkError> {
        unreachable!("Sink should never be used for MediaStreamDestinationNode")
    }

    fn play(&self) -> Result<(), AudioSinkError> {
        match *self {
            Sink::RealTime(ref sink) => sink.play(),
            Sink::Offline(ref sink) => {
                sink.play().unwrap();
                Ok(())
            },
        }
    }

    fn stop(&self) -> Result<(), AudioSinkError> {
        match *self {
            Sink::RealTime(ref sink) => sink.stop(),
            Sink::Offline(ref sink) => {
                sink.stop().unwrap();
                Ok(())
            },
        }
    }

    fn has_enough_data(&self) -> bool {
        match *self {
            Sink::RealTime(ref sink) => sink.has_enough_data(),
            Sink::Offline(ref sink) => sink.has_enough_data(),
        }
    }

    fn push_data(&self, chunk: Chunk) -> Result<(), AudioSinkError> {
        match *self {
            Sink::RealTime(ref sink) => sink.push_data(chunk),
            Sink::Offline(ref sink) => {
                sink.push_data(chunk).unwrap();
                Ok(())
            },
        }
    }

    fn set_eos_callback(
        &self,
        callback: Box<dyn Fn(Box<dyn AsRef<[f32]>>) + Send + Sync + 'static>,
    ) {
        match *self {
            Sink::RealTime(ref sink) => sink.set_eos_callback(callback),
            Sink::Offline(ref sink) => sink.set_eos_callback(callback),
        }
    }
}

pub type ReaderFactoryCallback =
    dyn Fn(MediaStreamId, f32) -> Result<Box<dyn AudioStreamReader + Send>, AudioSinkError>;

pub struct AudioRenderThread {
    pub graph: AudioGraph,
    pub sink: Sink,
    sender: Sender<AudioRenderThreadMsg>,
    pub sink_factory: Box<dyn Fn() -> Result<Box<dyn AudioSink + 'static>, AudioSinkError>>,
    pub reader_factory: Box<ReaderFactoryCallback>,
    pub state: ProcessingState,
    pub sample_rate: f32,
    pub current_time: f64,
    output_timestamp: Arc<Mutex<Option<OutputTimestamp>>>,
    output_time_offset: f64,
    pub current_frame: Tick,
    quantum_size: usize,
    render_frame: Arc<AtomicU64>,
    pub muted: bool,
    worklet_quantum_end: Option<WorkletQuantumEndCallback>,
    /// The frames at which an offline context should suspend, in ascending order.
    pub offline_suspend_frames: std::collections::BTreeSet<usize>,
    pub offline_suspend_callback: Option<OfflineSuspendCallback>,
}

impl AudioRenderThread {
    /// Initializes the AudioRenderThread object
    ///
    /// You must call .event_loop() on this to run it!
    fn prepare_thread<B: AudioBackend>(
        sender: Sender<AudioRenderThreadMsg>,
        sample_rate: f32,
        graph: AudioGraph,
        options: AudioContextOptions,
        output_timestamp: Arc<Mutex<Option<OutputTimestamp>>>,
        render_frame: Arc<AtomicU64>,
    ) -> Result<Self, AudioSinkError> {
        let quantum_size = options.quantum_size();
        let sink_factory = Box::new(|| B::make_sink().map(|s| Box::new(s) as Box<dyn AudioSink>));
        let reader_factory =
            Box::new(move |id, sample_rate| B::make_streamreader(id, sample_rate, quantum_size));
        let sink = match options {
            AudioContextOptions::RealTimeAudioContext(_) => Sink::RealTime(sink_factory()?),
            AudioContextOptions::OfflineAudioContext(options) => Sink::Offline(
                OfflineAudioSink::new(options.channels as usize, options.length, quantum_size),
            ),
        };

        sink.init(sample_rate, sender.clone())?;

        Ok(Self {
            graph,
            sink,
            sender,
            sink_factory,
            reader_factory,
            state: ProcessingState::Suspended,
            sample_rate,
            current_time: 0.,
            output_timestamp,
            output_time_offset: 0.,
            current_frame: Tick(0),
            quantum_size,
            render_frame,
            muted: false,
            worklet_quantum_end: None,
            offline_suspend_frames: Default::default(),
            offline_suspend_callback: None,
        })
    }

    /// Start the audio render thread
    ///
    /// In case something fails, it will instead start a thread with a dummy backend
    #[expect(clippy::too_many_arguments)]
    pub fn start<B: AudioBackend>(
        event_queue: Receiver<AudioRenderThreadMsg>,
        sender: Sender<AudioRenderThreadMsg>,
        sample_rate: f32,
        graph: AudioGraph,
        options: AudioContextOptions,
        init_sender: Sender<Result<(), AudioSinkError>>,
        output_timestamp: Arc<Mutex<Option<OutputTimestamp>>>,
        render_frame: Arc<AtomicU64>,
    ) {
        let mut thread = match Self::prepare_thread::<B>(
            sender,
            sample_rate,
            graph,
            options,
            output_timestamp,
            render_frame,
        ) {
            Ok(thread) => {
                let _ = init_sender.send(Ok(()));
                thread
            },
            Err(e) => {
                let _ = init_sender.send(Err(e));
                return;
            },
        };

        thread.event_loop(event_queue);
    }

    make_render_thread_state_change!(resume, Running, play);

    make_render_thread_state_change!(suspend, Suspended, stop);

    fn create_node(&mut self, node_type: AudioNodeInit, ch: ChannelInfo) -> Option<NodeId> {
        let mut needs_listener = false;
        let mut is_dest = false;
        let node: Box<dyn AudioNodeEngine> = match node_type {
            AudioNodeInit::AudioWorkletNode(options) => {
                Box::new(AudioWorkletNode::new(ch, options))
            },
            AudioNodeInit::AnalyserNode(sender) => Box::new(AnalyserNode::new(sender, ch)),
            AudioNodeInit::AudioBufferSourceNode(options) => {
                Box::new(AudioBufferSourceNode::new(options, ch))
            },
            AudioNodeInit::BiquadFilterNode(options) => {
                Box::new(BiquadFilterNode::new(options, ch, self.sample_rate))
            },
            AudioNodeInit::DelayNode(options) => Box::new(DelayNode::new(options, ch)),
            AudioNodeInit::DynamicsCompressorNode(options) => {
                Box::new(DynamicsCompressorNode::new(options, ch, self.sample_rate))
            },
            AudioNodeInit::GainNode(options) => Box::new(GainNode::new(options, ch)),
            AudioNodeInit::StereoPannerNode(options) => {
                Box::new(StereoPannerNode::new(options, ch))
            },
            AudioNodeInit::PannerNode(options) => {
                needs_listener = true;
                Box::new(PannerNode::new(options, ch))
            },
            AudioNodeInit::MediaStreamSourceNode(id) => {
                let reader = (self.reader_factory)(id, self.sample_rate);
                Box::new(MediaStreamSourceNode::new(reader.ok()?, ch))
            },
            AudioNodeInit::OscillatorNode(options) => Box::new(OscillatorNode::new(options, ch)),
            AudioNodeInit::ChannelMergerNode(options) => {
                Box::new(ChannelMergerNode::new(options, ch))
            },
            AudioNodeInit::ConstantSourceNode(options) => {
                Box::new(ConstantSourceNode::new(options, ch))
            },
            AudioNodeInit::ConvolverNode(options) => Box::new(ConvolverNode::new(options, ch)),
            AudioNodeInit::MediaStreamDestinationNode(socket) => {
                is_dest = true;
                Box::new(MediaStreamDestinationNode::new(
                    socket,
                    self.sample_rate,
                    (self.sink_factory)().unwrap(),
                    ch,
                ))
            },
            AudioNodeInit::ScriptProcessorNode(options) => {
                Box::new(ScriptProcessorNode::new(ch, options, self.sender.clone()))
            },
            AudioNodeInit::ChannelSplitterNode => Box::new(ChannelSplitterNode::new(ch)),
            AudioNodeInit::WaveShaperNode(options) => Box::new(WaveShaperNode::new(options, ch)),
            AudioNodeInit::MediaElementSourceNode => {
                Box::new(MediaElementSourceNode::new(ch, self.sample_rate))
            },
            AudioNodeInit::IIRFilterNode(options) => Box::new(IIRFilterNode::new(options, ch)),
            _ => unimplemented!(),
        };
        let id = self.graph.add_node(node);
        if needs_listener {
            let listener = self.graph.listener_id().output(0);
            self.graph.add_edge(listener, id.listener());
        }
        if is_dest {
            self.graph.add_extra_dest(id);
        }
        Some(id)
    }

    fn connect_ports(&mut self, output: PortId<OutputPort>, input: PortId<InputPort>) {
        self.graph.add_edge(output, input)
    }

    fn process(&mut self) -> Chunk {
        if self.muted {
            return Chunk::explicit_silence(self.quantum_size);
        }

        let info = BlockInfo {
            sample_rate: self.sample_rate,
            frame: self.current_frame,
            frames: self.quantum_size,
            time: self.current_time,
        };
        self.graph.process(&info)
    }

    fn set_mute(&mut self, val: bool) {
        self.muted = val;
    }

    fn select_output(&mut self, device: AudioOutputDevice) -> Result<(), AudioSinkError> {
        let Sink::RealTime(current) = &self.sink else {
            return Err(AudioSinkError::DeviceNotFound);
        };
        let replacement = (self.sink_factory)()?;
        replacement.configure_output(device)?;
        replacement.init(self.sample_rate, self.sender.clone())?;

        if self.state == ProcessingState::Running {
            current.stop()?;
            if let Err(error) = replacement.play() {
                let _ = current.play();
                return Err(error);
            }
        }

        // New sinks start their local timestamp at zero. Keep their positions
        // in the time coordinate system of the existing render graph.
        self.output_time_offset = self.current_time;
        self.sink = Sink::RealTime(replacement);
        Ok(())
    }

    fn update_output_timestamp(&self) {
        if self.state != ProcessingState::Running || self.current_frame == Tick(0) {
            return;
        }
        let Sink::RealTime(sink) = &self.sink else {
            return;
        };
        let Some(position) = sink.output_position() else {
            return;
        };
        let position = (self.output_time_offset + position).min(self.current_time);
        let mut last_timestamp = self.output_timestamp.lock().unwrap();
        if last_timestamp.is_none_or(|timestamp| position > timestamp.context_time) {
            *last_timestamp = Some(OutputTimestamp {
                context_time: position,
                sampled_at: CrossProcessInstant::now(),
            });
        }
    }

    fn event_loop(&mut self, event_queue: Receiver<AudioRenderThreadMsg>) {
        let sample_rate = self.sample_rate;
        let handle_msg = move |context: &mut Self, msg: AudioRenderThreadMsg| -> bool {
            let mut break_loop = false;
            match msg {
                AudioRenderThreadMsg::CreateNode(node_type, tx, ch) => {
                    let _ = tx.send(context.create_node(node_type, ch));
                },
                AudioRenderThreadMsg::ConnectPorts(output, input) => {
                    context.connect_ports(output, input);
                },
                AudioRenderThreadMsg::Resume(tx) => {
                    let _ = tx.send(context.resume());
                },
                AudioRenderThreadMsg::Suspend(tx) => {
                    context.update_output_timestamp();
                    let _ = tx.send(context.suspend());
                },
                AudioRenderThreadMsg::Close(tx) => {
                    context.update_output_timestamp();
                    let _ = tx.send(context.suspend());
                    break_loop = true;
                },
                AudioRenderThreadMsg::UpdateOutputTimestamp(tx) => {
                    context.update_output_timestamp();
                    let _ = tx.send(());
                },
                AudioRenderThreadMsg::SelectOutput(device, tx) => {
                    let _ = tx.send(context.select_output(device));
                },
                AudioRenderThreadMsg::MessageNode(id, msg) => {
                    context.graph.node_mut(id).message(msg, sample_rate)
                },
                AudioRenderThreadMsg::SinkNeedData => {
                    // Do nothing. This will simply unblock the thread so we
                    // can restart the non-blocking event loop.
                },
                AudioRenderThreadMsg::DisconnectAllFrom(id) => {
                    context.graph.disconnect_all_from(id)
                },
                AudioRenderThreadMsg::DisconnectOutput(out) => context.graph.disconnect_output(out),
                AudioRenderThreadMsg::DisconnectBetween(from, to) => {
                    context.graph.disconnect_between(from, to)
                },
                AudioRenderThreadMsg::DisconnectTo(from, to) => {
                    context.graph.disconnect_to(from, to)
                },
                AudioRenderThreadMsg::DisconnectOutputBetween(from, to) => {
                    context.graph.disconnect_output_between(from, to)
                },
                AudioRenderThreadMsg::DisconnectOutputBetweenTo(from, to) => {
                    context.graph.disconnect_output_between_to(from, to)
                },
                AudioRenderThreadMsg::SetSinkEosCallback(callback) => {
                    context.sink.set_eos_callback(callback);
                },
                AudioRenderThreadMsg::SetWorkletQuantumEndCallback(callback) => {
                    context.worklet_quantum_end = Some(callback);
                },
                AudioRenderThreadMsg::SetMute(val) => {
                    context.set_mute(val);
                },
                AudioRenderThreadMsg::ScheduleOfflineSuspend(frame) => {
                    context.offline_suspend_frames.insert(frame);
                },
                AudioRenderThreadMsg::SetOfflineSuspendCallback(callback) => {
                    context.offline_suspend_callback = Some(callback);
                },
            };

            break_loop
        };

        loop {
            if self.sink.has_enough_data() ||
                self.state == ProcessingState::Suspended ||
                (matches!(self.sink, Sink::Offline(_)) && self.graph.waiting_for_scripts())
            {
                // If we are not processing audio or
                // if we have already pushed enough data into the audio sink
                // we wait for messages coming from the control thread or
                // the audio sink. The audio sink will notify whenever it
                // needs more data. Offline rendering also waits for script
                // processing while continuing to handle control messages.
                if event_queue.recv().is_ok_and(|msg| handle_msg(self, msg)) {
                    break;
                }
            } else {
                // If we have not pushed enough data into the audio sink yet,
                // we process the control message queue
                if event_queue
                    .try_recv()
                    .is_ok_and(|msg| handle_msg(self, msg))
                {
                    break;
                }

                if self.state == ProcessingState::Suspended {
                    // Bail out if we just suspended processing.
                    continue;
                }

                // Suspend an offline context when it reaches a scheduled frame.
                let current_frame = self.current_frame.0 as usize;
                if let Some(&frame) = self.offline_suspend_frames.first() &&
                    frame <= current_frame
                {
                    self.offline_suspend_frames.pop_first();
                    self.suspend();
                    if let Some(callback) = &self.offline_suspend_callback {
                        callback(frame);
                    }
                    continue;
                }

                // push into the audio sink the result of processing a
                // render quantum.
                let data = self.process();
                if self.sink.push_data(data).is_ok() {
                    // increment current frame by the render quantum size.
                    self.current_frame += Tick(self.quantum_size as u64);
                    self.current_time = self.current_frame / self.sample_rate as f64;
                    self.render_frame
                        .store(self.current_frame.0, Ordering::Relaxed);
                } else {
                    eprintln!("Could not push data to audio sink");
                }
                if let Some(checkpoint) = &self.worklet_quantum_end {
                    checkpoint();
                }
            }
        }
    }
}
