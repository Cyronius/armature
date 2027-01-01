/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Answers which types play, and decodes whole sound files for Web Audio.

use std::sync::Arc;

use servo_media_demux::codec_id::CodecID;
use servo_media_demux::codec_parameters::{ParsedCodec, parse_codec_parameters_string};
use servo_media_demux::container_id::{ContainerID, container_mime_type_from_mime_type};
use servo_media_demux::decoder_error::DecoderErrorCategory;
use servo_media_demux::demuxer_registry::{
    create_demuxer, is_codec_supported_in_file_container, is_supported_file_container,
};
use servo_media_demux::incrementally_populated_stream::IncrementallyPopulatedStream;
use servo_media_demux::media_stream::MediaStream;
use servo_media_demux::time::Duration;
use servo_media_demux::track_type::TrackType;

use crate::decoder::{Sound, SoundDecoder, TrackFormat, is_supported};
use crate::sound::{Converter, OutputFormat};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    No,
    Maybe,
    Probably,
}

/// <https://html.spec.whatwg.org/multipage/#dom-navigator-canplaytype>
pub fn can_play_type(media_type: &str) -> Answer {
    let mut parts = media_type.splitn(2, ';');
    let essence = parts.next().unwrap_or_default().trim().to_ascii_lowercase();
    let Some((kind, subtype)) = essence.split_once('/') else {
        return Answer::No;
    };
    let Some(container) = container_mime_type_from_mime_type(kind, subtype) else {
        return Answer::No;
    };
    if !is_supported_file_container(container) {
        return Answer::No;
    }
    let codecs: Vec<&str> = codecs_parameter(parts.next().unwrap_or_default())
        .split(',')
        .map(str::trim)
        .filter(|codec| !codec.is_empty())
        .collect();
    if codecs.is_empty() {
        return Answer::Maybe;
    }
    let all_play = codecs.iter().all(|codec| {
        // The format numbers of RFC 2361: integer, float, A-law and mu-law samples.
        if container.container_id == ContainerID::WAV && matches!(*codec, "1" | "3" | "6" | "7") {
            return true;
        }
        parse_codec_parameters_string(codec).is_some_and(|codec| {
            is_codec_supported_in_file_container(container, codec.codec_id()) &&
                has_supported_profile(&codec) &&
                is_supported(codec.codec_id())
        })
    });
    if all_play {
        Answer::Probably
    } else {
        Answer::No
    }
}

fn codecs_parameter(parameters: &str) -> &str {
    let mut rest = parameters;
    loop {
        let Some((name, after)) = rest.split_once('=') else {
            return "";
        };
        let after = after.trim_start();
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"').unwrap_or((quoted, "")),
            None => after.split_once(';').unwrap_or((after, "")),
        };
        let name = name.trim_matches(|letter: char| letter == ';' || letter.is_whitespace());
        if name.eq_ignore_ascii_case("codecs") {
            return value;
        }
        rest = next;
    }
}

/// The decoders of Windows have no 4:2:2 and no 4:4:4 colors, and H.264 only with 8 bits.
fn has_supported_profile(codec: &ParsedCodec) -> bool {
    match codec.codec_id() {
        CodecID::H264 => codec
            .h264_parameters()
            .is_none_or(|h264| !matches!(h264.profile_idc, 110 | 122 | 244 | 44)),
        CodecID::H265 => codec
            .h265_parameters()
            .is_none_or(|h265| matches!(h265.profile_idc, 1..=3)),
        CodecID::VP9 => codec
            .vp9_parameters()
            .is_none_or(|vp9| matches!(vp9.profile, 0 | 2) && vp9.bit_depth <= 10),
        CodecID::AV1 => codec.av1_parameters().is_none_or(|av1| av1.profile == 0),
        _ => true,
    }
}

/// Decodes the sound of a file, and returns the samples of each channel.
pub fn decode_sound_file(data: Vec<u8>, rate: Option<u32>) -> Result<(Vec<Vec<f32>>, u32), String> {
    if data.is_empty() {
        return Err("the file is empty".into());
    }
    let stream: Arc<dyn MediaStream> = IncrementallyPopulatedStream::create_from_owned_data(data);
    let demuxer = create_demuxer(&stream).map_err(|error| error.description().to_owned())?;
    let track = demuxer
        .get_preferred_track_for_type(TrackType::Audio)
        .ok()
        .flatten()
        .ok_or("the file has no sound")?;
    let mut reader = demuxer
        .create_context_for_track(&track)
        .map_err(|error| error.description().to_owned())?;
    let format = &track.audio_data().sample_specification;
    let mut decoder = SoundDecoder::new(
        track.parsed_codec().codec_id(),
        TrackFormat {
            rate: format.sample_rate(),
            channels: format.channel_count().into(),
            ..Default::default()
        },
    )?;
    let mut decoded = Collected::default();
    loop {
        match reader.get_next_sample_for_track() {
            Ok(frame) => decoder.send(&frame)?,
            Err(error) if error.category() == DecoderErrorCategory::EndOfStream => break,
            Err(error) => return Err(error.description().to_owned()),
        }
        while let Some(sound) = decoder.receive() {
            decoded.add(sound, rate);
        }
    }
    decoder.finish()?;
    while let Some(sound) = decoder.receive() {
        decoded.add(sound, rate);
    }
    decoded.finish()
}

