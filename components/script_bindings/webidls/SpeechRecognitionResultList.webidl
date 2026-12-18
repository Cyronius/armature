/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// skip-unless CARGO_FEATURE_WEBSPEECH

// https://wicg.github.io/speech-api/

// A collection of responses (used in continuous mode)
[SecureContext, Exposed=Window, Pref="dom_webspeech_enabled"]
interface SpeechRecognitionResultList {
    readonly attribute unsigned long length;
    getter SpeechRecognitionResult? item(unsigned long index);
};
