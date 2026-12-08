/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// skip-unless CARGO_FEATURE_WEBSPEECH

// https://wicg.github.io/speech-api/

// A complete one-shot simple response
[SecureContext, Exposed=Window, Pref="dom_webspeech_enabled"]
interface SpeechRecognitionResult {
    readonly attribute unsigned long length;
    getter SpeechRecognitionAlternative? item(unsigned long index);
    readonly attribute boolean isFinal;
};
