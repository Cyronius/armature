/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// https://wicg.github.io/eyedropper-api/

dictionary ColorSelectionResult {
  DOMString sRGBHex;
};

dictionary ColorSelectionOptions {
  AbortSignal signal;
};

[Exposed=Window, SecureContext]
interface EyeDropper {
  constructor();

  Promise<ColorSelectionResult> open(optional ColorSelectionOptions options = {});
};