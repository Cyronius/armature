/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod capture;
pub mod device_monitor;
pub mod registry;

use std::any::Any;
use std::sync::Arc;

use malloc_size_of_derive::MallocSizeOf;
pub use registry::*;

/// A single live video frame (tightly packed RGBA) from a capture or
/// remote-receive stream. `sequence` increments per frame.
pub struct LiveVideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<[u8]>,
    pub sequence: u64,
}

pub trait MediaStream: Any + Send {
    fn as_any(&self) -> &dyn Any;
    fn as_mut_any(&mut self) -> &mut dyn Any;
    fn set_id(&mut self, id: registry::MediaStreamId);
    fn ty(&self) -> MediaStreamType;
    /// Latest live video frame, if this stream produces them.
    fn latest_video_frame(&self) -> Option<LiveVideoFrame> {
        None
    }
    /// Pull `frames` of live audio at `sample_rate` (interleaved f32 in
    /// the stream's native channel layout), consuming from the capture
    /// buffer. Returns `None` for streams without live audio.
    fn pull_live_audio(&self, _frames: usize, _sample_rate: f32) -> Option<Vec<f32>> {
        None
    }
    fn capture_settings(&self) -> capture::CaptureSettings {
        capture::CaptureSettings::default()
    }
}

/// A MediaSocket is a way for a backend to represent a
/// yet-to-be-connected source side of a MediaStream
pub trait MediaSocket: Any + Send {
    fn as_any(&self) -> &dyn Any;
}

/// An application-provided live video source with tightly packed RGBA frames.
pub trait VideoFrameSource: Send {
    fn push_frame(&self, width: u32, height: u32, rgba: Arc<[u8]>) -> bool;
}

/// This isn't part of the webrtc spec; it's a leaky abstaction while media streams
/// are under development and example consumers need to be able to inspect them.
pub trait MediaOutput: Send {
    fn add_stream(&mut self, stream: &registry::MediaStreamId);
}

#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub enum MediaStreamType {
    Video,
    Audio,
}
