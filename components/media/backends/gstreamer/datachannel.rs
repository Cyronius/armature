/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Mutex;

use glib::prelude::*;
use gstreamer_webrtc::{WebRTCDataChannel, WebRTCDataChannelState};
use servo_media_webrtc::thread::InternalEvent;
use servo_media_webrtc::{
    DataChannelEvent, DataChannelId, DataChannelInit, DataChannelMessage, DataChannelState,
    WebRtcController as WebRtcThread, WebRtcError,
};

pub struct GStreamerWebRtcDataChannel {
    channel: WebRTCDataChannel,
    submitted_bytes: u64,
    reported_drained_bytes: u64,
}

impl GStreamerWebRtcDataChannel {
    pub fn new(
        servo_channel_id: &DataChannelId,
        webrtc: &gstreamer::Element,
        thread: &WebRtcThread,
        init: &DataChannelInit,
    ) -> Result<Self, String> {
        let label = &init.label;
        if label.contains('\0') || init.protocol.contains('\0') {
            return Err(
                "The media backend cannot represent a NUL in a channel label or protocol"
                    .to_owned(),
            );
        }
        let mut init_struct = gstreamer::Structure::builder("options")
            .field("ordered", init.ordered)
            .field("protocol", &init.protocol)
            .field("negotiated", init.negotiated)
            .build();

        if let Some(max_packet_life_time) = init.max_packet_life_time {
            init_struct.set_value(
                "max-packet-lifetime",
                i32::from(max_packet_life_time).to_send_value(),
            );
        }

        if let Some(max_retransmits) = init.max_retransmits {
            init_struct.set_value(
                "max-retransmits",
                i32::from(max_retransmits).to_send_value(),
            );
        }

        if let Some(id) = init.id {
            init_struct.set_value("id", i32::from(id).to_send_value());
        }

        let channel = webrtc
            .emit_by_name::<Option<WebRTCDataChannel>>(
                "create-data-channel",
                &[&label, &init_struct],
            )
            .ok_or_else(|| "GStreamer refused to create the data channel".to_owned())?;

        GStreamerWebRtcDataChannel::from(servo_channel_id, channel, thread)
    }

    pub fn from(
        id: &DataChannelId,
        channel: WebRTCDataChannel,
        thread: &WebRtcThread,
    ) -> Result<Self, String> {
        let id_ = *id;
        let thread_ = Mutex::new(thread.clone());
        channel.connect_on_open(move |channel| {
            thread_
                .lock()
                .unwrap()
                .internal_event(InternalEvent::OnDataChannelEvent(
                    id_,
                    DataChannelEvent::Open(channel.id().try_into().ok()),
                ));
        });

        let id_ = *id;
        let thread_ = Mutex::new(thread.clone());
        channel.connect_on_close(move |_| {
            thread_
                .lock()
                .unwrap()
                .internal_event(InternalEvent::OnDataChannelEvent(
                    id_,
                    DataChannelEvent::Close,
                ));
        });

        let id_ = *id;
        let thread_ = Mutex::new(thread.clone());
        channel.connect_on_error(move |_, error| {
            thread_
                .lock()
                .unwrap()
                .internal_event(InternalEvent::OnDataChannelEvent(
                    id_,
                    DataChannelEvent::Error(WebRtcError::Backend(error.to_string())),
                ));
        });

        let id_ = *id;
        let thread_ = Mutex::new(thread.clone());
        channel.connect_on_message_string(move |_, message| {
            // GStreamer signals the empty string and binary PPIDs with null data.
            let message = message.unwrap_or_default().to_owned();
            thread_
                .lock()
                .unwrap()
                .internal_event(InternalEvent::OnDataChannelEvent(
                    id_,
                    DataChannelEvent::OnMessage(DataChannelMessage::Text(message)),
                ));
        });

        let id_ = *id;
        let thread_ = Mutex::new(thread.clone());
        channel.connect_on_message_data(move |_, message| {
            let message = message.map_or_else(Vec::new, |bytes| bytes.to_vec());
            thread_
                .lock()
                .unwrap()
                .internal_event(InternalEvent::OnDataChannelEvent(
                    id_,
                    DataChannelEvent::OnMessage(DataChannelMessage::Binary(message)),
                ));
        });

        let id_ = *id;
        let thread_ = Mutex::new(thread.clone());
        channel.connect_ready_state_notify(move |channel| {
            let ready_state = channel.ready_state();
            let ready_state = match ready_state {
                WebRTCDataChannelState::Connecting => DataChannelState::Connecting,
                WebRTCDataChannelState::Open => DataChannelState::Open,
                WebRTCDataChannelState::Closing => DataChannelState::Closing,
                WebRTCDataChannelState::Closed => DataChannelState::Closed,
                WebRTCDataChannelState::__Unknown(state) => DataChannelState::__Unknown(state),
                _ => return,
            };
            thread_
                .lock()
                .unwrap()
                .internal_event(InternalEvent::OnDataChannelEvent(
                    id_,
                    DataChannelEvent::StateChange(ready_state),
                ));
        });

        let channel_id = *id;
        let controller = Mutex::new(thread.clone());
        channel.connect_buffered_amount_notify(move |_| {
            controller
                .lock()
                .unwrap()
                .internal_event(InternalEvent::DataChannelBufferChanged(channel_id));
        });

        Ok(Self {
            channel,
            submitted_bytes: 0,
            reported_drained_bytes: 0,
        })
    }

    pub fn configuration(&self) -> DataChannelInit {
        DataChannelInit {
            label: self
                .channel
                .label()
                .map_or_else(String::new, |label| label.to_string()),
            ordered: self.channel.is_ordered(),
            max_packet_life_time: self.channel.max_packet_lifetime().try_into().ok(),
            max_retransmits: self.channel.max_retransmits().try_into().ok(),
            protocol: self
                .channel
                .protocol()
                .map_or_else(String::new, |protocol| protocol.to_string()),
            negotiated: self.channel.is_negotiated(),
            id: self.channel.id().try_into().ok(),
        }
    }

    pub fn send(&mut self, message: &DataChannelMessage) {
        self.submitted_bytes += message.byte_len();
        match message {
            DataChannelMessage::Text(text) => {
                self.channel
                    .send_string((!text.is_empty()).then_some(text.as_str()));
            },
            DataChannelMessage::Binary(data) => {
                let bytes = (!data.is_empty()).then(|| glib::Bytes::from(data.as_slice()));
                self.channel.send_data(bytes.as_ref());
            },
        }
    }

    pub fn update_drained_bytes(&mut self) -> Option<u64> {
        let drained_bytes = self
            .submitted_bytes
            .saturating_sub(self.channel.buffered_amount());
        if drained_bytes <= self.reported_drained_bytes {
            return None;
        }
        self.reported_drained_bytes = drained_bytes;
        Some(drained_bytes)
    }

    pub fn close(&self) {
        self.channel.close()
    }
}
