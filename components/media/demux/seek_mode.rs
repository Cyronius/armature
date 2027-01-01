/*
 * Copyright (c) 2026-present, the Ladybird developers.
 * Copyright (c) 2025, Gregory Bertilson <gregory@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibMedia/Rust/src/seek_mode.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SeekMode {
    Accurate,
    ApproximateForSpeed,
    FastBefore,
    FastAfter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SeekDecision {
    Seek,
    // Nothing is seekable, so the playback position stays where it is.
    Skip,
}

pub const fn seek_mode_to_string(seek_mode: SeekMode) -> &'static str {
    match seek_mode {
        SeekMode::Accurate => "Accurate",
        SeekMode::ApproximateForSpeed => "ApproximateForSpeed",
        SeekMode::FastBefore => "FastBefore",
        SeekMode::FastAfter => "FastAfter",
    }
}

impl fmt::Display for SeekMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(seek_mode_to_string(*self))
    }
}
