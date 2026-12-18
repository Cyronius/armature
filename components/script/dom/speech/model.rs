/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ort::session::Session;
use ort::value::Tensor;
use serde::Deserialize;

pub(super) const LANGUAGE: &str = "en-US";
pub(super) const VOICE: &str = "Lessac (local)";
pub(super) const VOICE_URI: &str = "urn:armature:speech:en-US:lessac";
pub(super) const RECOGNITION_RATE: usize = 16_000;
pub(super) const MAX_RECORDING_SECONDS: usize = 15;
const VOICE_MODEL: &str = "en_US-lessac-medium.onnx";
const VOICE_CONFIG: &str = "en_US-lessac-medium.onnx.json";
const RECOGNITION_MODEL: &str = "wav2vec2-base-960h.onnx";
const RECOGNITION_VOCAB: &str = "wav2vec2-base-960h-vocab.json";

pub(super) type ModelResult<T> = Result<T, Box<dyn std::error::Error>>;

pub(super) fn model_dir() -> Option<PathBuf> {
    std::env::var_os("ARMATURE_SPEECH_MODELS")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

pub(super) fn voice_installed() -> bool {
    model_dir()
        .is_some_and(|dir| dir.join(VOICE_MODEL).is_file() && dir.join(VOICE_CONFIG).is_file())
}

pub(super) fn recognizer_installed() -> bool {
    model_dir().is_some_and(|dir| {
        dir.join(RECOGNITION_MODEL).is_file() && dir.join(RECOGNITION_VOCAB).is_file()
    })
}

pub(super) fn supports_language(lang: &str) -> bool {
    lang.is_empty() || lang.eq_ignore_ascii_case("en") || lang.eq_ignore_ascii_case(LANGUAGE)
}

fn load_session(path: &Path) -> ModelResult<Session> {
    crate::onnx::ensure_runtime()?;
    Ok(Session::builder()?.commit_from_file(path)?)
}

#[derive(Deserialize)]
struct PiperAudio {
    sample_rate: u32,
}

#[derive(Deserialize)]
struct PiperInference {
    noise_scale: f32,
    length_scale: f32,
    noise_w: f32,
}

#[derive(Deserialize)]
struct PiperConfig {
    audio: PiperAudio,
    inference: PiperInference,
    phoneme_id_map: HashMap<char, Vec<i64>>,
}

pub(super) struct Voice {
    session: Session,
    config: PiperConfig,
}

impl Voice {
    pub(super) fn load(dir: &Path) -> ModelResult<Self> {
        let config: PiperConfig = serde_json::from_slice(&fs::read(dir.join(VOICE_CONFIG))?)?;
        if !(8_000..=48_000).contains(&config.audio.sample_rate) {
            return Err("Invalid Piper sample rate".into());
        }
        let session = load_session(&dir.join(VOICE_MODEL))?;
        Ok(Self { session, config })
    }

    pub(super) fn sample_rate(&self) -> u32 {
        self.config.audio.sample_rate
    }

    /// Piper's single-speaker export consumes eSpeak IPA with a blank after each phoneme.
    pub(super) fn synthesize(&mut self, text: &str, rate: f32) -> ModelResult<Vec<f32>> {
        let mut child = Command::new("espeak-ng")
            .args(["-q", "-v", "en-us", "--ipa", "--stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input_result = child.stdin.take().unwrap().write_all(text.as_bytes());
        let output = child.wait_with_output()?;
        input_result?;
        if !output.status.success() {
            return Err(format!("eSpeak NG exited with {}", output.status).into());
        }

        let map = &self.config.phoneme_id_map;
        let (Some(start), Some(blank), Some(end)) = (map.get(&'^'), map.get(&'_'), map.get(&'$'))
        else {
            return Err("Piper configuration is missing boundary token IDs".into());
        };
        let mut ids = start.clone();
        ids.extend(blank);
        for symbol in String::from_utf8(output.stdout)?.trim().chars() {
            let symbol = if symbol.is_whitespace() { ' ' } else { symbol };
            if let Some(phoneme) = map.get(&symbol) {
                ids.extend(phoneme);
                ids.extend(blank);
            }
        }
        if ids.len() == start.len() + blank.len() {
            return Ok(Vec::new());
        }
        ids.extend(end);
        let count = ids.len();
        let config = &self.config.inference;
        let scales = [
            config.noise_scale,
            config.length_scale / rate.clamp(0.1, 10.0),
            config.noise_w,
        ];
        let result = self.session.run(ort::inputs![
            "input" => Tensor::from_array(([1, count], ids))?,
            "input_lengths" => Tensor::from_array(([1], vec![count as i64]))?,
            "scales" => Tensor::from_array(([3], scales.to_vec()))?,
        ])?;
        let output = result
            .get("output")
            .ok_or("Piper graph has no output tensor")?;
        Ok(output.try_extract_tensor::<f32>()?.1.to_vec())
    }
}

pub(super) struct Recognizer {
    session: Session,
    tokens: Vec<String>,
}

impl Recognizer {
    pub(super) fn load(dir: &Path) -> ModelResult<Self> {
        let vocabulary: HashMap<String, usize> =
            serde_json::from_slice(&fs::read(dir.join(RECOGNITION_VOCAB))?)?;
        let mut tokens = vec![String::new(); vocabulary.len()];
        for (token, id) in vocabulary {
            let slot = tokens.get_mut(id).ok_or("Invalid Wav2Vec2 vocabulary ID")?;
            if !slot.is_empty() || token.is_empty() {
                return Err("Invalid Wav2Vec2 vocabulary token".into());
            }
            *slot = token;
        }
        let session = load_session(&dir.join(RECOGNITION_MODEL))?;
        Ok(Self { session, tokens })
    }

    pub(super) fn transcribe(&mut self, mut audio: Vec<f32>) -> ModelResult<String> {
        if audio.is_empty() {
            return Ok(String::new());
        }
        audio.resize(audio.len().max(RECOGNITION_RATE / 10), 0.0);
        let count = audio.len();
        let mean = audio.iter().sum::<f32>() / count as f32;
        let variance = audio
            .iter()
            .map(|sample| (sample - mean).powi(2))
            .sum::<f32>()
            / count as f32;
        if variance < 1e-8 {
            return Ok(String::new());
        }
        let scale = (variance + 1e-7).sqrt().recip();
        for sample in &mut audio {
            *sample = (*sample - mean) * scale;
        }

        let result = self.session.run(ort::inputs![
            "input_values" => Tensor::from_array(([1, count], audio))?,
        ])?;
        let output = result
            .get("logits")
            .ok_or("Wav2Vec2 graph has no logits tensor")?;
        let (shape, logits) = output.try_extract_tensor::<f32>()?;
        let vocabulary_size = self.tokens.len();
        if vocabulary_size == 0
            || shape.len() != 3
            || shape[0] != 1
            || shape[2] != vocabulary_size as i64
        {
            return Err("Wav2Vec2 logits do not match the vocabulary".into());
        }
        Ok(decode_ctc(logits, &self.tokens))
    }
}

fn decode_ctc(logits: &[f32], tokens: &[String]) -> String {
    let mut last = None;
    let mut transcript = String::new();
    for frame in logits.chunks_exact(tokens.len()) {
        let Some((id, _)) = frame.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) else {
            continue;
        };
        if last.replace(id) == Some(id) {
            continue;
        }
        match tokens[id].as_str() {
            "|" => transcript.push(' '),
            "<pad>" | "<s>" | "</s>" | "<unk>" => {},
            token => transcript.push_str(token),
        }
    }
    transcript
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}
