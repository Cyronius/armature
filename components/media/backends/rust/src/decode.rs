/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Whole-buffer media decoding: Symphonia for audio (any container it
//! demuxes, including MP4/WebM audio) and mp4parse + rav1d for AV1 video
//! in MP4.

use std::io::Cursor;
use std::sync::Arc;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::video::{DecodedFrame, decode_av1_track, mp4_video_track};

/// Media decoded from a whole in-memory buffer.
pub struct DecodedMedia {
    /// Interleaved f32 samples at native rate.
    pub audio: Option<(Vec<f32>, u32, u8)>,
    /// (pts_seconds, frame) pairs.
    pub frames: Vec<(f64, DecodedFrame)>,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub format: String,
}

pub type DecodeFn = Arc<dyn Fn(&[u8]) -> Result<DecodedMedia, String> + Send + Sync>;

/// Linear-interpolation resampler for interleaved f32 samples.
pub fn resample_interleaved(
    samples: &[f32],
    channels: usize,
    from_rate: u32,
    to_rate: u32,
) -> Vec<f32> {
    if from_rate == to_rate || channels == 0 {
        return samples.to_vec();
    }
    let frames_in = samples.len() / channels;
    if frames_in == 0 {
        return Vec::new();
    }
    let frames_out = (frames_in as u64 * u64::from(to_rate) / u64::from(from_rate)) as usize;
    let mut out = Vec::with_capacity(frames_out * channels);
    for i in 0..frames_out {
        let pos = i as f64 * from_rate as f64 / to_rate as f64;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let next = (idx + 1).min(frames_in - 1);
        for ch in 0..channels {
            let a = samples[idx * channels + ch];
            let b = samples[next * channels + ch];
            out.push(a + (b - a) * frac);
        }
    }
    out
}

/// Decode the first audio track in `data` to interleaved f32 samples.
/// Returns (samples, sample_rate, channels).
pub fn decode_audio_track(data: &[u8]) -> Result<(Vec<f32>, u32, u8), String> {
    let mss = MediaSourceStream::new(Box::new(Cursor::new(data.to_vec())), Default::default());
    let hint = Hint::new();
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| format!("probe failed: {e}"))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("no audio track")?;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or("no audio codec parameters")?
        .clone();
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&codec_params, &AudioDecoderOptions::default())
        .map_err(|e| format!("decoder creation failed: {e}"))?;

    let mut samples: Vec<f32> = Vec::new();
    let mut scratch: Vec<f32> = Vec::new();
    let (mut rate, mut channels) = (0u32, 0u8);
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::IoError(_)) => break,
            Err(e) => return Err(format!("packet read failed: {e}")),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buf) => {
                rate = buf.spec().rate();
                channels = buf.spec().channels().count() as u8;
                scratch.resize(buf.samples_interleaved(), 0.0);
                buf.copy_to_slice_interleaved(&mut scratch);
                samples.extend_from_slice(&scratch);
            },
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(format!("decode failed: {e}")),
        }
    }
    if channels == 0 {
        return Err("no audio decoded".to_string());
    }
    Ok((samples, rate, channels))
}

fn is_mp4(data: &[u8]) -> bool {
    data.len() > 8 && &data[4..8] == b"ftyp"
}

/// The pure-Rust decode path: Symphonia audio + mp4parse/rav1d AV1 video.
pub fn decode_rust(data: &[u8]) -> Result<DecodedMedia, String> {
    let mut duration = 0.0f64;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut frames = Vec::new();
    let format = if is_mp4(data) { "mp4" } else { "unknown" }.to_string();

    if is_mp4(data) &&
        let Some(track) = mp4_video_track(data)? &&
        track.is_av1
    {
        width = track.width;
        height = track.height;
        frames = decode_av1_track(&track)?;
        if let Some((pts, _)) = frames.last() {
            duration = duration.max(*pts);
        }
    }

    let audio = match decode_audio_track(data) {
        Ok((samples, rate, channels)) => {
            if rate > 0 {
                duration = duration.max(samples.len() as f64 / channels as f64 / rate as f64);
            }
            Some((samples, rate, channels))
        },
        Err(e) => {
            if frames.is_empty() {
                return Err(e);
            }
            None
        },
    };

    Ok(DecodedMedia {
        audio,
        frames,
        duration,
        width,
        height,
        format,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_wav_sine() {
        let data = include_bytes!("../tests/fixtures/sine.wav");
        let (samples, rate, channels) = decode_audio_track(data).unwrap();
        assert_eq!(rate, 44100);
        assert_eq!(channels, 1);
        assert!(samples.len() > 20000, "samples={}", samples.len());
        let max = samples.iter().fold(0f32, |a, s| a.max(s.abs()));
        assert!(max > 0.2 && max < 0.5, "max={max}");
    }

    #[test]
    fn decodes_mp4_audio_and_av1() {
        let data = include_bytes!("../tests/fixtures/test.mp4");
        let media = decode_rust(data).unwrap();
        assert!(media.audio.is_some());
        assert!(!media.frames.is_empty());
        assert_eq!(media.width, 64);
        assert!(media.duration > 0.0);
    }
}
