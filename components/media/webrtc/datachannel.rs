/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use uuid::Uuid;

use crate::WebRtcError;

pub type DataChannelId = usize;

#[derive(Debug)]
pub enum DataChannelMessage {
    Text(String),
    Binary(Vec<u8>),
}

impl DataChannelMessage {
    pub fn byte_len(&self) -> u64 {
        match self {
            Self::Text(text) => text.len() as u64,
            Self::Binary(data) => data.len() as u64,
        }
    }
}

#[derive(Debug)]
pub enum DataChannelState {
    Connecting,
    Open,
    Closing,
    Closed,
    __Unknown(i32),
}

pub enum DataChannelEvent {
    NewChannel(DataChannelInit),
    Open(Option<u16>),
    Close,
    Error(WebRtcError),
    OnMessage(DataChannelMessage),
    StateChange(DataChannelState),
    DrainedBytes(u64),
}

// https://www.w3.org/TR/webrtc/#dom-rtcdatachannelinit
// plus `label`
#[derive(Clone)]
pub struct DataChannelInit {
    pub label: String,
    pub ordered: bool,
    pub max_packet_life_time: Option<u16>,
    pub max_retransmits: Option<u16>,
    pub protocol: String,
    pub negotiated: bool,
    pub id: Option<u16>,
}

impl Default for DataChannelInit {
    fn default() -> DataChannelInit {
        DataChannelInit {
            label: Uuid::new_v4().to_string(),
            ordered: true,
            max_packet_life_time: None,
            max_retransmits: None,
            protocol: String::new(),
            negotiated: false,
            id: None,
        }
    }
}
