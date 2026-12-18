/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ops::Range;

#[derive(Clone, Copy, Debug)]
pub enum MediaSourceError {
    InvalidState,
    Type,
    NotSupported,
    NotFound,
    QuotaExceeded,
}

#[derive(Clone, Copy, Debug)]
pub enum EndOfStreamError {
    None,
    Network,
    Decode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AppendMode {
    Segments,
    Sequence,
}

#[derive(Clone, Copy, Debug)]
pub enum SourceBufferEvent {
    UpdateStart,
    Update,
    Error,
    Abort,
    UpdateEnd,
}

pub trait MediaSource: Send + Sync {
    fn add_source_buffer(&self, mime: &str) -> Result<Box<dyn SourceBuffer>, MediaSourceError>;
    fn remove_source_buffer(&self, buffer: &dyn SourceBuffer) -> Result<(), MediaSourceError>;
    fn detach(&self);
    fn duration(&self) -> f64;
    fn set_duration(&self, duration: f64) -> Result<(), MediaSourceError>;
    fn end_of_stream(&self, error: EndOfStreamError) -> Result<(), MediaSourceError>;
    fn set_live_seekable_range(&self, range: Option<Range<f64>>) -> Result<(), MediaSourceError>;
    fn as_any(&self) -> &dyn std::any::Any;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AppendResult {
    Pending,
    StagedInitialization,
}

pub trait SourceBuffer: Send + Sync {
    fn set_event_handler(&self, handler: Box<dyn Fn(SourceBufferEvent) + Send + Sync>);
    fn buffered(&self) -> Result<Vec<Range<f64>>, MediaSourceError>;
    fn append(&self, data: Vec<u8>) -> Result<AppendResult, MediaSourceError>;
    fn remove(&self, range: Range<f64>) -> Result<(), MediaSourceError>;
    fn abort(&self) -> Result<(), MediaSourceError>;
    fn change_type(&self, mime: &str) -> Result<(), MediaSourceError>;
    fn mode(&self) -> AppendMode;
    fn set_mode(&self, mode: AppendMode) -> Result<(), MediaSourceError>;
    fn timestamp_offset(&self) -> f64;
    fn set_timestamp_offset(&self, seconds: f64) -> Result<(), MediaSourceError>;
    fn append_window_start(&self) -> f64;
    fn set_append_window_start(&self, seconds: f64) -> Result<(), MediaSourceError>;
    fn append_window_end(&self) -> f64;
    fn set_append_window_end(&self, seconds: f64) -> Result<(), MediaSourceError>;
    fn as_any(&self) -> &dyn std::any::Any;
}
