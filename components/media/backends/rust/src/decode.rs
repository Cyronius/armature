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

/// A seekable video decoder. Only the ticker asks for pixels. An unchanged
/// position need not produce another frame.
pub trait VideoReader: Send {
    fn frame_at(&mut self, seconds: f64) -> Result<Option<DecodedFrame>, String>;
}

/// A growing prefix replaces the previous reader for the same track.
#[derive(Clone)]
pub struct VideoTrack {
    pub reader: Arc<std::sync::Mutex<dyn VideoReader>>,
    pub offset: f64,
}

/// Media decoded from a whole in-memory buffer.
pub struct DecodedMedia {
    /// Interleaved f32 samples at native rate.
    pub audio: Option<(Vec<f32>, u32, u8)>,
    /// (pts_seconds, frame) pairs.
    pub frames: Vec<(f64, DecodedFrame)>,
    pub video: Option<VideoTrack>,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub format: String,
    /// True once the decoder has consumed the input to end-of-stream.
    pub eos: bool,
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
    // Default codecs plus Opus (the symphonia facade has no opus
    // feature; `symphonia-opus` registers a decoder at fallback tier).
    let mut codecs = symphonia::core::codecs::registry::CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut codecs);
    codecs.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(
        symphonia::core::common::Tier::Fallback,
    );
    let mut decoder = codecs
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
        video: None,
        duration,
        width,
        height,
        format,
        eos: true,
    })
}

/// Growable byte buffer fed by `push_data`/MSE appends and drained by a
/// streaming decoder on the player's decode thread.
pub struct AppendingBuffer {
    inner: std::sync::Mutex<AppendingInner>,
}

struct AppendingInner {
    data: Vec<u8>,
    eos: bool,
}

impl Default for AppendingBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl AppendingBuffer {
    pub fn new() -> Self {
        Self {
            inner: std::sync::Mutex::new(AppendingInner {
                data: Vec::new(),
                eos: false,
            }),
        }
    }

    pub fn push(&self, bytes: &[u8]) {
        self.inner.lock().unwrap().data.extend_from_slice(bytes);
    }

    pub fn set_eos(&self) {
        self.inner.lock().unwrap().eos = true;
    }

    pub fn clear(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.data.clear();
        inner.eos = false;
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().data.len()
    }

    pub fn is_eos(&self) -> bool {
        self.inner.lock().unwrap().eos
    }

    pub fn snapshot(&self) -> (Vec<u8>, bool) {
        let inner = self.inner.lock().unwrap();
        (inner.data.clone(), inner.eos)
    }
}

/// One increment of decoded media from a `StreamingDecoder`.
pub enum DecodedChunk {
    Info {
        duration: f64,
        width: u32,
        height: u32,
        format: String,
    },
    /// Interleaved f32 samples at native rate.
    Audio {
        samples: Vec<f32>,
        rate: u32,
        channels: u8,
    },
    Video {
        pts: f64,
        frame: DecodedFrame,
    },
    VideoTrack {
        track: VideoTrack,
        duration: f64,
        width: u32,
        height: u32,
    },
}

#[derive(PartialEq)]
pub enum PollStatus {
    /// More may follow (waiting for data or working).
    Working,
    /// EOS reached and everything emitted.
    Done,
}

/// Incremental decoder fed from an `AppendingBuffer`. Implementations
/// emit chunks as enough input has arrived, before end-of-stream.
pub trait StreamingDecoder: Send {
    fn poll(
        &mut self,
        buffer: &AppendingBuffer,
        out: &mut Vec<DecodedChunk>,
    ) -> Result<PollStatus, String>;
}

pub type StreamingFactory = Arc<dyn Fn() -> Box<dyn StreamingDecoder> + Send + Sync>;

