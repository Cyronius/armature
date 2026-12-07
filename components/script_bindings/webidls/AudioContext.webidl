/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
/*
 * The origin of this IDL file is
 * https://webaudio.github.io/web-audio-api/#dom-audiocontext
 */

enum AudioContextLatencyCategory {
  "balanced",
  "interactive",
  "playback"
};

enum AudioContextRenderSizeCategory { "default", "hardware" };

typedef (AudioContextRenderSizeCategory or unsigned long) AudioContextRenderSizeHint;

dictionary AudioContextOptions {
  (AudioContextLatencyCategory or double) latencyHint = "interactive";
  float sampleRate;
  AudioContextRenderSizeHint renderSizeHint = "default";
  (DOMString or AudioSinkOptions) sinkId;
};

dictionary AudioSinkOptions {
  required AudioSinkType type;
};

dictionary AudioTimestamp {
  double contextTime;
  DOMHighResTimeStamp performanceTime;
};

[Exposed=Window]
interface AudioContext : BaseAudioContext {
  [Throws] constructor(optional AudioContextOptions contextOptions = {});
  readonly attribute double baseLatency;
  readonly attribute double outputLatency;
  [SecureContext] readonly attribute (DOMString or AudioSinkInfo) sinkId;
  attribute EventHandler onsinkchange;
  attribute EventHandler onerror;

  AudioTimestamp getOutputTimestamp();

  Promise<undefined> resume();
  Promise<undefined> suspend();
  Promise<undefined> close();
  [SecureContext] Promise<undefined> setSinkId((DOMString or AudioSinkOptions) sinkId);

  [Throws] MediaElementAudioSourceNode createMediaElementSource(HTMLMediaElement mediaElement);
  [Throws] MediaStreamAudioSourceNode createMediaStreamSource(MediaStream mediaStream);
  [Throws] MediaStreamTrackAudioSourceNode createMediaStreamTrackSource(MediaStreamTrack mediaStreamTrack);
  [Throws] MediaStreamAudioDestinationNode createMediaStreamDestination();
};
