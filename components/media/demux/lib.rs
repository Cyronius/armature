/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Readers for media files, and parsers for the data of their codecs. Ported from Ladybird.

pub mod audio_limits;
pub mod channel_map;
pub mod codec_id;
pub mod codec_parameters;
pub mod codecs;
pub mod coded_frame;
pub mod color;
pub mod container_id;
pub mod containers;
pub mod decoder_error;
pub mod demuxer;
pub mod demuxer_registry;
pub mod demuxer_scan_state;
pub mod demuxer_scan_thread;
pub mod error;
pub mod event_loop_handle;
pub mod frame_flags;
pub mod generic_lexer;
pub mod gfx;
pub mod incrementally_populated_stream;
pub mod insertion_ordered_map;
pub mod limits;
pub mod math;
pub mod media_stream;
pub mod readonly_bytes_cursor;
pub mod sample_specification;
pub mod seek_mode;
pub mod strings;
pub mod subsampling;
#[cfg(test)]
mod test_support;
pub mod time;
pub mod time_ranges;
pub mod track;
pub mod track_type;