/// Streaming adapter over a whole-buffer `DecodeFn`: each poll decodes
/// the current snapshot and emits only the audio samples / video frames
/// not emitted by previous polls. This makes playback start before EOS
/// and bounds decoded output to what the player consumes, at the cost
/// of re-decoding the prefix on each poll (polls are gated on new data
/// in the player). A demuxer-level incremental decoder can replace this
/// per backend without changing the player.
pub struct PrefixDecoder {
    decode: DecodeFn,
    last_len: usize,
    audio_emitted: usize,
    frames_emitted: usize,
    info_sent: bool,
    done: bool,
    errored: bool,
}

impl PrefixDecoder {
    pub fn new(decode: DecodeFn) -> Self {
        Self {
            decode,
            last_len: 0,
            audio_emitted: 0,
            frames_emitted: 0,
            info_sent: false,
            done: false,
            errored: false,
        }
    }
}

impl StreamingDecoder for PrefixDecoder {
    fn poll(
        &mut self,
        buffer: &AppendingBuffer,
        out: &mut Vec<DecodedChunk>,
    ) -> Result<PollStatus, String> {
        if self.done {
            return Ok(PollStatus::Done);
        }
        if buffer.len() == self.last_len && !buffer.is_eos() {
            return Ok(PollStatus::Working);
        }
        let (data, eos) = buffer.snapshot();
        if data.len() == self.last_len && !eos {
            return Ok(PollStatus::Working);
        }
        if data.is_empty() {
            if eos {
                self.done = true;
                return Ok(PollStatus::Done);
            }
            return Ok(PollStatus::Working);
        }
        self.last_len = data.len();
        match (self.decode)(&data) {
            Ok(media) => {
                if !self.info_sent && (media.width > 0 || media.audio.is_some() || eos) {
                    out.push(DecodedChunk::Info {
                        duration: media.duration,
                        width: media.width,
                        height: media.height,
                        format: media.format.clone(),
                    });
                    self.info_sent = true;
                }
                if let Some((samples, rate, channels)) = &media.audio {
                    if samples.len() > self.audio_emitted && rate > &0 && *channels > 0 {
                        // Decoders are deterministic over a growing
                        // prefix for complete packets; emit the tail.
                        if self.audio_emitted == 0 || samples.len() >= self.audio_emitted {
                            out.push(DecodedChunk::Audio {
                                samples: samples[self.audio_emitted..].to_vec(),
                                rate: *rate,
                                channels: *channels,
                            });
                            self.audio_emitted = samples.len();
                        }
                    }
                }
                if let Some(track) = media.video {
                    out.push(DecodedChunk::VideoTrack {
                        track,
                        duration: media.duration,
                        width: media.width,
                        height: media.height,
                    });
                    self.frames_emitted = 1;
                } else if media.frames.len() > self.frames_emitted {
                    let previous = self.frames_emitted;
                    self.frames_emitted = media.frames.len();
                    for (pts, frame) in media.frames.into_iter().skip(previous) {
                        out.push(DecodedChunk::Video { pts, frame });
                    }
                }
                if eos {
                    self.done = true;
                    return Ok(PollStatus::Done);
                }
                Ok(PollStatus::Working)
            },
            Err(e) => {
                if eos && !self.errored && self.audio_emitted == 0 && self.frames_emitted == 0 {
                    self.errored = true;
                    Err(e)
                } else if eos {
                    self.done = true;
                    Ok(PollStatus::Done)
                } else {
                    // Incomplete prefix (e.g. moov not arrived yet); retry
                    // when more data lands.
                    Ok(PollStatus::Working)
                }
            },
        }
    }
}

pub fn prefix_factory(decode: DecodeFn) -> StreamingFactory {
    Arc::new(move || Box::new(PrefixDecoder::new(decode.clone())) as Box<dyn StreamingDecoder>)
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
    fn decodes_opus_ogg() {
        let data = include_bytes!("../tests/fixtures/sine.opus.ogg");
        let (samples, rate, channels) = decode_audio_track(data).unwrap();
        assert_eq!(rate, 48000);
        assert!(channels >= 1);
        assert!(samples.len() > 20000, "samples={}", samples.len());
        let max = samples.iter().fold(0f32, |a, s| a.max(s.abs()));
        assert!(max > 0.1, "max={max}");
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
