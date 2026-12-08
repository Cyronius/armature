# Local Web Speech

Armature's experimental Web Speech backend runs English speech synthesis and
push-to-talk recognition on the CPU through the same ONNX Runtime library as
WebNN. Native audio uses GStreamer and the system's default microphone and
output device. Model inference runs on worker threads. The browser keeps
microphone samples in memory for the active recognition request.

## Build and run on Linux

Install ONNX Runtime, eSpeak NG and GStreamer's standard audio plugins. Build
with `./mach build --release --features webspeech`. The browser exposes the
APIs when launched with `--pref dom_webspeech_enabled`.

Set `ARMATURE_SPEECH_MODELS` to a local directory containing these files.
Weights and the eSpeak dictionary are installed independently of Armature.

| Local file | Source revision | SHA-256 |
| --- | --- | --- |
| `en_US-lessac-medium.onnx` | [Piper Lessac medium v1.0.0](https://huggingface.co/rhasspy/piper-voices/tree/v1.0.0/en/en_US/lessac/medium) | `5efe09e69902187827af646e1a6e9d269dee769f9877d17b16b1b46eeaaf019f` |
| `en_US-lessac-medium.onnx.json` | [Piper Lessac medium v1.0.0](https://huggingface.co/rhasspy/piper-voices/tree/v1.0.0/en/en_US/lessac/medium) | `efe19c417bed055f2d69908248c6ba650fa135bc868b0e6abb3da181dab690a0` |
| `wav2vec2-base-960h.onnx` | [Xenova Wav2Vec2 quantized export](https://huggingface.co/Xenova/wav2vec2-base-960h/blob/a19f851b3d42865797e410752b4c570c871e4825/onnx/model_quantized.onnx), downloaded as `model_quantized.onnx` | `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3` |
| `wav2vec2-base-960h-vocab.json` | [Xenova Wav2Vec2 vocabulary](https://huggingface.co/Xenova/wav2vec2-base-960h/blob/a19f851b3d42865797e410752b4c570c871e4825/vocab.json), downloaded as `vocab.json` | `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5` |

`ORT_DYLIB_PATH` overrides the default `libonnxruntime.so` path.

## Try it

Serve this directory on loopback and open the [test page](demos/web-speech.html)
in Armature.

```sh
python -m http.server 8765 --bind 127.0.0.1 --directory docs/armature
```

```sh
ARMATURE_SPEECH_MODELS=/path/to/models \
  ./target/release/servoshell --pref dom_webspeech_enabled \
  http://127.0.0.1:8765/demos/web-speech.html
```

- Click **Speak** twice to queue utterances. Try **Pause**, **Resume** and
  **Cancel speech** during playback. The page logs voice and lifecycle data.
- Click **Start listening** and allow microphone access. Speak, then click
  **Stop and transcribe**. The page reports a final transcript and latency from
  the stop click. **Abort recognition** ends the request without a transcript.
- In a fresh document, deny the microphone request and check for
  `not-allowed`. Relaunch with an empty model directory to check missing-model
  behavior.
- With the models installed, disconnect external networking before repeating
  both flows. The test page only uses loopback and has no external assets.

## Supported behavior

- Local speech synthesis provides the Lessac `en-US` voice, an utterance
  queue, cancellation, pause and resume, rate, volume, and utterance lifecycle
  and error events. The pitch property is exposed for compatibility. The
  current voice produces plain text audio at its native pitch.
- Local recognition provides a single final English result per microphone
  session, with a 15-second recording limit. Armature requests microphone
  permission before recording, and ends capture when the document is
  suspended or discarded. The existing browser permission prompt controls
  microphone access.
- Recognition accepts `en` and `en-US`, with English as the default.
  `available()` reports the local model's presence and `install()` reports
  whether it is already installed. Setup uses local files.
- Continuous recognition, interim transcripts, input media tracks, language
  pack downloads, punctuation, calibrated confidence, and utterance boundary
  events are outside this first implementation.

## Verification

The Linux release build passed the test page in headless Armature via
WebDriver. The browser and page server ran in a network namespace with only
loopback enabled. A dedicated virtual device supplied the recording and
captured the synthesized audio. The test observed non-silent playback,
queueing, pause, resume, and cancellation. Recognition returned the expected
final transcript after a stop click. It also verified abort without a
transcript, microphone permission denial, an explicit Permissions Policy
denial, and both APIs' missing-model errors.

| Browser timing on Ryzen AI Max+ 395 | Cold run |
| --- | ---: |
| Queueing the fox sentence to its playback-start event | 1,719 ms |
| Stop click after a five-second recording to the final result event | 691 ms |

These are single-run CPU observations with ONNX Runtime 1.29.0, GStreamer
1.28.8 and PipeWire 1.6.9 under shared machine load, including model loading.
The output monitor confirmed audible samples during the synthesis test.
In a separate launch of the same release binary, a WebNN CPU add and ReLU
graph returned `[11, 22, 33, 44]` through the shared ONNX Runtime setup.

The native pipeline probe used Ryzen AI Max+ 395, ONNX Runtime 1.29.0,
GStreamer 1.28.8 and PipeWire 1.6.9. It ran both pipelines in a network
namespace with no network interfaces enabled. A temporary PulseAudio sink
provided an output device and a microphone monitor. The fixture was the
first five seconds of [a LibriSpeech recording](https://huggingface.co/datasets/Narsil/asr_dummy/blob/main/1.flac).
The recognizer returned “he hoped there would be stew for dinner turnips and
carrots and bruised potatoes.” The probe observed 1.1 s to Piper playback
start and 790 ms from completed capture to the final transcript, including
cold model loading. Those are native diagnostic observations taken under
shared machine load.
