/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibMedia/Rust/src/track/tests.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

use std::collections::hash_map::DefaultHasher;

use super::*;
use crate::channel_map::ChannelMap;
use crate::color::coding_independent_code_points::{
    CodingIndependentCodePoints, ColorPrimaries, MatrixCoefficients, TransferCharacteristics,
    VideoFullRangeFlag,
};

fn video_track() -> Track {
    let mut track = Track::new(
        TrackType::Video,
        3,
        Kind::Main,
        Utf16String::from("Main"),
        Utf16String::from("en"),
    );
    track.set_video_data(VideoData {
        pixel_width: 1920,
        pixel_height: 1080,
        color_metadata: ColorMetadata {
            cicp: CodingIndependentCodePoints::new(
                ColorPrimaries::BT709,
                TransferCharacteristics::BT709,
                MatrixCoefficients::BT709,
                VideoFullRangeFlag::Full,
            ),
            ..ColorMetadata::default()
        },
    });
    track
}

fn audio_track() -> Track {
    let mut track = Track::new(
        TrackType::Audio,
        5,
        Kind::Commentary,
        Utf16String::from(""),
        Utf16String::from("fr"),
    );
    track.set_audio_data(AudioData {
        sample_specification: SampleSpecification::new(48000, ChannelMap::stereo()),
    });
    track
}

fn hash_of(track: &Track) -> u64 {
    let mut hasher = DefaultHasher::new();
    track.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn tracks_are_equal_by_type_and_identifier() {
    let track = video_track();
    let same = Track::new(
        TrackType::Video,
        3,
        Kind::Alternative,
        Utf16String::from("Other"),
        Utf16String::from("de"),
    );
    assert_eq!(track, same);
    assert_eq!(hash_of(&track), hash_of(&same));
    assert_ne!(
        track,
        Track::new(
            TrackType::Video,
            4,
            Kind::Main,
            Utf16String::from("Main"),
            Utf16String::from("en")
        )
    );
    assert_ne!(
        track,
        Track::new(
            TrackType::Audio,
            3,
            Kind::Main,
            Utf16String::from("Main"),
            Utf16String::from("en")
        )
    );
}

#[test]
fn new_tracks_have_empty_data_of_their_type() {
    let track = Track::new(
        TrackType::Video,
        0,
        Kind::None,
        Utf16String::default(),
        Utf16String::default(),
    );
    assert_eq!(track.video_data(), &VideoData::default());
    assert_eq!(track.parsed_codec(), &ParsedCodec::new(CodecID::Unknown));
    let track = Track::new(
        TrackType::Audio,
        0,
        Kind::None,
        Utf16String::default(),
        Utf16String::default(),
    );
    assert_eq!(track.audio_data(), &AudioData::default());
}

#[test]
#[should_panic(expected = "assertion failed: self.r#type == TrackType::Video")]
fn audio_tracks_have_no_video_data() {
    audio_track().video_data();
}

#[test]
#[should_panic(expected = "assertion failed: self.r#type == TrackType::Audio")]
fn video_tracks_have_no_audio_data() {
    video_track().audio_data();
}

#[test]
fn track_kinds_are_named_by_their_attribute_values() {
    let names = [
        (Kind::None, ""),
        (Kind::Alternative, "alternative"),
        (Kind::Captions, "captions"),
        (Kind::Descriptions, "descriptions"),
        (Kind::Main, "main"),
        (Kind::MainDesc, "maindesc"),
        (Kind::Metadata, "metadata"),
        (Kind::Sign, "sign"),
        (Kind::Subtitles, "subtitles"),
        (Kind::Translation, "translation"),
        (Kind::Commentary, "commentary"),
    ];
    for (kind, name) in names {
        assert_eq!(track_kind_to_string(kind), name);
    }
}
