/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibMedia/Rust/src/containers/adts/mod.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

use crate::containers::audio_frames::demuxer::AudioFrameDemuxer;

pub mod frame_header;

pub type ADTSDemuxer = AudioFrameDemuxer<frame_header::FrameHeader>;
