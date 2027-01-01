/*
 * Copyright (c) 2026-present, the Ladybird developers.
 * Copyright (c) 2022, Gregory Bertilson <zaggy1024@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibMedia/Rust/src/track.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

use std::hash::{Hash, Hasher};

use crate::codec_id::CodecID;
use crate::codec_parameters::ParsedCodec;
use crate::color::color_metadata::ColorMetadata;
use crate::sample_specification::SampleSpecification;
use crate::strings::Utf16String;
use crate::track_type::TrackType;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VideoData {
    pub pixel_width: u64,
    pub pixel_height: u64,
    pub color_metadata: ColorMetadata,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioData {
    pub sample_specification: SampleSpecification,
}

// Derived from the "kind" attributes in:
// https://dev.w3.org/html5/html-sourcing-inband-tracks/
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    None,
    Alternative,
    Captions,
    Descriptions,
    Main,
    MainDesc,
    Metadata,
    Sign,
    Subtitles,
    Translation,
    Commentary,
}

#[derive(Clone, Copy, Debug)]
enum TrackData {
    None,
    Video(VideoData),
    Audio(AudioData),
}

#[derive(Clone, Debug)]
pub struct Track {
    parsed_codec: ParsedCodec,
    r#type: TrackType,
    kind: Kind,
    identifier: usize,
    label: Utf16String,
    language: Utf16String,
    track_data: TrackData,
}

impl Track {
    pub fn new(
        r#type: TrackType,
        identifier: usize,
        kind: Kind,
        label: Utf16String,
        language: Utf16String,
    ) -> Self {
        let mut track = Self {
            parsed_codec: ParsedCodec::new(CodecID::Unknown),
            r#type,
            kind,
            identifier,
            label,
            language,
            track_data: TrackData::None,
        };
        match track.r#type {
            TrackType::Video => {
                track.track_data = TrackData::Video(VideoData::default());
            },
            TrackType::Audio => {
                track.track_data = TrackData::Audio(AudioData::default());
            },
            _ => {},
        }
        track
    }

    pub fn parsed_codec(&self) -> &ParsedCodec {
        &self.parsed_codec
    }

    pub fn set_parsed_codec(&mut self, parsed_codec: ParsedCodec) {
        self.parsed_codec = parsed_codec;
    }

    pub fn r#type(&self) -> TrackType {
        self.r#type
    }

    pub fn identifier(&self) -> usize {
        self.identifier
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn label(&self) -> &Utf16String {
        &self.label
    }

    pub fn language(&self) -> &Utf16String {
        &self.language
    }

    pub fn set_video_data(&mut self, data: VideoData) {
        assert!(self.r#type == TrackType::Video);
        self.track_data = TrackData::Video(data);
    }

    pub fn video_data(&self) -> &VideoData {
        assert!(self.r#type == TrackType::Video);
        match &self.track_data {
            TrackData::Video(video) => video,
            _ => unreachable!(),
        }
    }

    pub fn set_audio_data(&mut self, data: AudioData) {
        assert!(self.r#type == TrackType::Audio);
        self.track_data = TrackData::Audio(data);
    }

    pub fn audio_data(&self) -> &AudioData {
        assert!(self.r#type == TrackType::Audio);
        match &self.track_data {
            TrackData::Audio(audio) => audio,
            _ => unreachable!(),
        }
    }
}

impl PartialEq for Track {
    fn eq(&self, other: &Self) -> bool {
        self.r#type == other.r#type && self.identifier == other.identifier
    }
}

impl Eq for Track {}

impl Hash for Track {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.r#type as u32).hash(state);
        (self.identifier as u32).hash(state);
    }
}

pub const fn track_kind_to_string(kind: Kind) -> &'static str {
    match kind {
        Kind::None => "",
        Kind::Alternative => "alternative",
        Kind::Captions => "captions",
        Kind::Descriptions => "descriptions",
        Kind::Main => "main",
        Kind::MainDesc => "maindesc",
        Kind::Metadata => "metadata",
        Kind::Sign => "sign",
        Kind::Subtitles => "subtitles",
        Kind::Translation => "translation",
        Kind::Commentary => "commentary",
    }
}

#[cfg(test)]
mod tests;
