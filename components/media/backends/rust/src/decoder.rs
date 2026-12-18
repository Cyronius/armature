/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! WebAudio `decodeAudioData` support via Symphonia.

use servo_media_audio::decoder::{
    AudioDecoder, AudioDecoderCallbacks, AudioDecoderError, AudioDecoderOptions,
};

use crate::decode::{decode_audio_track, resample_interleaved};

pub struct SymphoniaDecoder;

fn to_planar(interleaved: &[f32], channels: usize) -> Vec<Vec<f32>> {
    let frames = interleaved.len() / channels.max(1);
    let mut out = vec![vec![0.0f32; frames]; channels];
    for f in 0..frames {
        for ch in 0..channels {
            out[ch][f] = interleaved[f * channels + ch];
        }
    }
    out
}

impl AudioDecoder for SymphoniaDecoder {
    fn decode(
        &self,
        data: Vec<u8>,
        callbacks: AudioDecoderCallbacks,
        options: Option<AudioDecoderOptions>,
    ) {
        let target_rate = options.map(|o| o.sample_rate).unwrap_or(44100.0) as u32;
        let (samples, rate, channels) = match decode_audio_track(&data) {
            Ok(decoded) => decoded,
            Err(e) => {
                callbacks.error(AudioDecoderError::Backend(e));
                return;
            },
        };
        let ch_count = channels as usize;
        let resampled = if rate != target_rate && target_rate > 0 {
            resample_interleaved(&samples, ch_count, rate, target_rate)
        } else {
            samples
        };
        callbacks.ready(channels as u32);
        for (ch, planar) in to_planar(&resampled, ch_count).into_iter().enumerate() {
            callbacks.progress(Box::new(planar) as Box<dyn AsRef<[f32]>>, ch as u32);
        }
        callbacks.eos();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use servo_media_audio::decoder::{AudioDecoder, AudioDecoderCallbacksBuilder};

    use super::*;

    #[test]
    fn decodes_wav_to_planar() {
        let data = include_bytes!("../tests/fixtures/sine.wav").to_vec();
        let collected: Arc<Mutex<Vec<Vec<f32>>>> = Arc::new(Mutex::new(Vec::new()));
        let ready_ch: Arc<Mutex<Option<u32>>> = Arc::new(Mutex::new(None));
        let c2 = collected.clone();
        let r2 = ready_ch.clone();
        let callbacks = AudioDecoderCallbacksBuilder::default()
            .ready(move |ch| *r2.lock().unwrap() = Some(ch))
            .progress(move |buf, ch| {
                let mut v = c2.lock().unwrap();
                if v.len() <= ch as usize {
                    v.resize(ch as usize + 1, Vec::new());
                }
                let slice: &[f32] = <dyn AsRef<[f32]>>::as_ref(&*buf);
                v[ch as usize] = slice.to_vec();
            })
            .build();
        SymphoniaDecoder.decode(data, callbacks, None);
        assert_eq!(*ready_ch.lock().unwrap(), Some(1));
        let chans = collected.lock().unwrap();
        assert_eq!(chans.len(), 1);
        assert!(chans[0].len() > 20000);
    }
}