#[derive(Default)]
struct Collected {
    converter: Option<Converter>,
    samples: Vec<f32>,
    input_rate: u32,
    input_frames: usize,
    end: Duration,
}

impl Collected {
    fn add(&mut self, mut sound: Sound, rate: Option<u32>) {
        let channels = sound.channels as usize;
        // The start of some files is only there to prepare the decoder.
        let early = (-sound.time.to_time_units(1, sound.rate)).max(0) as usize * channels;
        if early >= sound.samples.len() {
            return;
        }
        sound.samples.drain(..early);
        let converter = self.converter.get_or_insert_with(|| {
            Converter::new(OutputFormat {
                rate: rate.unwrap_or(sound.rate),
                channels,
            })
        });
        // Without the times of the file, a small error in them cannot make a hole.
        sound.time = self.end;
        let frames = sound.samples.len() / channels;
        self.end = self.end + Duration::from_time_units(frames as i64, 1, sound.rate);
        self.input_rate = sound.rate;
        self.input_frames += frames;
        self.samples.extend(converter.convert(sound).1);
    }

    fn finish(mut self) -> Result<(Vec<Vec<f32>>, u32), String> {
        let Some(mut converter) = self.converter.take() else {
            return Err("the file has no sound".into());
        };
        let OutputFormat { rate, channels } = converter.format();
        if rate != self.input_rate {
            // The resampler still holds the last samples.
            let silence = Sound {
                time: self.end,
                rate: self.input_rate,
                channels: channels as u32,
                samples: vec![0.0; 256 * channels],
            };
            self.samples.extend(converter.convert(silence).1);
            let frames = (self.input_frames as u64 * u64::from(rate))
                .div_ceil(u64::from(self.input_rate)) as usize;
            self.samples.resize(frames * channels, 0.0);
        }
        let planes = (0..channels)
            .map(|channel| {
                self.samples
                    .iter()
                    .skip(channel)
                    .step_by(channels)
                    .copied()
                    .collect()
            })
            .collect();
        Ok((planes, rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answers_follow_the_container_and_the_codecs() {
        use Answer::*;
        for (media_type, answer) in [
            ("video/mp4", Maybe),
            ("video/mp4;", Maybe),
            ("video/mp4;codecs", Maybe),
            ("video/mp4;codecs=", Maybe),
            ("VIDEO/MP4; codecs=\"avc1.42E01E, mp4a.40.2\"", Probably),
            ("video/mp4; foo=bar; codecs=avc1.42E01E", Probably),
            ("video/mp4; codecs=\"avc1.6E0028\"", No), // 10 bits
            ("video/mp4; codecs=\"bogus\"", No),
            ("video/mp4; codecs=\"avc1.42E01E, bogus\"", No),
            ("video/mp4; codecs=\"theora\"", No),
            ("audio/mp4; codecs=\"mp4a.40.2\"", Probably),
            ("audio/mp4; codecs=\"avc1.42E01E\"", No),
            ("video/webm; codecs=\"vp8, vorbis\"", Probably),
            ("video/webm; codecs=\"vp9, opus\"", Probably),
            ("video/webm; codecs=\"vp8.0\"", Probably),
            ("video/webm; codecs=\"vp9.0\"", Probably),
            ("audio/ogg; codecs=opus", Probably),
            ("audio/wav; codecs=\"1\"", Probably),
            ("audio/mpeg", Maybe),
            ("audio/flac", Maybe),
            ("application/octet-stream", No),
            ("application/octet-stream; codecs=\"vorbis\"", No),
            ("video/x-new-fictional-format", No),
            ("video", No),
            ("", No),
        ] {
            assert_eq!(can_play_type(media_type), answer, "{media_type}");
        }
    }

    #[test]
    fn a_sound_file_decodes_to_the_right_length() {
        for (name, wanted) in [
            ("sound.wav", None),
            ("sound.wav", Some(44100)),
            ("sound.mp3", Some(44100)),
            ("sound.flac", None),
            ("opus.ogg", Some(96000)),
            ("vorbis.ogg", None),
            ("h264-aac.mp4", Some(48000)),
        ] {
            let path = format!("{}/tests/media/{name}", env!("CARGO_MANIFEST_DIR"));
            let (planes, rate) = decode_sound_file(std::fs::read(path).unwrap(), wanted).unwrap();
            assert_eq!(rate, wanted.unwrap_or(48000));
            assert_eq!(planes.len(), 2);
            let seconds = planes[0].len() as f64 / f64::from(rate);
            assert!((1.99..2.06).contains(&seconds), "{name}: {seconds}");
            if name == "sound.wav" {
                assert_eq!(planes[0].len(), rate as usize * 2);
            }
            let loudest = planes[1]
                .iter()
                .fold(0f32, |loud, value| loud.max(value.abs()));
            assert!((0.08..0.18).contains(&loudest), "{name}: {loudest}");
        }
        assert!(decode_sound_file(vec![1; 1000], None).is_err());
        assert!(decode_sound_file(vec![], None).is_err());
    }
}
