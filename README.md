# Armature

Armature started as a fork of [Servo](https://github.com/servo/servo) intended to use AI to accelerate development,
but is evolving into a general-purpose browser. It is built with AI coding assistants (OpenCode, pi, Claude Code, Codex, DeepSeek, and others), and progress is
measured by [web-platform-tests](https://web-platform-tests.org/) conformance. It is **not** affiliated with or
endorsed by the Servo project.

Servo's [AI usage policy](https://book.servo.org/policy/ai-usage.html) does not accept AI-generated contributions,
so this work is not intended for, and has not been sent to, upstream Servo.

## Credits

Armature exists because of other people's work. Almost all of its code is theirs, and much of the rest follows their
designs.

- **[Servo](https://servo.org/)** ([source](https://github.com/servo/servo)): the engine itself, written by the Servo
  contributors. The project began at Mozilla Research and is now hosted by Linux Foundation Europe. Armature is
  Servo plus a set of changes, and both are licensed under the [Mozilla Public License 2.0](LICENSE). Stylo,
  html5ever, xml5ever and markup5ever, vendored under `third_party/`, come from the Servo project too. The vendored
  SVG parser and filter code ported from usvg and resvg keep their original licenses.
  [SVG parser attribution](third_party/usvg.md) · [Filter attribution](third_party/resvg.md).
- **[Firefox](https://www.mozilla.org/firefox/)** (Gecko, [source](https://github.com/mozilla-firefox/firefox)): when
  the specs leave room for interpretation, or a feature is missing, Armature often ports Gecko's behaviour, for example
  for modal dialogs, form controls, charset detection, media and canvas text. Gecko is also MPL 2.0. The
  [per-area notes](docs/armature/README.md) list what was taken from it.
- **[Ladybird](https://ladybird.org/)** ([source](https://github.com/LadybirdBrowser/ladybird)): Armature uses Ladybird's
  LibWeb as a reference implementation, and code ported from it keeps the Ladybird copyright notice and BSD 2-Clause
  license, reproduced in [LICENSE_LADYBIRD](LICENSE_LADYBIRD).
- **[web-platform-tests](https://web-platform-tests.org/)** and **[wpt.fyi](https://wpt.fyi/)**: the shared test suite
  that measures Armature's progress, and the published Firefox and Ladybird results used to choose what to work on.

None of these projects is affiliated with or endorses Armature.

## Conformance

Armature scored **79.72%** across **62,223** selected web-platform-tests on 30 November 2026
at `a8ec884e70b`. The `Tests` column gives the full Armature test count for each area.
Each test has equal weight and earns partial credit for the share of its subtests that pass.
[Measurement details](docs/armature/measurement-notes.md#30-november-2026-full-run)

On the 61,548 test IDs selected for the 7 November fork-point comparison, current Armature scored **79.59%**
against **66.5%** for Servo at `90c3f623175`, a gain of **13.1 percentage points**.
[Servo baseline and test selection](docs/armature/measurement-notes.md#historical-servo-comparison)

On the 57,419 test IDs with a result in the Firefox 161.0 Ubuntu 22.04 report, Armature scored
**80.00%**, **3.99 percentage points** behind Firefox at **83.99%**. Parentheses in the Firefox column
show the coverage for each area. [Firefox 161.0 WPT report][firefox-161-wpt]

[firefox-161-wpt]: https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz

| Area | Tests | Firefox 161.0 | Servo (fork point) | Armature, 30 Nov |
|---|--:|--:|--:|--:|
| CSS | 34,847 | 84.50% (28,822/29,211) | 67.0% | 92.66% |
| HTML | 10,601 | 81.10% (10,214/10,253) | 66.7% | 95.89% |
| WebGL conformance | 2,939 | — | 40.5% | 98.16% |
| Referrer Policy | 1,483 | 93.54% | 86.3% | 94.20% |
| SVG | 1,422 | 89.73% (1,401/1,422) | 24.9% | 89.78% |
| Encoding | 1,345 | 99.33% | 98.3% | 100.00% |
| Servo-specific tests | 1,248 | — | 75.6% | 75.87% |
| Fetch | 957 | 84.96% | 66.6% | 82.35% |
| Content Security Policy | 942 | 87.99% | 79.5% | 95.12% |
| [Editing](docs/armature/measurement-notes.md#22-december-2026-editing-and-live-feedback) | 860 | 89.96% | 49.8% | 51.41% |
| DOM | 845 | 85.86% | 76.3% | 98.46% |
| IndexedDB | 820 | 99.30% | 57.4% | 95.54% |
| WebSockets | 799 | 86.11% | 68.1% | 99.75% |
| MathML | 624 | 84.41% | 45.6% | 96.15% |
| WebAssembly | 615 | 85.43% (537/615) | 65.3% | 99.35% |
| XMLHttpRequest | 440 | 97.54% | 92.1% | 99.77% |
| Mixed Content | 388 | 96.12% | 87.6% | 93.04% |
| Shadow DOM | 366 | 82.45% (328/366) | 67.3% | 98.91% |
| Web Audio | 355 | 72.65% | 58.9% | 79.76% |
| Workers | 336 | 95.38% | 91.8% | 99.11% |
| Web Crypto | 334 | 66.89% | 97.5% | 100.00% |
| Streams | 317 | 93.36% | 91.6% | 100.00% |
| Trusted Types | 249 | 99.42% | 86.7% | 94.78% |
| Web Animations | 207 | 91.90% | 27.6% | 97.10% |
| Custom Elements | 203 | 95.11% (202/203) | 76.1% | 98.52% |
| Upgrade Insecure Requests | 197 | 51.52% (194/197) | 73.6% | 97.46% |
| [DOM Parsing](docs/armature/measurement-notes.md#22-december-2026-documents-and-keyboard-interaction) | 94 | 78.69% (58/94) | 43.5% | 49.31% |
| Compression Streams | 78 | 94.87% | 70.2% | 100.00% |
| Clipboard | 61 | 71.50% | 25.8% | 93.40% |
| [Focus](docs/armature/measurement-notes.md#22-december-2026-keyboard-entry-and-navigation-approval) | 43 | 90.70% | 60.9% | 97.67% |
| Scroll-driven Animations | 17 | 100.00% | 21.6% | 100.00% |
| WebNN | 598 | 0.43% | — | 1.84% |
| Everything else | 3,604 | 80.19% (3,592/3,604) | 69.5% | 70.74% |
| EyeDropper | 1 | — | — | 100.00% |
| **Total** | **62,223** | **83.99% (57,419/62,223)** | **66.5%** | **79.72%** |

| Opt-in preview | Tests | Firefox 161.0 | Servo (fork point) | Armature, 6 Dec |
|---|--:|--:|--:|--:|
| Web Speech, targeted | 10 | — | — | 90.00% |

[Web Speech measurement notes](docs/armature/measurement-notes.md#web-speech-preview)

The targeted Windows clipboard run on 24 November passed all 61 tests and 247 subtests.
[Clipboard measurement notes](docs/armature/measurement-notes.md#targeted-html-and-clipboard-runs)

The targeted Service Worker fetch-event test passed 33 of 43 subtests after
adding upload interception and preserving the Fetch keepalive flag. Focused
window Clients tests passed for lookup, controlled-window ordering, and
targeted MessagePort delivery. Replacement workers were verified to wait for
the last client or switch controllers through `skipWaiting()` while preserving
in-flight responses.
[Service Worker measurement notes](docs/armature/measurement-notes.md)

| Focused conformance run | Tests | Firefox 161.0 | Armature |
| --- | --: | --: | --: |
| [Mouse, capture and pointer events](docs/armature/measurement-notes.md#22-december-2026-mouse-release-and-pointer-capture) | 113 | 83.49% | 64.86% |
| [Click during parent capture](docs/armature/measurement-notes.md#22-december-2026-mouse-release-and-pointer-capture) | 5 | 94.92% | 92.06% |
| [Pointer boundary, hover and capture](docs/armature/measurement-notes.md#22-december-2026-mouse-release-and-pointer-capture) | 78 | 84.42% | 71.71% |
| [Stationary pointer](docs/armature/measurement-notes.md#22-december-2026-mouse-release-and-pointer-capture) | 6 | 100.00% | 83.33% |
| [Hover selectors](docs/armature/measurement-notes.md#22-december-2026-mouse-release-and-pointer-capture) | 4 | 75.00% | 100.00% |
| [Back-forward cache focus](docs/armature/measurement-notes.md#22-december-2026-stationary-hover-and-history-focus) | 1 | 0.00% | 100.00% |
| [CSS lists](docs/armature/measurement-notes.md#22-december-2026-counter-layout-and-keyboard-scrolling) | 225 | 99.02% | 76.41% |
| [Counter styles, explicit run](docs/armature/measurement-notes.md#22-december-2026-counter-layout-and-keyboard-scrolling) | 259 | 95.60% | 85.56% |
| [Generated content](docs/armature/measurement-notes.md#22-december-2026-counter-layout-and-keyboard-scrolling) | 80 | 85.42% | 84.17% |
| [CSS2 generated content](docs/armature/measurement-notes.md#22-december-2026-counter-layout-and-keyboard-scrolling) | 226 | 97.35% | 99.56% |
| [CSS2 lists](docs/armature/measurement-notes.md#22-december-2026-counter-layout-and-keyboard-scrolling) | 156 | 100.00% | 98.08% |
| [Fragment scrolling](docs/armature/measurement-notes.md#22-december-2026-stationary-hover-and-history-focus) | 25 | 88.00% | 77.33% |
| [Keyboard overscroll](docs/armature/measurement-notes.md#22-december-2026-stationary-hover-and-history-focus) | 2 | 8.33% | 16.67% |
| [Overflow keyboard scrolling](docs/armature/measurement-notes.md#22-december-2026-stationary-hover-and-history-focus) | 1 | 100.00% | 0.00% |
| [Servo input events](docs/armature/measurement-notes.md#22-december-2026-keyboard-entry-and-navigation-approval) | 41 | — | 95.12% |
| [Text overflow](docs/armature/measurement-notes.md#22-december-2026-forms-focus-and-text-overflow) | 95 | 83.16% | 41.05% |
| [Input elements](docs/armature/measurement-notes.md#22-december-2026-checkbox-sizing-and-radio-navigation) | 187 | 92.01% (184/187) | 96.85% |
| [Textarea elements](docs/armature/measurement-notes.md#22-december-2026-forms-focus-and-text-overflow) | 28 | 99.55% | 98.21% |
| [HTML widgets](docs/armature/measurement-notes.md#22-december-2026-checkbox-sizing-and-radio-navigation) | 89 | 94.02% (85/89) | 71.53% |
| [HTML focus](docs/armature/measurement-notes.md#22-december-2026-keyboard-entry-and-navigation-approval) | 208 | 55.19% | 80.94% |
| [Keyboard and sequential focus](docs/armature/measurement-notes.md#22-december-2026-stationary-hover-and-history-focus) | 11 | 100.00% | 90.91% |
| [Quirks](docs/armature/measurement-notes.md#22-december-2026-documents-and-keyboard-interaction) | 51 | 81.63% | 85.65% |
| [Form constraints](docs/armature/measurement-notes.md#22-december-2026-documents-and-keyboard-interaction) | 31 | 87.25% | 93.55% |
| [HTML labels](docs/armature/measurement-notes.md#22-december-2026-checkbox-sizing-and-radio-navigation) | 16 | 94.32% | 100.00% |
| [Form validity methods](docs/armature/measurement-notes.md#22-december-2026-documents-and-keyboard-interaction) | 2 | 100.00% | 100.00% |
| [Text ranges and client rectangles](docs/armature/measurement-notes.md#22-december-2026-text-geometry-and-controls) | 31 | 92.47% | 65.05% |
| [Form control baselines](docs/armature/measurement-notes.md#22-december-2026-checkbox-sizing-and-radio-navigation) | 3 | 95.45% | 95.45% |
| [Button layout](docs/armature/measurement-notes.md#22-december-2026-checkbox-sizing-and-radio-navigation) | 21 | 96.56% | 76.87% |
| [Baseline source](docs/armature/measurement-notes.md#22-december-2026-text-geometry-and-controls) | 18 | 98.99% | 71.84% |
| [Baseline shift](docs/armature/measurement-notes.md#22-december-2026-text-geometry-and-controls) | 10 | 100.00% | 50.00% |
| [Baseline alignment](docs/armature/measurement-notes.md#22-december-2026-text-geometry-and-controls) | 65 | 92.31% | 47.69% |
| [Flexbox baseline files](docs/armature/measurement-notes.md#22-december-2026-text-geometry-and-controls) | 62 | 100.00% | 65.65% |
| [Column and row flex ratios](docs/armature/measurement-notes.md#22-december-2026-flex-ratios-and-accessibility) | 58 | 96.55% | 94.83% |
| [Flex items in aspect-ratio sizing](docs/armature/measurement-notes.md#22-december-2026-flex-ratios-and-accessibility) | 58 | 98.28% | 75.86% |
| [ARIA roles](docs/armature/measurement-notes.md#22-december-2026-accessible-navigation) | 24 | 88.43% | 55.60% |
| [HTML role mapping](docs/armature/measurement-notes.md#22-december-2026-accessible-navigation) | 3 | 75.66% | 53.65% |
| [Input events](docs/armature/measurement-notes.md#22-december-2026-editing-and-live-feedback) | 35 | 69.27% | 36.62% |
| [Text areas](docs/armature/measurement-notes.md#22-december-2026-editing-and-live-feedback) | 28 | 99.55% | 98.21% |
| [Output element](docs/armature/measurement-notes.md#22-december-2026-editing-and-live-feedback) | 4 | 100.00% | 100.00% |
| [Accessible names, selected files](docs/armature/measurement-notes.md#22-december-2026-accessible-navigation) | 5 | 95.11% | 0.00% |
| [Language selectors](docs/armature/measurement-notes.md#22-december-2026-borders-and-selector-changes) | 45 | 97.78% | 100.00% |
| [CSS pseudo-elements](docs/armature/measurement-notes.md#22-december-2026-selected-text-and-current-document-links) | 354 | 68.60% | 54.48% |
| [Visited selectors and inheritance](docs/armature/measurement-notes.md#22-december-2026-selected-text-and-current-document-links) | 9 | 88.89% | 100.00% |
| [CSSOM zoom and resize](docs/armature/measurement-notes.md#21-december-2026-classic-link-paint-and-zoom) | 7 | 100.00% | 85.71% |
| [Click dispatch and keyboard modifiers](docs/armature/measurement-notes.md#21-december-2026-classic-link-paint-and-zoom) | 11 | 99.38% | 97.18% |
| [Background border files](docs/armature/measurement-notes.md#22-december-2026-borders-and-selector-changes) | 82 | — | 76.83% |
| [CSS Borders top-level files](docs/armature/measurement-notes.md#22-december-2026-borders-and-selector-changes) | 13 | 70.84% | 68.53% |
| [Outline files](docs/armature/measurement-notes.md#22-december-2026-borders-and-selector-changes) | 57 | 79.47% | 82.46% |
| [Checkbox appearance and activation](docs/armature/measurement-notes.md#22-december-2026-checkbox-sizing-and-radio-navigation) | 10 | 100.00% | 80.00% |
| [Container queries](docs/armature/measurement-notes.md#22-december-2026-container-shorthand-and-project-columns) | 320 | 76.65% | 73.74% |
| [Checkbox and radio sizing, painting and navigation](docs/armature/measurement-notes.md#22-december-2026-checkbox-sizing-and-radio-navigation) | 127 | 100.00% (124/127) | 95.28% |
| [Console](docs/armature/measurement-notes.md#21-december-2026-console-and-keyboard-activation) | 19 | 73.68% | 62.41% |
| [Keyboard activation](docs/armature/measurement-notes.md#21-december-2026-console-and-keyboard-activation) | 1 | 100.00% | 25.00% |
| [Escape and dialog cancellation](docs/armature/measurement-notes.md#21-december-2026-escape-and-dialog-cancellation) | 10 | 100.00% | 100.00% |
| [Selector invalidation](docs/armature/measurement-notes.md#22-december-2026-borders-and-selector-changes) | 145 | 96.87% | 86.69% |
| [Selection API](docs/armature/measurement-notes.md#22-december-2026-keyboard-entry-and-navigation-approval) | 192 | 94.18% | 80.91% |
| [Text field selection](docs/armature/measurement-notes.md#22-december-2026-keyboard-entry-and-navigation-approval) | 20 | 98.99% | 100.00% |
| [Relational selectors](docs/armature/measurement-notes.md#22-december-2026-borders-and-selector-changes) | 26 | 100.00% | 96.15% |
| [Keyboard scrolling and fragment focus](docs/armature/measurement-notes.md#21-december-2026-relational-selectors-and-keyboard-navigation) | 2 | 100.00% | 50.00% |
| [Form control placeholders](docs/armature/measurement-notes.md#21-december-2026-control-selection-and-keyboard-focus) | 8 | 100.00% | 100.00% |
| [Focus selectors](docs/armature/measurement-notes.md#22-december-2026-focus-styles-and-link-recovery) | 79 | 96.20% | 86.64% |
| [HTML anchors](docs/armature/measurement-notes.md#22-december-2026-selected-text-and-current-document-links) | 8 | 100.00% | 87.50% |
| [Links from anchors and areas](docs/armature/measurement-notes.md#22-december-2026-selected-text-and-current-document-links) | 16 | 100.00% | 97.19% |
| [Following hyperlinks](docs/armature/measurement-notes.md#22-december-2026-selected-text-and-current-document-links) | 2 | 100.00% | 100.00% |
| [Focus-visible selectors](docs/armature/measurement-notes.md#22-december-2026-focus-styles-and-link-recovery) | 8 | 87.50% | 73.96% |
| [Animatable interface](docs/armature/measurement-notes.md#21-december-2026-control-selection-and-keyboard-focus) | 5 | 94.02% | 68.69% |
| [History events and scroll restoration](docs/armature/measurement-notes.md#21-december-2026-history-and-scroll-restoration) | 22 | 100.00% | 77.27% |
| [Media readiness and event order](docs/armature/measurement-notes.md#21-december-2026-focus-stop-and-media) | 8 | 100.00% | 100.00% |
| [Sequential focus and selection](docs/armature/measurement-notes.md#21-december-2026-focus-stop-and-media) | 4 | 100.00% | 30.00% |
| [Stopping document loads](docs/armature/measurement-notes.md#21-december-2026-focus-stop-and-media) | 2 | 50.00% | 50.00% |
| [Animation event order and cancellation](docs/armature/measurement-notes.md#21-december-2026-animation-order-and-link-navigation) | 5 | 94.75% | 93.33% |
| [Link targets and activation](docs/armature/measurement-notes.md#21-december-2026-animation-order-and-link-navigation) | 5 | 100.00% | 91.00% |
| [HTML line breaks](docs/armature/measurement-notes.md#20-december-2026-line-breaks-and-image-masks) | 4 | 75.00% | 75.00% |
| [CSS image masks, URL sources](docs/armature/measurement-notes.md#20-december-2026-line-breaks-and-image-masks) | 2 | 100.00% | 100.00% |
| [Service Worker registration and navigation](docs/armature/measurement-notes.md#7-december-2026-service-worker-registration-storage) | 23 | 88.85% | 90.56% |
| [WebRTC transceivers, senders, and data channels](docs/armature/measurement-notes.md#12-december-2026-webrtc-rtp-senders) | 10 | 98.33% | 60.34% |
| [WebRTC receivers and track events](docs/armature/measurement-notes.md#12-december-2026-webrtc-receivers-and-track-events) | 10 | 96.67% | 58.19% |
| [Canvas video capture and WebRTC](docs/armature/measurement-notes.md#12-december-2026-canvas-video-capture-and-webrtc) | 9 | 100.00% | 65.67% |
| [HTML popovers](docs/armature/measurement-notes.md#8-december-2026-desktop-popovers) | 126 | 92.29% | 92.25% |
| [High Resolution Time](docs/armature/measurement-notes.md#8-december-2026-navigation-and-resource-timing) | 18 | 93.73% | 87.78% |
| [Navigation Timing](docs/armature/measurement-notes.md#8-december-2026-navigation-and-resource-timing) | 58 | 89.19% | 59.19% |
| [Resource Timing](docs/armature/measurement-notes.md#8-december-2026-navigation-and-resource-timing) | 170 | 61.05% | 34.66% |

In the 30 November targeted runs, the 1,422 SVG tests scored 88.34% with the default settings and
89.18% with `--pref=layout_servo_svg_enabled`. [SVG measurement notes](docs/armature/measurement-notes.md#svg-rerun-history)

- **Character widths and ellipses.** Text inputs and textareas use the selected font's
  character advances for `size` and `cols`. Overflowing labels can show an ellipsis
  while retaining the full line for scrolling and geometry queries.
- **Text ranges and controls.** A selection within a line can report the position and advance
  of the selected glyphs. Find uses those rectangles to reveal a result several screens into
  a log. Text fields and buttons export baselines that move with their centered contents.
- **Column flex sizing.** A frame with a preferred aspect ratio can contribute height even if
  its only child is an absolutely positioned image. This restores the photos alongside the
  lead story in the [Classic site comparison](docs/armature/classic-usability.md#round-13--using-the-browser-with-assistive-technology).
- **WebGL2 texture sources and dEQP coverage**: WebGL2 image and subimage uploads now accept canvas, image, SVG,
  video and `ImageData` sources in 2D and 3D. Typed-array 3D subimages and pixel unpack buffer 2D subimages are
  supported. Twelve WebGL2 texture source directories and eight dEQP groups (456 tests) are enabled, bringing the
  full WebGL conformance score to 82.2%.
- **WebGL canvas pixels and texture uploads**: WebGL canvas snapshots now put the top row first for `toDataURL`,
  canvas consumers and texture uploads. `OffscreenCanvas` is accepted as a `TexImageSource`. Seventeen WebGL canvas
  conformance tests that previously failed or ended in error now complete successfully, including 200 subtests
  previously expected to fail.
- **WICG [Observable API](https://wicg.github.io/observable/)**, behind the `dom_observable_enabled` preference
  (off by default; enabled for the tests by `tests/wpt/meta/dom/observable/__dir__.ini`): `Observable`, `Subscriber`,
  `EventTarget.when()`, every operator, and `Observable.from()` for Observables, iterables, async iterables and
  promises. `tests/wpt/tests/dom/observable` went from 523 failing subtests to 1.
- **WICG [EyeDropper API](https://wicg.github.io/eyedropper-api/)**: `EyeDropper` and `open()`. The abort
  path is implemented (an already-aborted signal rejects `open()`'s promise immediately with the signal's
  reason; a later abort rejects it via the registered abort algorithm). Color sampling is pending for want
  of eye-tracking hardware. The tentative abort-signal WPT test passes both subtests.
- **HTML reflecting attributes**: about 130 missing IDL attributes (table, table cell, row and column, heading and
  `body` colors, `ol`/`li`/`dl`, `embed`/`object`/`param`/`area`, frames, `marquee`, form controls, `meta.media`,
  `a.download`/`ping`, `enterKeyHint`, `inputMode` and more). The 11 automated `html/dom/reflection-*` files now
  pass all 61,302 subtests, down from about 5,300 failures. Table `span`, `colSpan` and `rowSpan` keep the assigned
  content attribute while clamping the reflected value, fixing 38 subtests. HTML floating-point reflection now
  parses numeric prefixes after ASCII whitespace and serializes exponent values as JavaScript does; `textarea`
  positive-value fallback, negative `pre.width`, and empty `track.kind` reflection close the remaining 47 failures
  in the seven-file baseline. The enumerated ARIA attributes (`ariaBusy`, `ariaLive`, ...) are behind the
  `dom_aria_enumerated_reflection_enabled` preference.
- **Fetch priority reflection**: `fetchPriority` reflects `fetchpriority` on HTML `img`, `link` and `script`, and SVG
  `image` and `script` elements. All 10 focused subtests now pass across five files.
- **WebRTC**, behind the `dom_webrtc_enabled` and `dom_webrtc_transceiver_enabled` preferences (off by default): the
  transport is the pure-Rust `webrtc` crate (0.21, Sans-I/O rewrite) in `servo-media-webrtc-rs` (enabled with the
  GStreamer media backend and with the dummy backend used on other platforms; the older GStreamer `webrtcbin` backend
  remains available when the `webrtc-pure-rust` feature is off). `RTCPeerConnection` now exposes offer/answer
  negotiation (`createOffer()` including the `iceRestart` option, `createAnswer()`, `setLocalDescription()` including
  its parameterless form reusing the last created offer or answer, `setRemoteDescription()`, `restartIce()`),
  configuration (`getConfiguration()`, `setConfiguration()`, `getDefaultIceServers()`, STUN/TURN URL and TURN
  credential validation, and bundle/rtcp-mux policy checks), the connection, ICE, gathering and signaling states with
  their events, `onicecandidateerror`, minimal `RTCIceTransport`/`RTCDtlsTransport`/`RTCSctpTransport` objects, a
  minimal `getStats()` (`RTCStatsReport` with `type`/`id`/`timestamp` entries), transceivers, senders and receivers
  (`addTrack()` (reusing a never-used sender of the same kind), `removeTrack()`, `addTransceiver()`, `getTransceivers()`,
  `getSenders()`, `getReceivers()`, sender and receiver capabilities, sender parameters, `setStreams()`), `RTCTrackEvent`,
  data channels (`createDataChannel()`, `binaryType`, `bufferedAmount` and `bufferedAmountLowThreshold` with
  `bufferedamountlow` events), and ICE candidates (`addIceCandidate()` resolving `sdpMid`, updating the stored remote
  SDP, validating the username fragment, and queueing candidates that arrive while a `setRemoteDescription()` is in
  flight). Servo-to-Chromium data-channel interop (including empty messages) has been smoke-tested.
- **Selectable media backends**: the default servoshell build uses the FFmpeg backend (`media-ffmpeg`, via
  `ffmpeg-the-third`), which covers WebM/WebCodecs today. The pure-Rust backend (`media-rust`: Symphonia audio
  decode including Opus, cpal output, mp4parse demux and rav1d AV1 software decode) and the GStreamer backend
  (`media-gstreamer`) remain available behind their features; the pure-Rust WebRTC transport is used with the
  new backends. The new backends decode incrementally on a decode thread (playback starts before
  end-of-stream), support live `getUserMedia` capture (cpal audio input, `shiguredo-video-device` camera
  capture feeding `<video>`, canvas capture and WebRTC senders; decoded Opus/VP8 received over WebRTC is
  played through the same track plumbing), and MSE playback decodes appended buffers incrementally.
  The FFmpeg player now retains compressed video packets and decodes pictures on demand.
  Video-only playback can run without an audio output device. Compressed data and decoded
  audio still grow with the length of the stream.
  Hardware decode is not yet wired up (Vulkan Video is the planned cross-platform path, to be validated on
  a machine whose GPU exposes `VK_KHR_video_decode_queue`).
- **`ProcessingInstruction` attributes** (`getAttribute()`, `setAttribute()` and friends), behind the
  `dom_processing_instruction_attributes_enabled` preference: all 140 focused subtests pass. An
  `xml-stylesheet` processing instruction now updates its style sheet when inserting or removing the document
  element changes whether the instruction is in the prolog.
- **Events**: `DragEvent`, `DeviceMotionEvent` and `DeviceOrientationEvent` and their `createEvent()` aliases; the
  `<body>`/`<frameset>` window event-handler attributes now forward `onblur` and the frameset handlers.
- **MIME types**: `Blob`/`File` types now parse and serialize as MIME types per the MIME Sniffing standard, so
  `new Blob([], {type})` keeps parameter-value case, quotes values that need it, and rejects invalid types.
  Request and Response `blob()` preserve MIME parameter values, including their case and non-ASCII characters,
  and navigation quotes parameters it re-parses (so `charset` is no longer lost). DOM `Headers` keeps the control
  bytes permitted by Fetch even when the HTTP library cannot store them; this makes 186 more MIME parsing subtests
  and nine header normalization subtests pass. `mimesniff/mime-types/parsing` went from 1,916 failing subtests to
  1,208, then to 4.
- **[Popover API](https://html.spec.whatwg.org/multipage/popover.html)**, behind the `dom_popover_enabled`
  preference (off by default; enabled for the tests): the `popover` attribute (`auto`, `manual` and `hint`),
  `showPopover()`/`hidePopover()`/`togglePopover()`, `beforetoggle`/`toggle` events, `popovertarget` on buttons and
  inputs, button `commandForElement` reflection and activation, light dismiss, nested popovers, and dialog and
  fullscreen integration. Open popovers now join sequential focus navigation at their invoker, including across
  slots and with explicit tabindex values. The fallback `<summary>` in a `<details>` without an explicit summary
  now participates in focus navigation, and WebDriver keys sent to an active shadow host reach its focused
  descendant. Twelve more focus subtests pass. An open popover used as the `source` of another popover now remains its
  ancestor, preserving auto and hint stacks; six more subtests pass. Canceled form resets no longer block later
  resets, empty labels inside invoker buttons allow button activation, and pointer events on disabled controls now
  light-dismiss open popovers; six more subtests pass. Light dismiss now ignores right clicks and touch scrolls, and
  leaves a popover open if its press target is removed; three more subtests pass. Activation now uses the original
  click target across shadow boundaries, so a nested popover stays open when clicked; one more subtest passes.
  A displayed popover with an otherwise generic accessibility role now maps to `group`, and its role updates when
  display or the `popover` attribute changes; two more subtests pass. `html/semantics/popovers` has 25 failures in
  the latest run, down from 3,902. Pressing Escape now also closes
  dialogs and close watchers.
- **WebCrypto hybrid KEMs**: MLKEM768-P256 and MLKEM1024-P384, next to the existing MLKEM768-X25519. The
  `WebCryptoAPI/modern-algos` tests have no failures left (2,036 fixed).
- **Streams**: async iteration of `ReadableStream` (`for await`, `values()`) and `ReadableStream.from()`, built on new
  generic support for `async_iterable` declarations in the WebIDL code generator: 320 failing subtests down to 0.
- **`HTMLElement.draggable`** (323 subtests), **fractional `MouseEvent` coordinates** as CSSOM View specifies (433),
  and the current HTML rules for **valid custom element names** (113). Element names with code points above U+10FFF,
  such as most emoji, are no longer rejected.
- **Editing commands** (`document.execCommand`, behind Servo's `dom_exec_command_enabled` preference):
  `justifyCenter`/`justifyFull`/`justifyLeft`/`justifyRight`, `insertOrderedList`/`insertUnorderedList`, `outdent`,
  `formatBlock` and `insertHTML`, plus fixes to the shared editing algorithms (line-break visibility, splitting a
  parent, sublist normalization, the backColor/hiliteColor value override) and the `align` attribute of table sections,
  rows and cells. The `editing` tests went from 23,799 failing subtests to 15,304.
- **SVG image sizing**: SVG images get their natural width, height and ratio from the outermost `svg` element as SVG 2
  specifies, and `img.naturalWidth`/`naturalHeight` follow the default sizing rules. `naturalWidth-naturalHeight-width-height`
  went from 182 failing subtests to 0, and about 340 more pass in the image, background, sizing and SVG tests.
- **Vendored Stylo**: Stylo, Servo's CSS engine, is vendored in `third_party/stylo/` as an unmodified import plus a
  log of every Armature change (`third_party/stylo.md`), so changes can be ported to and from upstream Stylo.
  `./mach test-tidy` checks that the log matches the actual diff.
- **CSS features behind Stylo preferences**: Servo now exposes 65 of Stylo's own `layout.css.*` preferences (52 are on
  in experimental mode; the rest would reach unimplemented layout code). About 50 standard properties that Stylo
  built only for Firefox are enabled behind new preferences: scroll snapping, `scroll-margin`/`scroll-padding`,
  `scrollbar-gutter`, `overflow-anchor`, scroll and view timelines, the SVG presentation properties, `accent-color`,
  `print-color-adjust`, `image-orientation`, `contain-intrinsic-size`, `content-visibility`, `break-*`, column rules,
  `counter-set`, `margin-trim`, `resize`, `field-sizing`, `shape-*`, `offset-*` (motion path), `transform-box` and
  `text-decoration-skip-ink`. In layout, `scrollIntoView()` honours scroll margin and padding, `transform-box` works,
  the SVG properties are mapped from presentation attributes, and lists use the `list-item` counter (including
  `<ol start reversed>` and `<li value>`). Most of the others are parsed, computed, serialised and animated but not
  laid out. The previously run CSS tests have about 5,300 fewer failing subtests, and newly enabled parsing and
  animation directories add 6,807 passing subtests.
- **Balanced flex lines**: Experimental `flex-wrap: balance` minimizes squared unused main-axis space while preserving
  the normal wrapped line count or the `flex-line-count` minimum. Intrinsic sizing accounts for balanced lines and
  flex items measure against the cross-axis space available to each line. The focused `css-flexbox` run gains 41.0
  passing test-equivalents, with 35 new reftest passes and no status regressions.
- **CSS aspect-ratio sizing**: Non-replaced blocks, atomic inline boxes, and absolutely positioned boxes transfer
  definite width or height through their preferred aspect ratio. The ratio-dependent size retains its content-based
  automatic minimum where applicable, including for flex containers and items. Maximum block sizes also constrain
  automatic inline sizes through the ratio in absolute positioning. The targeted `css-sizing/aspect-ratio` run gains
  60.844 passing test-equivalents across 295 tests against the 12 November CSS baseline.
- **Absolute positioning in block flow**: The static-position rectangle now spans the parent block's inline size,
  and its child uses `justify-self` and `align-self` when both insets in an axis are `auto`. This makes two
  `css-align/abspos` reftests pass.
- **Vertical absolute positioning**: Out-of-flow placeholders resolve to the paragraph bidi level, and vertical-rl
  static-position rectangles measure their block offset from the containing block's right edge. The focused
  writing-mode, static-position and grid-alignment sweep found 38 newly passing tests against the previous CSS run.
- **Top-layer static position**: Open popovers use the initial containing block as their static-position rectangle.
  Experimental WPT runs enable the existing popover API. Four CSS Position reftests now pass; vertical writing-mode
  variants still expose a separate root-flow placement issue.
- **SVG fill-box transform origins**: Inline SVG rasterization resolves percentage `transform-origin` values against
  the source element's fill box when `transform-box: fill-box` is selected. All 46
  `svg-origin-relative-length` reftests and one `transform-box` reftest now pass.
- **CSS counters and counter styles**: Layout resolves `counter-reset`, `counter-increment`, `counter-set`, implicit
  `list-item` increments and generated counter content in tree order on first use during box construction. It renders
  common built-in styles, `symbols()` and named `@counter-style` systems, including additive systems, named fallbacks,
  marker prefixes and suffixes, negative, range, and pad descriptors, styles scoped to shadow roots, and declarations
  from `::part` rules. Negative `calc()` additive weights compute as zero. Predefined Greek,
  kana, CJK, Armenian, Georgian, and Hebrew representations are supported, along with the required limited-range
  Japanese, Korean, and Chinese longhand forms. The 866-test counter, list and generated-content rerun gained 195.6
  passing test-equivalents against the preceding full CSS run; a subsequent focused run fixed its one shadow-scoping
  regression and all four focused shadow-reference tests pass.
- **Generated quote nesting**: Quote depth now follows generated content through the flattened element tree,
  including `no-open-quote` and `no-close-quote`. Style-contained subtrees keep their quote changes inside the
  subtree. The focused `CSS2/generated-content` and `css-content` runs gain 43 passing reftests, and all nine focused
  quote-containment cases pass.
- **Emergency text wrapping**: `overflow-wrap: anywhere`, `overflow-wrap: break-word`, and `word-break: break-word`
  can break overflowing text at grapheme boundaries while retaining the original shaping and normal break priorities.
  `anywhere` and `word-break: break-word` also contribute those opportunities to min-content sizing. The 2,394-test
  `css-text` and `CSS2/text` rerun gains 54 passing test IDs against the original CSS baseline without regressions.
- **Block-container margin trimming**: `margin-trim: block-start`, `block-end`, and `block` discard adjacent child
  margins, including margins collapsed through empty blocks. The focused 106-test directory gains 32 passing reftests.
- **Principal writing mode and vertical absolute positioning**: an eligible HTML body supplies the root's used writing
  mode and the initial containing block's writing mode. Containment and `display: none` prevent body propagation.
  Vertical-rl absolute boxes now resolve physical horizontal insets from the right block-start edge. A 3,003-test
  focused run gained 34 passing reftests against the preceding full CSS run, with one reproducible regression.
- **Vertical logical geometry**: layout converts right-to-left block and bottom-to-top inline coordinates using their
  physical start edges, including inverse point and rectangle conversions and signed vectors. This replaces special
  handling in absolute positioning and gains 71.6 passing test-equivalents in the comparable CSS run, chiefly in
  vertical writing modes and alignment.
- **Orthogonal in-flow sizing**: blocks whose writing mode crosses the parent's axes establish an independent
  formatting context. Layout sizes their content in their own writing mode, then positions the result in the
  parent's mode. A focused writing-mode run gained 99 passing reftests, and the comparable full CSS run gained 94.6
  passing test-equivalents after regressions. Row flex intrinsic sizing now supplies a containing block when an
  orthogonal child needs a block-size layout.
- **Orthogonal intrinsic contributions**: when a flow block crosses its parent's axes, its intrinsic width comes
  from its block content size after resolving its orthogonal inline size. Twelve shrink-to-fit subtests, nested
  orthogonal flows, and dynamic percentage padding now pass; the comparable full run gains 16.5 passing
  test-equivalents in writing modes.
- **CSS grid lanes**: Experimental WPT runs enable `display: grid-lanes`. Layout uses grid track sizing in the lane
  axis, then places each in-flow item after the previous item in its shortest eligible lane. Both row and column
  lanes, gaps, spans, explicit lane placement, and natural item sizing in the stacking axis work. Direction values
  select the lane axis, reverse track preference, and reverse fill. The 1,005-test
  grid-lanes suite rose from 133.93 to 380.17 passing test-equivalents across these changes; the
  surrounding grid and display suites had no status changes outside grid lanes. Trailing single-lane items in
  auto-sized column lanes now honor end, center, and stretch alignment. The latest focused run reached 412.54
  passing test-equivalents. Subgrid, intrinsic auto-repeat, dense packing, and other older grid-lanes properties
  still need work.
- **Vertical CSS Grid layout**: Grid tracks and item positions follow the container's inline and block axes in
  vertical writing modes. Item dimensions, margins, padding, borders, and self alignment map back to physical
  sides. The full CSS run gains 79.0 passing test-equivalents, while one vertical Grid Lanes alignment reftest still
  needs an intrinsic-size correction.
- **Vertical inline baselines and default block margins**: replaced inline boxes without a content baseline use
  the center of their margin box in vertical text. Default paragraph and similar block margins follow the block
  axis. The focused writing-modes run gains 67 passing reftests, primarily vertical-lr absolute-position cases.
- **SVG documents and SVG scripts**: navigating to an `image/svg+xml` resource creates an SVG document (it used to
  be shown as an image inside an HTML page, with no DOM or scripts), and SVG `<script>` elements run, sharing the HTML
  script processing model (`SVGScriptElement`, `document.currentScript`). Of the 256 testharness tests written as
  `.svg` files, which all errored, 249 now complete, with about 1,300 passing subtests. SVG scripts inside inline
  `<svg>` in HTML documents run too. `svg` elements fire `load` once parsed (`<svg onload>`), and SVG `<image>`
  elements fetch their image and fire `load` or `error`.
- **Vendored html5ever**: the HTML parser is vendored in `third_party/html5ever/` with a change log
  (`third_party/html5ever.md`), checked by `./mach test-tidy` like the Stylo one. Its changes implement the
  parsing rules for SVG `script` end tags and self-closing `<script/>` in SVG, which upstream had not implemented,
  tell Servo about every element the parser closes, and give the `xmlns` attribute of inline SVG and MathML no
  prefix (it had the empty prefix, so its `name` was `":xmlns"`).
- **Processing instructions in HTML**: the HTML parser now parses `<?target data?>` into a `ProcessingInstruction`
  node, following the HTML Standard's new tokenizer states (it used to make a bogus comment; `<?xml ...>`,
  `<?xml-stylesheet ...>` and invalid targets still do). This fixes all 83 `processing-instructions` html5lib tree
  construction subtests in each of the three html5lib test files, 12 more html5lib subtests, the 20 parser subtests of
  the `ProcessingInstruction` attributes test, and 52 Sanitizer API subtests. The XML parser no longer creates a
  `ProcessingInstruction` node for the XML declaration (`<?xml version="1.0"?>`).
- **`xml-stylesheet` processing instructions**: `<?xml-stylesheet href="..."?>` in the prolog of a document now loads
  and applies its style sheet, as CSSOM requires: its pseudo-attributes (`href`, `type`, `media`, `title`,
  `alternate`, with character references) are parsed, `ProcessingInstruction.sheet` returns the sheet,
  `StyleSheet.ownerNode` can be the processing instruction, and the sheet blocks scripts in documents parsed by the
  XML parser. Changing the data reloads the sheet and removing the node removes it. This fixes 4 subtests,
  among them `ProcessingInstruction-escapes-1.xhtml` and `xml-stylesheet-blocking.xhtml`.
- **Referrer of style sheet resources**: images, fonts and imported style sheets that an external style sheet
  refers to are fetched with the style sheet's URL as the referrer and the referrer policy of its response, as the
  Referrer Policy spec requires (they used the document's). Stylo's URL data now carries that referrer (Stylo change
  AS-501). This fixes 11 subtests in `referrer-policy/css-integration`; the SVG ones there still fail because Servo
  does not fetch external SVG resources such as `fill: url(file.svg#paint)`.
- **CSS import encoding**: `@import` now uses the encoding actually selected for its parent style sheet as its
  fallback, including through nested imports. Four focused subtests cover HTTP `charset`, `@charset`, UTF-16 BOMs,
  and a second import level; all 21 nearby CSS charset tests still run as expected.
- **XML serialization**: `XMLSerializer`, `innerHTML` and `outerHTML` in XML documents, and the drawing of inline SVG
  now use an implementation of the [DOM Parsing](https://w3c.github.io/DOM-Parsing/#xml-serialization) XML
  serialization algorithm instead of xml5ever's serializer. It keeps namespaces with prefixes and `xmlns`
  declarations as the spec says, escapes attribute values (`<`, `>`, `"`, tabs and newlines), writes doctypes with
  their public and system IDs, and makes `innerHTML`/`outerHTML` throw `InvalidStateError` for markup that would not
  be well-formed. 48 failing subtests and 14 reftests now pass in `domparsing`, `html/syntax`, the
  `ProcessingInstruction` tests and the SVG tests, among them inline SVG `<image>` elements with `data:` URLs that
  contain `<`. Inline SVG `<use>` also follows `xlink:href`. `XMLHttpRequest.send()` with an XML document uses it
  too (it used the HTML serializer), which fixes 4 `xhr` subtests.
- **Vendored xml5ever**: the XML parser is vendored in `third_party/xml5ever/` with a change log
  (`third_party/xml5ever.md`), checked by `./mach test-tidy` like the other vendored copies. Parsed XML documents now
  keep their namespace declarations (`xmlns`, `xmlns:p`) as attributes, in source order, which fixes 10 more
  `XMLSerializer` subtests and 7 `Node.lookupPrefix()` subtests.
- **Vendored markup5ever and CDATA sections**: markup5ever, which holds the interface (`TreeSink`) through which
  both parsers build the DOM, is vendored in `third_party/markup5ever/` with its own change log
  (`third_party/markup5ever.md`). A new `TreeSink` method lets the XML parser create CDATA sections, which it used to
  turn into text: `DOMParser` now produces `CDATASection` nodes (also empty ones), and CDATA sections survive a parse
  and serialize round trip, which fixes 14 `domparsing` subtests.
- **CSS `zoom`**: the `zoom` property, which Stylo supports and Armature enables, now works with the CSSOM.
  `element.style.zoom` and `getComputedStyle(element).zoom` exist (Stylo change AS-503); the client, offset and scroll
  geometry of an element (`clientWidth`, `offsetTop`, `scrollWidth`, `scrollTop`, `scrollTo()` and the rest) and the
  lengths that `getComputedStyle()` takes from layout are in unzoomed CSS pixels, as the CSS Viewport spec requires;
  and Stylo now zooms the `thin`/`medium`/`thick` line widths, the initial values of the line widths, `font-size` and
  `stroke-width`, and explicitly inherited lengths of many more properties (AS-502, AS-504 and AS-505). The `css-
  viewport` tests, which are mostly about zoom, now run: 143 tests, of which 83% pass.
- **CSSOM border-box sizes**: `getComputedStyle()` now reports the used border-box width and height when
  `box-sizing: border-box`, including when padding and borders exceed the specified size. This fixes the
  `css/css-values/lh-unit-004.html` subtest for a `<select>` whose width uses `lh`.
- **Style sheet encoding**: an external style sheet without a byte order mark, an `@charset` rule or a charset in its
  `Content-Type` is decoded with its environment encoding (the `charset` attribute of its `<link>` or pseudo-attribute
  of its `xml-stylesheet` processing instruction, and otherwise the document's encoding) instead of UTF-8. This fixes
  all 11 failing `css-syntax/charset` tests and 4 `CSS2/syntax` tests.
- **Keyframe offsets**: in keyframes given to `element.animate()` and `KeyframeEffect`, `offset` is the keyframe
  offset again and the CSS `offset` property is `cssOffset`, as the Web Animations spec says (enabling the motion path
  properties had made `offset` name the CSS property, which broke about 50 subtests).
- **CSS Box Alignment flow aliases**: `flow-start` and `flow-end` parse for the six alignment longhands and the
  `place-*` shorthands. Specified styles keep their spelling, while computed styles serialize both these values and
  `flex-start`/`flex-end` as `flow-start`/`flow-end` (AS-517). In the focused 54-file WPT run, 112 subtests newly pass,
  including alignment parsing, computed serialization and discrete Web Animations comparisons.
- **Animated opacity clamping**: keyframe opacity values remain out of range through interpolation and effect
  composition, then the final CSS and SVG opacity values are clamped to `[0, 1]` (AS-518, AS-519). All 10 previously
  failing subtests in the two focused Web Animations clamping tests pass, and the SVG `stop-opacity` and
  `stroke-opacity` accumulation cases still clamp.
- **Precise animated color extrapolation**: color mixing retains double-precision weights for absolute colors
  (AS-522), so large extrapolation progress no longer loses the difference between opposite weights. All four
  previously failing `filter-interpolation-002.html` drop-shadow subtests now pass; the focused CSS color animation
  interpolation and composition tests still match their expectations.
- **Images in embedded elements**: `<embed src>` and `<object data>` resolve image URLs and use the image cache's
  natural dimensions for `object-fit` and `object-position`. In the 85-file CSS Images reftest run, 81 tests newly
  pass; eight related `object-position` reftests also pass. Four tentative `contain-intrinsic-size` cases still fail.
- **SVG video posters**: `<video poster>` keeps an SVG image as a vector until layout knows its `object-fit` size,
  then rasterizes it at that size. All 30 previously failing SVG poster object-fit reftests and two related
  `object-position` reftests now pass, while the focused PNG poster regressions remain passing.
- **Grid self alignment**: `self-start` and `self-end` align grid items to the physical sides of their own writing
  mode, including vertical and right-to-left items. The CSS Grid alignment directory gains 1.74 passing
  test-equivalents across five tests in a 454-test rerun, with no regressions against the earlier CSS-only run.
- **Direct-line `line-clamp`**: layout suppresses lines after the requested count, sizes the block to the retained
  lines and appends a default ellipsis when it fits after simple text. Stylo now parses `-webkit-line-clamp` in Servo
  so it participates correctly in the cascade (AS-524). A 934-test CSS Overflow run gains 22.4 passing
  test-equivalents, including 21 reftests. Clamped inline blocks now export the last visible line's baseline, making
  one more reftest pass in a 324-test `line-clamp` rerun. `line-clamp: auto` now derives the number of visible direct
  lines from the used block-size limit, passing 15 more reftests in a focused rerun. Clamp counting now ignores phantom
  lines, and direct text lines can show custom block ellipsis strings or an ellipsis after a line break. Nine more
  reftests pass in the next focused rerun. Full direct-text lines now displace words at soft wrap opportunities and
  trim removable whitespace before inserting the ellipsis. When wrapping is disabled, the ellipsis can replace the
  entire line. Six more reftests pass in the next focused rerun. A leading out-of-flow block stays in the direct
  inline formatting context, so four more abspos and fixed-position reftests pass without changing the other
  320 line-clamp results. A numbered clamp with `auto` also stops at the block-size limit when that comes first,
  passing one more reftest in a 324-test focused rerun.
- **CSS container queries**: Stylo parses `@container` rules (AS-525), layout exposes the query container's content-box
  size and repeats style and layout when query results change, and script exposes `CSSContainerRule` with its
  conditions. Both `container: panel / inline-size` and the two longhands work in desktop web chrome.
  The shorthand shares the container query preference (AS-546). Its parser gained 57 subtests
  across seven pages in the 320-test CSS Conditional container-query directory.
- **Scoped CSS rules**: `@scope` is enabled in the WPT experimental mode, and `CSSScopeRule` exposes the parsed
  `start`, `end` and nested rules. All 43 `at-scope-parsing.html` subtests and all 13 `scope-cssom.html` subtests pass;
  the 45 direct scope tests in CSS Cascade gain 21.44 passing test-equivalents.
- **Resolved transform serialization**: `getComputedStyle()` chooses `matrix()` or `matrix3d()` from the resulting
  matrix, including for the legacy `-webkit-transform` alias. In the focused seven-file WPT run, 15 transform-related
  subtests newly pass across CSS Transforms and Web Animations.
- **Web Animations API**, on in the desktop shell and in experimental mode (`dom_web_animations_enabled`): `Animation` has the playback model of
  the spec (`play()`, `pause()`, `finish()`, `cancel()`, `reverse()`, `updatePlaybackRate()`, `currentTime`,
  `startTime`, `overallProgress`, `playbackRate`, `playState`, `pending`, the `ready` and `finished` promises, and
  `finish` and `cancel` events), effects compute their timing (`getComputedTiming()`, including effect `startTime`),
  `KeyframeEffect` takes timing options, property-indexed
  keyframes (including nullable offset arrays, number-valued `calc()` offsets and CSS custom properties) and a
  composite operation, and
  its copy constructor preserves the target, keyframes, composition and timing, including a snapshot of CSS animation
  keyframes. `iterationComposite: accumulate` builds on the final keyframe value across script animation iterations.
  Easing values are fully parsed and serialized, and exceptions from keyframe property getters propagate.
  `element.animate()` plays the animation. Custom properties also affect computed style and `commitStyles()`.
  Animations created by script now change the style of their targets, including `::before` and `::after` even when
  they generate no box. Retargeting an effect moves it between elements and pseudo-elements without leaving an old
  effect behind (AS-515). Stylo resolves their keyframes and composites them (`replace`, `add` and `accumulate`)
  over CSS animations (AS-506). The "Web Animations" and
  "Compositing Web Animations" subtests of the interpolation tests throughout `css/` went from about 12,100 failing
  to about 2,300, and `web-animations/interfaces`
  from 625 failing subtests to 49 in the 47-file interface run (822 passing subtests).
  Constructed `DocumentTimeline` objects now use the document's sampled animation clock and their origin offset,
  while `AnimationTimeline.duration` is exposed as null for document timelines. Seven previously expected failures
  pass across the constructor, duration and IDL tests; the full 207-test `web-animations` run has no new failures.
  Keyframe sequences now read every keyframe and property before reporting an invalid easing, so both ordering
  subtests in the focused WPT pass. Playback events now sort by scheduled time and CSS composite order, and the
  event queues are snapshotted before callbacks run. Four event-ordering subtests now pass, the focused 19-test timing
  and CSS event run matches expectations, and the full 207-test `web-animations` run has no new failures. Animation
  ticks now wait for the 120 Hz refresh interval when the previous frame was too recent, so finish events for CSS
  transitions, CSS animations and script animations arrive in composite order. All nine subtests of the focused event
  timing test pass; the 225-test animation and frame-callback run has no new failures.
- **`CSSAnimation`, `CSSTransition` and `getAnimations()`**: CSS animations and transitions are now `CSSAnimation`
  and `CSSTransition` objects that `Document`, `ShadowRoot` and `Element.getAnimations()` return in composite order,
  so script can pause, seek, reverse, finish or cancel them and read their timing and keyframes
  (`KeyframeEffect.getKeyframes()`). `Element.getAnimations({pseudoElement})` selects the matching pseudo-element
  and rejects invalid selectors. Script times animations with the same playback model as other animations; Stylo
  still generates them from the computed values and samples them at the progress script gives it (AS-507).
  `animation-play-state` and the `animation-*` properties keep applying until script overrides them with `play()`,
  `pause()` or `updateTiming()`, and their events (`animationstart`, `animationiteration`, `animationend`,
  `animationcancel`, `transitionrun`, `transitionstart`, `transitionend` and `transitioncancel`) follow the
  phase changes of CSS Animations 2 and CSS Transitions 2, sorted by their scheduled time, and carry the animation
  in `animation`. Animations with a zero duration now exist and fire their events. `css-animations` went from 63.5%
  to 84.7% and `css-transitions` from 60.9% to 83.2%, and the animated reftests that wait for
  `document.getAnimations()[0].ready` now run instead of timing out.
- **Replaced animations, `persist()` and `commitStyles()`**: every update of the animations of a document removes the
  finished animations whose effects later animations fully cover (comparing physical longhands, so logical properties
  and shorthands count), which sets their `replaceState` to `removed`, takes them out of style and
  `getAnimations()`, and fires `remove` events after the `finish` events. `persist()` brings one back, and
  `commitStyles()` writes the result of the effect stack up to the animation into the `style` attribute as one
  change, counting animations exactly at the end of their active interval as filling, as other engines do. All of
  `web-animations/` now runs (it was mostly skipped), and the Web Animations area went from 64.6% to 86.7%.
- **The SVG DOM**, which had almost no members: the animated value types (`SVGAnimatedLength`, `-Number`,
  `-Integer`, `-Boolean`, `-Enumeration`, `-String`, `-Angle`, `-Rect`, `-PreserveAspectRatio`, `-LengthList`,
  `-NumberList` and `-TransformList`) with `SVGLength`, `SVGAngle`, `SVGNumber`, `SVGPreserveAspectRatio`,
  `SVGTransform` and the list interfaces, which reflect their attributes and synchronize their items with them as
  SVG 2 specifies; the attributes of every element interface (shapes, gradients, patterns, markers, filters, text,
  `href`, `viewBox`, `preserveAspectRatio`, `points`, `transform`, `requiredExtensions`, `systemLanguage` and the
  hyperlink members of `<a>`); 39 element interfaces that were missing (filters and their primitives, `clipPath`,
  `mask`, `marker`, `foreignObject`, `textPath`, `style`, `view`, `switch`, `title`, `desc`, `metadata`, `mpath`);
  and `getBBox()`, `getCTM()`, `getScreenCTM()`, `getTotalLength()`, `getPointAtLength()`, `isPointInFill()`,
  `isPointInStroke()` and the character methods of text elements (`getNumberOfChars()`, `getExtentOfChar()` and
  so on). Servo draws SVG with resvg, so layout knows nothing about SVG geometry; these compute it from the attributes
  (with kurbo) and, for text, from the fonts. Lengths convert between all the units of CSS, resolving font-relative
  ones with the metrics of the element's font. `<style>` elements in SVG now apply their style sheets, SVG
  presentation attributes map to CSS properties, and hit testing (`elementFromPoint()` and the targets of
  mouse events) finds the shape under the point inside an `svg` element, which layout treats as one box. `SVGLength`
  preserves unresolved `var()` text and reports an unknown unit with a zero numeric value until script replaces it.
  Eight more SVG styling subtests pass, and the 97-file scripted SVG types directory matches expectations. The SVG
  area went from 36.5% to 49.2% before hit testing (the table above was measured earlier still, at 46.7%), and hit
  testing, with the SVG values of `pointer-events` that Stylo now builds for Servo (AS-508), makes about 4,700 more
  subtests pass. SVG 2 `pointer-events: bounding-box` (AS-511) now parses and hit-tests group, shape, text and image
  bounds, including their edges. Eighteen pointer-events subtests and three text hit-test subtests now pass. A
  subsequent fix makes `getPointAtLength()` return the move point of a move-only path and throw
  `InvalidStateError` for an empty path, bringing 22 more SVG subtests into conformance. The path DOM APIs
  (`getPathData()`, `setPathData()` and `getPathSegmentAtLength()`) now pass 79 more subtests across 19 SVG path
  interface files, including normalization, malformed data, mutation records and length boundaries. SVG `<image>`
  now uses resource natural dimensions for `auto` sizing in `getBBox()`, and waits for image loads before the document
  load event; all 33 focused subtests pass across two geometry files. SVG `<image>` also loads when detached and
  reflects `crossOrigin`; canvas drawing and `createImageBitmap()` use its decoded raster pixels and CORS status.
  Four SVG image CORS subtests and three image bitmap origin subtests now pass. Loaded SVG images can now be rasterized
  for canvas drawing and `createImageBitmap()` at its requested output size. Nested data URL SVGs inherit their
  embedding image viewport instead of their painted bounds. Three nested canvas reftests, two other SVG image
  reftests, the SVG bitmap resize reftest and one `drawImage()` subtest now pass. Inline SVG now paints fetched
  external images and refreshes its raster when one loads or its URL changes. Both new static and dynamic reftests
  pass, and the 82 SVG embedded and linking tests match expectations.
  Standalone SVG documents now embed fetched raster and SVG `<image>` resources in their rendering copy. Two new
  reftests pass, and an existing adopted-image reftest now passes after its stale failure expectation was removed.
  The 109-file embedded and linking run matches expectations. SVG elements now expose `dataset`, SVG links
  participate in focus navigation, and unrendered SVG definition elements stay out of it. Invalid
  `tabindex` values no longer create focusable areas where the element has no default focus behavior. The targeted SVG
  focus and dataset tests pass, alongside eight previously failing HTML focus subtests.
  `getScreenCTM()` now includes CSS transforms of the outermost `<svg>` box and its HTML ancestors, plus
  CSS transforms and padding on nested SVG viewports. Eight more SVG scripted subtests pass. Invalid tokens in SVG
  `points` attributes now clear the reflected `SVGPointList`, while an unmatched final coordinate still leaves
  complete points in place. SVG-created points and rectangles now reject non-finite coordinate assignments, while
  ordinary DOM geometry objects still accept them; animated SVG point-list items throw when modified. Eight more
  subtests pass since the CTM work. SVG `lh` and `rlh` lengths now resolve against the element and root line heights,
  including `normal` from the first available font. Four more SVG scripted subtests and one CSS line-height subtest
  pass. `isPointInFill()` now includes points on circle, ellipse, path and line boundaries, so another SVG scripted
  subtest passes. `SVGFECompositeElement` now reflects the `lighter` operator through its animated enumeration, and
  SVG text geometry removes CSS zoom from font metrics when answering `getBBox()`. SVG path geometry now uses the
  computed CSS `d` coordinates directly, preserving path length precision after `setPathData()` without changing
  CSSOM `d` serialization. Three more scripted subtests pass from these fixes; the 97-file cluster now has 11
  failures, down from 19.
  SVG geometry DOM methods now use computed CSS position and size for circles, ellipse centers and rectangles,
  including percentages and live style changes. Seven focused subtests pass, and a 129-file SVG geometry regression
  run matches expectations.
  SVG `<image>` and `<foreignObject>` bounding boxes now use CSS geometry positions and sizes, while image `auto`
  dimensions still use natural dimensions. Three more focused subtests pass, and the 107-file SVG scripted and image
  sizing run matches expectations.
  Rounded `<rect>` DOM geometry now follows its elliptical corner radii, including CSS overrides, percentages based
  on the rectangle size, auto radii and clamping. All seven focused subtests pass; the 131-file SVG shape, type and
  geometry regression run matches expectations.
  SVG `<script>` now exposes the `SVGURIReference.href` animated string, including `href`/`xlink:href` precedence.
  Four script-linking subtests and two SVG IDL checks now pass. The SVG IDL expectations were also refreshed for 121
  checks fixed by earlier work, and four stale scripted-geometry failure expectations were removed.
  SVG text `getRotationOfChar()` now includes CSS writing mode, Unicode vertical glyph orientation, the `rotate`
  attribute and text-path tangents, including paths supplied through `<textPath path>`. All 25 focused subtests pass,
  including 19 that previously failed. Experimental WPT runs now enable CSS `writing-mode`; the 27-file SVG scripted
  text run matches expectations after removing seven stale failure expectations in related geometry tests. The
  1,247-test CSS writing modes sweep had three unexpected test files; rerunning those files with the pref off gave
  the same results.
  Script's SVG text geometry now places characters on `<textPath>` geometry from inline `path` data or referenced
  paths, including dynamic changes, `startOffset`, `pathLength` calibration and basic SMIL path interpolation.
  `textLength` adjusts character spacing or glyph advances, and character position and hit-testing methods handle
  vertical writing modes. The 27-file scripted text run now passes 35 subtests that previously failed; two expected
  failures remain in that directory.
  SVG DOM hit testing now uses the stroked path outline, including caps, joins and dash gaps, so the six mitered
  rectangle corner cases in `elementFromPoint()` pass. The 24-file scripted interaction run has no new failures.
  SVG `stroke-width`, `stroke-dashoffset` and `stroke-dasharray` now preserve unitless numbers in specified CSS values,
  including number-only `calc()` expressions, and compute them as user-unit lengths (AS-513). Thirteen painting
  parsing subtests now pass; the 61-file painting parsing directory matches expectations.
  HTML and SVG elements now expose a live `attributeStyleMap` backed by their inline style declaration. The map
  supports reading and changing properties, and `CSSKeywordValue` is available in windows and workers. All 61 SVG
  `attributeStyleMap` subtests now pass; broader CSS Typed OM value types and iteration remain unfinished.
  `CSSStyleValue.parse()` and `parseAll()` now validate property names and values, return the first or all iterations
  of supported list-valued properties, and keep direct values associated with their property. All 21 focused parse
  and parseAll subtests pass, along with the keyword serialization case that previously lacked `parse()`.
  `CSSUnparsedValue` and `CSSVariableReferenceValue` now support string and variable fragments, indexed access,
  iteration, fallbacks and serialization in windows and workers. Custom properties in `attributeStyleMap` reify as
  unparsed values; all 11 inline style mutation callback subtests pass.
  `CSSNumericValue` and `CSSUnitValue` now expose validated CSS units, mutable numeric values and stringification,
  along with all 34 `CSS` numeric factory functions. The three focused constructor, value and factory WPT files went
  from 71 failing subtests to all passing. `CSSNumericValue.type()` reports unit base types, `parse()` handles single
  numeric tokens at double precision, and `to()` converts compatible units. Five focused typing, parsing and
  conversion WPT pages went from 74 failing subtests to 43. The seven CSS math DOM subclasses and indexed
  `CSSNumericArray` now expose constructors, operands, operators, numeric types and basic stringification in windows
  and workers. All 63 subtests in five focused window WPT pages pass, as do seven interface and worker type subtests.
  `CSSNumericValue` arithmetic now simplifies compatible unit values, builds math expressions for mixed units,
  rejects incompatible types and division by zero, and compares math values structurally. The `CSS` numeric factories
  are available in workers. The arithmetic and equality pages went from 68 failing subtests to all 78 passing in
  windows; the worker arithmetic page passes all 67 subtests. `to()` now evaluates math expressions through canonical
  unit sums, and `toSum()` converts or sorts their unit terms. The three focused conversion pages went from 22 failing
  subtests to all 49 passing, including worker conversion. `CSSNumericValue.parse()` now builds `calc()`, `min()`,
  `max()` and `clamp()` values with type validation and compatible-unit simplification. All 23 focused parsing
  subtests pass, including 10 previous failures. All 675 subtests across the numeric-objects directory's 35 window,
  worker and service worker variants pass. Directory WPT metadata enables service workers for these tests, and the
  numeric-objects directory is included in the default WPT selection.
  `CSSTransformValue` and its eight transform component classes now expose constructors, mutable values, CSS
  serialization and matrix conversion. All subtests across 12 direct WPT suites pass, including 2D matrix flattening.
  The common Typed OM property test data now loads; 239 of 244 property files reach their assertions.
  SVG anchors now navigate on click, including `xlink:href`, dynamic `target` changes, and links rendered through
  `<use>`. Their `rel` and referrer policy attributes affect navigation. Seventeen more subtests pass across four
  scripted linking files; the full 25-file scripted linking directory matches expectations.
  SVG `systemLanguage` now preserves empty comma-separated tokens in its DOM list, excludes nonmatching graphics from
  geometry, hit testing and focus, and selects the first matching `<switch>` child. The SVG rasterizer uses the
  browser's language preference, so image pixels follow the same conditions. All 27 focused parsing and matching
  subtests and the new raster and focus tests pass.
  Allowing SVG descendants to participate
  in style traversal makes CSS `d` interpolation work in dynamically styled SVG subtrees, bringing 180 more subtests into
  conformance across three path property files, plus one geometry subtest. SVG roots now have independent animation
  clocks with pause, resume and seek controls, and a simple `<animate>` child interpolates `SVGAnimatedLength.animVal`.
  The pause/seek and SVG reinsertion timing tests now pass three subtests across two files. SVG animation elements
  expose their DOM interfaces and timing methods, including scheduled begin and end instance times, interval queries,
  and SMIL clock parsing; 23 more subtests pass across four timing and clock files. A local WPT covers DOM instance
  times, frozen values after an early end, and nested SVG fragments sharing the outermost clock. Length animations
  now compose `by`, `from`/`by`, `from`/`to`, `to`, and `values` effects across SVG length units, with frozen effects
  and `additive="sum"`; 31 SVG length animation subtests pass while `baseVal` remains unchanged. Enumerated SVG
  attributes now sample discrete `from`/`to` and `values` animations, making 13 more subtests pass. Numeric and integer
  SVG DOM attributes now sample interpolated values, including optional number pairs, making eight more subtests pass;
  three invalid-value tests already passed but still had failure expectations. Scheduled SMIL begin/end events,
  `onbegin`/`onend` handlers, eventbase timing dependencies, and `<set>` length values now pass the event listener,
  begin attribute mutation, begin event, and end event tests. Basic syncbase dependencies now resolve during playback
  and paused timeline seeks, including cyclic begin/end chains and escaped dots in referenced IDs; six more timing
  tests pass. Seeking queues begin and end events when the active interval changes and skips events for intervals or
  repeats crossed entirely by the seek; eight seeking event tests now pass, and the large-time seek test also passes.
  A paused SVG clock now processes due boundaries for animations inserted at its held time without advancing the
  clock. All four SVG animation `href`/`xlink:href` linking subtests pass, and the 322-file `svg/animations` run
  matches expectations.
  Motion paths now retain double precision while sampling iteration progress and eased value intervals. All three
  `<mpath>` `href`/`xlink:href` linking subtests pass, including switching the referenced path; the combined
  394-file SVG animation and path run matches expectations.
  Repeat boundaries now dispatch `repeatEvent` and resolve `repeat(n)` dependencies, making six more repeat tests pass.
  Seeking during a repeat event preserves dependent begin events, and SVG animations honor ancestor `systemLanguage`
  conditions. SMIL now sends CSS presentation property effects, including `fill` and `d`, through the style animation
  compositor, and dispatches timing boundaries across animations in clock order. The animated `d` style leaves
  `getPathData()` on the base attribute. Discrete sampling, `keyTimes` and spline easing now share one timing
  calculation across SVG DOM values and animated style. `repeatDur` and `repeatCount` now determine the active
  interval, and repeated length and numeric animations sample each iteration with `accumulate="sum"` where requested.
  SVG string and boolean `animVal` values now follow discrete animations; a single `values` entry and an indefinite
  simple duration keep the first specified value, and CSS `visibility` uses discrete SMIL timing.
  Animated marker `orient` angles interpolate across degree, radian and gradian units; `orientAngle.animVal` and
  `orientType.animVal` also follow transitions between an angle and `auto`.
  Animated SVG length and number lists now sample `values`, `from`/`to`, `from`/`by`, additive, and repeated effects
  while keeping `baseVal` independent. Animated polygon and polyline point lists also sample these effects while
  keeping malformed animation values from replacing the base list. All eleven targeted list animation failures pass.
  SVG motion now contributes its sampled path or coordinate-pair translation and rotation to DOM geometry, including
  referenced shapes, discrete timing, key points, repeats, and zero-length paths. The 39 previously failing motion
  and related timing subtests in this selection now pass. SVG 2's `auto` ellipse radius is reflected in geometry.
  `animateTransform` now updates transform-list `animVal` and CTM from the same sampled effect, including discrete
  timing, accumulation, additive composition, and the default `translate` type. Seven more animation subtests pass.
  SVG path `d` animations now use path addition for `by` effects and accumulate compatible paths across repeats,
  while invalid or incompatible path additions leave the base value intact. Five more animation subtests pass.
  SMIL eventbase timing now observes DOM events, including bubbling and events on non-SVG elements. Effects that begin
  later take priority, and unitless SVG lengths reach the CSS compositor as lengths. Discrete `display` effects now
  resolve in Stylo. Five more selected SVG animation subtests pass and the four timeouts are gone. In the focused CSS
  display animation checks, 26 formerly expected failures now pass; other display animation failures remain.
  SVG length effects now compose by interval start time, so later frozen effects take priority even when their
  elements appear earlier in the DOM. The rewind and multiple-animation ending tests now pass.
  An immediate `beginElement()` also consumes past DOM end instance times, so an `endElement()` call on an inactive
  animation no longer prevents it from starting at the same clock instant.
  SVG geometry now samples the same animated lengths as `animVal`, so `getBBox()` reflects active length animations;
  invalid `keySplines` control points on either axis leave the animation unapplied. Both spline-limit tests pass.
  SVG length animations now evaluate `calc()` values with arithmetic precedence and SVG unit conversion, including
  viewport-relative percentages. Two additive length tests now pass, with local coverage for nested calculations,
  invalid types and changing viewport size.
  Animated SVG `viewBox` values now reach `animVal` and the geometry used by `getCTM()`; both SVGRect animation tests
  pass, along with a local transform regression test.
  SMIL length values now follow animations that target an element through `href` or `xlink:href`, including when the
  target changes; `points` animations also stop affecting the XML DOM value when `attributeType` switches to CSS.
  Other animated SVG DOM value classes now use the same external target lookup, and signed `by` changes work for
  `viewBox` dimensions. Absolute color `by` animations sample channels in sRGB, including transparent colors and
  `currentColor` effects. The multi-type additive test and two color tests now pass.
  SMIL `class` effects now participate in CSS selector matching while leaving the DOM attribute unchanged; styles
  return to the base class when the effect ends. Both affected upstream tests and a local regression test pass.
  SVG graphics elements now expose transformed client rectangles, including text ranges, while respecting hidden
  ancestors and stylesheet `display: none`. Event clicks on SVG children can reach SMIL timing, and `restart="never"`
  keeps an animation to its first interval.
  Paced numeric SMIL animations place keyframes by value distance, ignoring `keyTimes`. The SVG 2 `path-length` CSS
  property now parses, computes, and interpolates; `pathLength` presentation attributes and SMIL animations feed it.
  The focused parsing and interpolation tests gained 47 passing subtests. The SVG rasterizer now calibrates stroke
  dashes and text path start offsets with CSS `path-length` or the `pathLength` attribute. All 15 SVG path distance
  reftests now pass, including 12 that previously had failure expectations and all four CSS rendering cases.
  Computed `d` values now serialize with absolute path commands, including inherited and animated values. The five
  path serialization subtests and the last two SVG animation subtests in this selection now pass.
  CSS `d: path(...)` and `d: none` now determine rasterized path geometry; SVG DOM geometry queries also use the
  computed `d` value. XML path data is escaped when parsed as a CSS presentation hint, preserving SVG whitespace;
  malformed XML data still renders its valid prefix. Three rendering reftests, four DOM geometry subtests and one
  path number parsing subtest now pass. The `mpath.svg` reftest now renders motion along a path
  supplied by CSS `d`: the serializer writes the sampled motion transform to its rendering copy
  without changing the live element's transform attribute.
  SVG path geometry now keeps complete segments before malformed parameters, rejects trailing decimal points, and
  returns positive zero for empty paths. Empty shapes no longer enlarge their parent group's bounding box. Thirteen
  more path error-handling subtests pass across four files.
  SVG bearing commands now orient relative path segments for both rendering and DOM geometry queries. The absolute,
  relative and zero-bearing reftests pass; the 72-test `svg/path` run matches expectations.
  SVG markers at closed subpaths now bisect the incoming and outgoing directions, draw middle markers at nonfinal
  closing vertices, and avoid duplicate markers when a segment already ends at its subpath start. Four more
  `svg/painting` marker reftests pass. Arc markers now use the vertices of the original path commands instead of
  placing extra middle markers where an arc was approximated by multiple cubic curves; three more marker reftests pass.
  Markers at exact 180-degree reversals choose a consistent clockwise bisector, and repeated `closepath` commands
  retain their middle-marker vertices even when the painted path collapses them. Two more marker reftests pass.
  Non-scaling strokes are outlined in the outer SVG viewport before being mapped back to path coordinates, including
  under non-uniform transforms. Inline SVG rendering copies now carry computed CSS stroke and `vector-effect` values,
  and SVGs with automatic sizes resolve their layout viewport before outlining. Two more painting reftests pass,
  including the viewBox scaling cases. Embedded data URL SVGs with a `viewBox` now resolve non-scaling strokes in the
  fitted `<image>` viewport, even when `preserveAspectRatio="none"` stretches the image non-uniformly. Solid strokes
  are painted as strokes in that viewport, matching the raster edges of a directly drawn line. Both focused image
  reftests now pass; all 27 `svg/embedded` tests still match expectations.
  Markers sized in stroke-width units now use that same outer viewport for non-scaling strokes, passing the focused
  marker reftest. Computed CSS transforms on SVG descendants are also transferred to the rendering copy when their
  transform does not already come from an SVG attribute or motion animation.
  Seeking an SVG animation clock refreshes its cached raster image. The serializer also applies active `<animate>`
  and `<set>` presentation property values to the rendering copy, so the scripted motion and rewind/freeze reftests
  now pass.
  SVG descendant attribute and child mutations now refresh the outermost raster. SMIL presentation-property effects
  also refresh it when they start, end, or cross a discrete keyframe; four more SVG animation reftests now pass.
  Active continuous `<animate>` presentation-property and `<animateMotion>` effects now refresh the raster during
  playback. Redraw waits for the document load and initial font readiness, and screenshot capture lets the current
  frame settle. Evicting an in-flight SVG image wakes its pending listeners so canceled frames cannot block a
  screenshot. A new mid-animation fill reftest passes alongside the existing indefinite fill and motion reftests.
  Presentation hints now map `transform`, `patternTransform` and `gradientTransform` to CSS `transform`, apply
  `transform-origin` on SVG elements, and leave the SMIL `fill` attribute on animation elements out of CSS paint.
  Fourteen more SVG presentation-attribute subtests pass; the three remaining focused failures require URL-valued CSS
  `filter` support in Stylo's Servo build. All 86 path interface subtests and 33 SVG image sizing subtests pass.
  Across the same 343 SVG animation subtests,
  the broader run moved from 145 PASS / 151 FAIL / 47 TIMEOUT to 343 PASS / 0 FAIL / 0 TIMEOUT, with no previously
  passing subtest regressing. Animations excluded by `systemLanguage` or an unselected `<switch>` branch no longer
  affect their targets. The rasterized SVG copy receives sampled geometry lengths as attributes, so both `<switch>`
  animation reftests now pass. On-demand style queries resolve animation keyframes in hidden SVG
  subtrees, and the rendering copy samples effects on definitions imported through `<use>`.
  Imported IDs are tracked so changes in their source subtree refresh the visible SVG raster. The
  two hidden-symbol animation reftests now pass; the media-fragment override is the one remaining
  expected-fail reftest in the SVG animation run.
  SVG font IDs are now cached with their issuing font database, so reparsing a viewport-dependent SVG retains its
  text. A local reftest comparing viewport-dependent and fixed-size SVG text passes. The existing local `textPath`
  reference now renders; its last mismatch is one antialiased edge column.
  Cyclic SVG pattern paint references now use their declared fallback color instead of overflowing
  the image parser's stack. All 23 SVG crashtests pass, including the pattern cycle test that
  previously reported PASS immediately before the browser crashed.
- **SVG image URL fragments**: External SVG images crop `xywh` fragments in pixel or percent units, clamp the
  selection to the source image, and expose the cropped intrinsic size for CSS backgrounds and `<img>`. All 19
  spatial fragment reftests pass, including 12 that previously failed. `svgView(...)` fragments now override root
  view attributes, including `viewBox`, `preserveAspectRatio`, and `transform`; named `<view>` elements work in SVG
  data URLs loaded by `<object>`.
  The renderer resolves selected views against the image viewport, preserving aspect ratio behavior. Eleven more
  linking reftests pass, leaving 7 expected failures in the 55-test run, down from 30 before fragment support.
  Inline SVG rendering now carries resolved CSS `fill` into its rasterized copy, including animated values, and
  SVG anchors with either `href` or `xlink:href` match `:link`. Three more linking reftests pass, leaving four
  expected failures in the latest 55-test run.
- **SVG geometry properties**: Negative `r`, `rx`, `ry`, `width` and `height` presentation attributes are ignored, and
  `<foreignObject>` maps its geometry attributes to CSS properties. `getComputedStyle()` resolves the used width and
  height of SVG rectangles, images and foreign objects against their SVG viewport, including percentages and
  `calc()`. A nested `<svg>` keeps its width and height attributes for viewport sizing without treating them as CSS
  sizing declarations. All 308 subtests in `svg/geometry/parsing` now pass, including 60 that previously failed; the
  surrounding 86-file `svg/geometry` run matches expectations. The SVG image parser now accepts CSS geometry
  declarations on circles, ellipses, rectangles and images, and resolves `vw` and `vh` in nested SVG images against
  the embedding viewport. Eleven geometry reftests and both embedded viewport-unit reftests now pass; the 113-file
  embedded and geometry run matches expectations. The SVG renderer also evaluates `calc()` geometry lengths and
  percentages in the current viewport, including after a container resize. Six more reftests now pass, so all 25
  `svg/geometry/reftests` files pass; the 113-file embedded and geometry run still matches expectations. Standalone
  SVG shape geometry now resolves `vw`, `vh`, `vmin` and `vmax` against the initial viewport, including inside `calc()`.
  The existing rectangle reftest and a new `vmin`/`vmax` visual reftest pass; the 117-file focused run matches
  expectations. SVG geometry presentation attributes now defer `var()` substitution until custom properties have
  cascaded, and the rendering copy receives only those attributes' resolved geometry. Unitless substituted lengths
  remain invalid in standards mode and resolve as SVG user units in quirks mode. Four more styling reftests now pass;
  all seven `css-var-on-length-attributes` cases match expectations. The wider SVG styling, geometry, embedded image,
  path and painting run has no pass-to-fail changes against the saved baseline runs.
- **SVG bounding boxes**: `getBBox()` now includes stroked path and line outlines when requested, preserves the
  position of move-only paths and single-point polygons, measures foreign objects, and excludes images with no
  source or nonpositive dimensions. In the 97-file `svg/types/scripted` run, 22 previously failing subtests now pass
  with no passing subtest regressing. Its optional marker and clipping results now include marker content at path
  vertices, SVG clip paths (including nested paths and `objectBoundingBox` units), and legacy CSS `clip` rectangles.
  All 15 subtests in `SVGGraphicsElement.getBBox-05.html` pass; the same 97-file suite gained seven more passes,
  reaching 987 passing and 41 failing subtests with no passing subtest regressing.
- **SVG stroke hit testing**: `isPointInStroke()` now uses the stroked outline, including caps, joins, dash patterns
  and offsets, `pathLength` calibration, and non-scaling strokes. Both focused stroke files pass all subtests. The
  97-file `svg/types/scripted` suite gained six passes, reaching 993 passing and 35 failing subtests without a
  previously passing subtest regressing. A fresh run also confirmed that all seven `ellipse-auto-radii.svg` geometry
  subtests and the high-scale dashed-stroke hit test pass; their stale failure expectations have been removed.
  Stroke width, dash lengths and dash offsets now resolve percentages and `calc()` against the current SVG viewport's
  normalized diagonal, including after a `viewBox` change and under CSS zoom. Ellipse geometry now uses computed CSS
  radii, so a radius set to zero in style disables the shape. The new six-subtest percentage stroke test passes, and
  the 102-file SVG scripted regression run matches expectations. `isPointInStroke()` now includes computed CSS
  transforms on the shape and its SVG ancestors for non-scaling strokes, including nonuniform scales, skew, CSS
  overrides of presentation attributes and live transform changes. All six transform subtests pass. One 103-file SVG
  scripted run matched expectations; two font-dependent differences on a repeat run passed when rerun separately.
- **SVG clip-path hit testing**: `elementFromPoint()` now rejects shapes outside a resolved clip
  path's fill silhouette, including clips on ancestor groups, `objectBoundingBox` clips, and
  shapes referenced through `<use>`. Cyclic `<use>` references contribute no hit region. All
  three previously failing clipped-shape subtests and a new five-subtest regression test pass.
  Ten older SVG shape reftests also pass consistently after earlier geometry and stroke work;
  their stale failure expectations are removed. All 36 `svg/shapes` files and the combined
  162-file shapes, interaction and SVG types run match expectations.
- **Inherited language and relative selectors**. Changing `lang` or `xml:lang` now
  updates descendants that can match a different `:lang()`, even when the ancestor's
  computed style stays the same. Subject-only `:has()` changes can stay local.
  Sibling searches, non-subject anchors and filtered sibling indexes still include
  neighboring subtrees. Unrelated class changes skip unchanged class dependencies.
- **Thin borders at fractional zoom**. Preserve a visible device pixel on CSS boxes
  and controls at zoom levels where rounding previously dropped an edge.
- **Filtered child selector invalidation**: Attribute and pseudo-class state changes now restyle
  siblings whose index may change under `:nth-child(... of <selector>)` or
  `:nth-last-child(... of <selector>)`, including direct children of shadow roots and descendants
  of the indexed siblings. SVG rendering copies receive Stylo's resolved paint values for those
  children, since the image parser does not support the selector filter. Twenty-two CSS selector
  invalidation reftests and two SVG styling reftests now pass. The 249-file CSS and SVG regression
  run had no pass-to-fail changes against the preceding run; all 145 tests in the selector
  invalidation directory now run as expected.
- **CSS and SVG image rendering keywords**: Servo now accepts `smooth`, `high-quality`,
  `optimizequality` and `optimizespeed`, preserving their computed values. The quality values use
  WebRender's default image sampling, and `optimizespeed` uses crisp edges. Nine previously failing
  parsing, computed style and inheritance subtests now pass; all 87 nearby CSS Images and SVG
  painting parsing tests run as expected.
- **Inline SVG currentColor repainting**: Changes to an HTML ancestor's class, ID, or style now
  refresh the serialized SVG raster. Resolved fill and stroke colors use legacy sRGB syntax in the
  rendering copy so the rasterizer can paint `color-mix()` results. Both focused repaint reftests
  now pass. The SVG rasterizer also accepts case-insensitive `currentcolor` in fill and stroke,
  including after a paint-server URL. Three more paint-server reftests now pass. Gradient stops
  also accept case-insensitive `currentcolor`, so the dynamic stop-color reftest follows changes
  to the SVG root's inherited color.
- **SVG paint-server transforms**: Gradients and patterns inherit transforms from `href` templates
  when their own transform is absent, empty, or invalid. Supported CSS `transform` declarations
  also affect paint servers. Singular transforms now use the referring paint's fallback color.
  Twelve gradient and pattern reftests now pass, including three that clear a transform list
  through the SVG DOM. CSS pixel lengths in `translate()`, `translateX()` and `translateY()` now
  work on paint servers; the dynamic pattern translation reftest also passes.
- **SVG fragment references**: Percent-encoded fragment IDs now resolve in rasterized fill,
  stroke, filter, clipping, masking and `href` references. The encoded gradient fill and stroke
  reftest passes. Two gradient reftests that resize text also pass consistently after earlier
  font and rendering fixes; their failure expectations have been removed. All 33 paint-server
  reftests now match expectations.
- **SVG filter DOM tests**: The filter-effects IDL harness and `SVGFEBlendElement.mode` test now
  match the implementation. Their 492 stale failure expectations were removed; all three window
  and worker test variants run as expected.
- DOM event dispatch now skips listeners when either the event target's node document or the listener callback's
  document is no longer fully active. This also follows a node's current document after adoption. Seventeen
  previously failing subtests across the removed-frame, navigated-frame, and adopted-node event tests now pass,
  as does the detached-document `EventTarget.when()` subtest.
- Real pointer clicks on disabled form controls are suppressed even when hit testing lands inside the control's
  shadow tree. Servoshell no longer treats an open `<select>` menu as a WebDriver user prompt. All nine subtests in
  the disabled-element event dispatch test now pass, including clicks on disabled and re-enabled controls.
- WebDriver clicks on options in a single-select control now set the clicked option's selectedness. The full
  option-click test file passes all 11 subtests, including five that previously failed for single-select controls.
- `AbortController.abort()` now rethrows an exception from an abort algorithm, and `Document.contentType` returns only
  the essence.
- `./mach fmt` and the crown GC-rooting lint pass, and the tested directories have no unexpected results other than a
  few tests that also fail or are flaky on the unmodified tree.

| Targeted selection | Tests | Armature | Firefox 161.0 |
|---|--:|--:|--:|
| Media Source Extensions follow-up cases | 8 | 0.00% | 90.62% |
| File API object URLs | 16 | 83.97% | 99.53% |
| HTML media-element event smoke tests | 2 | 75.00% | 100.00% |

## Spec support

Desktop API availability as of December 2026. “Yes” means the core API is available. “Partial” indicates known
implementation gaps, and “Experimental” means a flag or preference is required. “Undocumented” means Servo's
public sources don't establish a status. Availability can vary by platform, hardware, and build.

| API | Chrome | Firefox | Servo | Armature |
| --- | --- | --- | --- | --- |
| [WebNN](https://web-platform-dx.github.io/web-features-explorer/features/webnn/) | [Preview](https://developer.chrome.com/release-notes/146#webnn) | No | Undocumented | [Experimental](#webnn-neural-networks-in-the-browser) |
| [WebUSB](https://web-platform-dx.github.io/web-features-explorer/features/webusb/) | Yes | No | Undocumented | No |
| [Web Speech API: recognition](https://web-platform-dx.github.io/web-features-explorer/features/speech-recognition/) | Yes | [On-device only](https://developer.mozilla.org/en-US/docs/Mozilla/Firefox/Releases/160#apis) | Undocumented | No |
| [Web Speech API: synthesis](https://web-platform-dx.github.io/web-features-explorer/features/speech-synthesis/) | Yes | Yes | Undocumented | No |
| [Web Audio](https://web-platform-dx.github.io/web-features-explorer/features/web-audio/) | Yes | Yes | Partial | Partial |
| [WebGPU](https://web-platform-dx.github.io/web-features-explorer/features/webgpu/) | Yes | [Windows and Apple silicon Macs](https://developer.mozilla.org/en-US/docs/Mozilla/Firefox/Experimental_features#webgpu) | Yes | Experimental |
| [WebGL](https://web-platform-dx.github.io/web-features-explorer/features/webgl/) | Yes | Yes | Yes | Yes |
| [Web Authentication](https://web-platform-dx.github.io/web-features-explorer/features/webauthn/) | Yes | Yes | Undocumented | [Partial](#webauthn-passkeys) |
| [Async Clipboard](https://web-platform-dx.github.io/web-features-explorer/features/async-clipboard/) | Yes | Yes | Experimental | Experimental |
| [IndexedDB](https://web-platform-dx.github.io/web-features-explorer/features/indexeddb/) | Yes | Yes | Experimental | Experimental |
| [Service Workers](https://web-platform-dx.github.io/web-features-explorer/features/service-workers/) | Yes | Yes | Experimental | Experimental |
| [WebRTC](https://web-platform-dx.github.io/web-features-explorer/features/webrtc/) | Yes | Yes | Experimental | Experimental |

Chrome and Firefox sources are linked in the table. Chrome's WebNN preview began as an origin trial in Chrome 146.
Servo sources include its [feature overview](https://servo.org/), [experimental features list][servo-experimental],
and [Web Audio implementation notes](https://github.com/servo/servo/wiki/DOM-missing-pieces).

[servo-experimental]: https://book.servo.org/design-documentation/experimental-features.html

## Added features

Capabilities Armature has that upstream Servo does not, beyond fixes that raise conformance.

### Privacy mode

Press Ctrl/Cmd+Shift+P, or choose **New privacy window** in the Command Bar, to open a window whose tabs
use the engine's private resource and storage threads. Cookies, the HTTP cache, HSTS and auth state,
localStorage, IndexedDB and Cache Storage are isolated from ordinary windows and are not written to the
profile. A privacy window also leaves no history, bookmarks, session or board state behind; its title and
site tag are marked "Privacy mode". `--privacy-mode` starts the whole browser in that state.

### Media Source Extensions on Linux

Armature can attach `MediaSource` object URLs to audio and video elements on Linux when GStreamer
provides `libgstmse-1.0` and the `msesrc` plugin. This supports media players that fetch separate
audio and video segments, including fragmented MP4 and WebM streams.

The implementation exposes the window APIs. GStreamer 1.28 has incomplete support for explicit
buffer removal, codec changes, and some append-window operations.

### WebAuthn passkeys

Desktop Armature can create and use profile-local passkeys on secure websites. The browser dialog
offers to set up the encrypted passkey vault on first use. You can also open **Passkeys** under
**Security** in browser preferences. Unlock the vault with its passphrase and confirm each
registration or sign-in in the browser dialog.

Setup estimates how hard your passphrase is to guess and updates the strength meter as you type.
The meter progresses from red (Weak) to orange (Fair), yellow (Strong), and green (Very strong).
Setup accepts a score of 2 out of 4 (Fair) or higher and recommends 3 or 4. You can use any
combination of characters.

The built-in authenticator uses ES256 keys stored in the browser profile. Sites can request these
passkeys from top-level pages and same-origin frames.

### Saved logins, addresses, and cards

On Linux, open **Settings → Privacy and saved data**, or the **Passwords, cards and addresses** command, to add,
edit, or delete entries. Armature stores each record in the desktop Secret Service keyring and scopes entries to the
current browser profile. The OS provider handles unlocking the keyring. The manager is available in regular
profiles and supports manual entry and lookup.

### Web Audio

Live and offline audio graphs support dynamics compression, feedback loops through `DelayNode`,
and legacy JavaScript audio processing with `createScriptProcessor()`. `AudioWorklet` supports module
loading, custom processors, audio parameters, and message ports. Worklet promises run between
render quanta. Contexts accept numeric render quantum sizes through `renderSizeHint` and expose
the chosen size through `renderQuantumSize`. Offline contexts support sample rates from 3 to 768 kHz.

Scheduled sources and channel mergers report when audio input becomes inactive, and convolvers keep their
outputs active until the response finishes. Media element audio is resampled to the context's sample rate and
gated by the resource's CORS status. GStreamer-backed audio contexts report playback timestamps through
`getOutputTimestamp()` and can switch between the default audio device and a silent output. Named output devices
are available in secure top-level and same-origin contexts with MediaDevices enabled. Real-time contexts settle
state-change promises and dispatch `statechange` notifications in request order.

Shared memory messaging, playback statistics, and visibility-based audio interruptions still need work.
[Web Audio test results](docs/armature/measurement-notes.md#web-audio-rerun)

### Local Web Speech

Armature offers an opt-in Linux preview of `speechSynthesis` and push-to-talk
`SpeechRecognition`. Both run in English on the CPU through ONNX Runtime.
The preview includes a local Lessac voice and a permissioned microphone flow
that produces a final transcript. [Setup, test page, and timings](docs/armature/web-speech.md)

### Clipboard

On Windows, the native clipboard carries plain text, HTML, PNG, SVG, URI lists, and web custom formats.
Async clipboard access checks document focus, permissions, and Permissions Policy, and a `ClipboardItem`
rejects stale reads after the clipboard changes. Browser writes send `clipboardchange` to eligible
focused documents. System-wide change notifications and rich native formats on other platforms are
still pending.

### Armature desktop shell

Run `./target/release/servoshell` after a release build to open the Armature desktop shell. Use `--no-web-chrome`
to open the previous desktop interface. Headless, WebDriver and remote DevTools launches use their existing modes.
The Armature shell enables `dom_adoptedstylesheet_enabled`, `dom_intersection_observer_enabled`,
`dom_popover_enabled`, `dom_web_animations_enabled` and `layout_css_masking_enabled`. Use `--pref name=false` to turn one off.

Parsing separate HTML documents with DOMParser leaves the displayed page’s layout mode
alone. Reading the base URL of a detached document parsed in a srcdoc frame no longer
requires an inherited base URL. [Measurement and test cases](docs/armature/measurement-notes.md#22-december-2026-documents-and-keyboard-interaction)

Editable text inputs and textareas support Ctrl/Cmd+Z and Ctrl/Cmd+Shift+Z
for Undo and Redo, including separate steps for consecutive pastes. The context menu
shows which actions are available. See [the editing check](etc/classic/README.md#editing-and-clipboard).

The shell has two layouts, chosen in Settings under Appearance. **Classic** is the default.

When the desktop requests accessibility, the shell exposes the toolbar and the active
document through AccessKit. The [Linux focus check](etc/classic/README.md) exercises
the first link after launch, a window focus change, Find, an externally labeled entry,
form validation, button activation and the address field. HTML `output` exposes a polite
status by default. An explicit `aria-live` can change the announcement priority.
The browser controls and page have distinct document names. A hidden branch no
longer cuts off the [remaining controls](docs/armature/classic-review/index.html#ux/217)
when a Linux accessibility client walks the tree.
Use `--pref=accessibility_enabled=false` to disable this integration.

Classic keeps a tab strip and a toolbar at the top of the window: Back, Forward, Reload, one field for addresses and
searches, Downloads, the sidebar button and the menu. Use Alt, Alt+F or F10 to open the menu.
Click a label to focus its associated control. In a radio group the arrow keys
bring an offscreen choice into view. Checkbox and radio dimensions follow the
page's sizing rules, including zero size and flex or grid stretch.
When form validation blocks submission, Classic shows the first unhandled error and leaves
focus in the field. Tab navigation reveals the full control when it fits in the scrollable area.
Tab or Shift+Tab into a populated text, search, URL, telephone or password field
to select its contents. The page can choose a different range on focus.
Multiline notes keep their caret. If a local file is missing and you can
go back, Enter returns to the previous page. You can also retry after restoring the file.
The magnifier at the left of the tab strip opens tab search (Ctrl+Shift+A). **Tabs** stays visible
while you filter the list. Type part of a title or URL,
then press Enter to switch. The list highlights the matching text and scrolls to the selected
row as you type. Regular windows also list matches from other regular windows.
In Classic, type `%` and a space in the address field to search only open tabs.
Enter stays in tab search if nothing matches. The menu's **Help and shortcuts**
list accepts both names and shortcuts such as `Ctrl+L`. Search for `save`
to find both bookmarking and downloading the page. Search for `find`
to see shortcuts for the next and previous matches.
Local file paths show readable names in the toolbar and link preview.
When two local files have the same page title, the strip can show the
filename or enclosing folder first. Select an address with Ctrl+L and switch
tabs. The selection comes back on return if the address is unchanged.
Ctrl+L still selects the exact URL, including percent escapes.
The tab search button shows the tab count when the strip overflows.
The list keeps the matching words visible when tabs have similar titles.
The desktop controls whether another window can take focus. The wheel and arrows scroll the strip.
Use a tab number shortcut again to bring the active tab back into view. Clicking the
strip arrows while typing in the page keeps the editor ready for the next keystroke.
You can also close a background tab with its × or the middle mouse button and keep typing.
Middle-click or Ctrl+click a link to open it in the background. Adding Shift brings the new tab forward.
Consecutive background tabs open in order. Switch away and return to open the next set beside the parent.
Shift+click a link to open a separate window. Ctrl+N opens a new window
with the address ready for typing.
Opening an HTML link can change its text and underline color in that document.
When Back restores a live document, Tab can continue from the link you followed.
Use Ctrl+Home on a link to resume navigation at the top of the page.
In a text field on Linux or Windows, Ctrl+Home and Ctrl+End go to the beginning
and end of the field. Hold Shift to extend the selection.
Classic can restore that color on reload or Undo close in regular windows for ten minutes.
Changing the destination clears the mark. Other links to the same page can stay unmarked.
Armature does not consult saved browsing history to color links.
Ctrl+Tab and Ctrl+Shift+Tab cycle through the strip in display order. Ctrl+1 through Ctrl+8 select
by position and Ctrl+9 selects the last tab. On Linux the Alt+number shortcuts work too.
When connecting to another page, the bottom edge shows the destination. Press Escape or click
Stop to cancel before it arrives. Submitting a new address replaces the pending load.
Classic marks a submitted web address **Opening** while waiting. Ctrl+L lets you edit it,
including for 15 seconds after you stop it. A failed connection shows the full address
and a failure indicator. Bare loopback hosts such as 127.0.0.1 and [::1] default to HTTP.
An explicit HTTPS address keeps its scheme.
A page-initiated request keeps the committed address. Right-click Back or Forward for
nearby history entries, or focus the button and press Shift+F10. Ctrl/Cmd+Shift+W closes a window and
asks first if it contains multiple tabs. Ctrl/Cmd+Shift+N reopens a closed regular window
while the browser is running. Ctrl/Cmd+Shift+T also reopens a window when it was closed
more recently than this window’s last recoverable tab. Window recovery retains up to ten
regular windows with their tab histories and selected tab. In Classic, reopening a window
can also recover zoom, scroll position and eligible edits for each tab under the same
limits as tab undo. That includes closing the final tab while another window stays open.
Recovery data for fields never enters the saved session. Private windows skip undo.

- **Tabs** scroll with the wheel when there are more than fit. A right-click on a tab offers Reload, Close, Close
  other tabs and Move to a new group. Tab groups show a name and a coloured mark in the strip.
  In Classic, choose **Pin tab** to keep a tab at the left. Ctrl/Cmd+click adds
  another tab to the selection. Shift+click selects a range from the active tab.
  You can continue scrolling the current page with the keyboard. When the
  active tab goes out of view, the arrow leading back to it is underlined.
  Right-click a selected tab to pin or unpin the selection, move it to a new group or
  close it. Escape clears the selection. Ctrl/Cmd+W closes the selected tabs together.
  Tabs with similar titles can show the distinguishing words first. The same
  words appear in Undo when space permits. Hover for the full title.
  Classic asks before closing a group or all other tabs. Click **Reopen** with the tab count or press Ctrl/Cmd+Shift+T
  once to reopen the recoverable tabs together, including their groups and navigation history.
  The toolbar shows how many tabs are selected. Click that count to clear the selection.
  Closing selected tabs chooses the next surviving neighbor on the right, then the left.
  If that tab has an active text field, you can continue typing there.
  Closing a parent keeps the remaining tabs in strip order. Nested links remain
  reachable by Ctrl+Tab beyond nine levels. The close menu shows Ctrl/Cmd+W
  on the active tab or selection. Undo includes a count for groups of tabs.
  Single tabs reopen in position. A temporary **Reopen tab** button also appears
  for a single recoverable close and includes the title when space allows. On crowded strips the button moves to the navigation
  toolbar, keeping the last close target in place. The main menu identifies the last closed
  tab and lists Ctrl/Cmd+Shift+T. Undo retains page zoom and adjacent same-document anchor steps.
  In Classic, closing the page after a draft, reopening it and going Back can also
  [recover the preceding draft](docs/armature/classic-review/index.html#ux/463).
  For a link in the current tab, Classic requests the old form state before
  approving navigation. It does not wait for a reply from the page.
  For ten minutes, Undo or an ordinary reload can restore a reading position and
  text in eligible fields at the same URL. Edits and deletions in prefilled textareas
  and identified single-line text and search fields come back when the default is
  unchanged and the page has left the field untouched.
  For a lone prefilled field, a short, visible prompt immediately before it
  can identify the field. Changing that prompt prevents restoration.
  Reopening a page can also return keyboard focus to a link at the same
  position with the same ID and destination. Press Tab to continue from it.
  A note inside a label is matched by the words around the editor. For unnamed
  checkboxes in a table or list, the same row must be unique and have only one
  control. Ambiguous checklists are skipped. Classic can restore a changed checkbox when the
  control still has the same identity, value and default state and the page has left it at that default.
  The last editor can regain its selection and caret
  if no other control took focus. These snapshots stay in memory in the regular
  window. Login pages, autocomplete opt-outs and private windows exclude text recovery.
  Dynamic forms and application state can still be lost. A reopened local file can retain
  neighboring file history without adding those paths to the saved session.
- **The address field** selects the address on Ctrl/Cmd+L or a click. Typing searches tabs, bookmarks, history and
  commands in a list under the field, and Enter opens an address or a search (Ctrl/Cmd+Enter or Alt+Enter in a new tab). The
  star or Ctrl/Cmd+D saves the page and selects its name for editing. Press Enter, choose
  **View bookmarks** or click outside the editor to keep a new name.
  In Classic, press Escape or click × beside **Bookmark name** to cancel a new save
  or leave an existing bookmark unchanged.
  The star stays outlined while a new bookmark is pending. After saving, use
  **View bookmarks** beside the star. The sidebar highlights the open page.
  After removing a bookmark, click **Undo removal** to restore it.
  Its 12-second timer pauses while Find hides the button or while you hover or focus it.
  Search **Help and shortcuts** for `save` to compare keeping a link with
  downloading the page as an HTML file.
  Hover a bookmark or focus it from the keyboard to inspect its title and destination.
  To rename or remove a saved bookmark, use the star or right-click its toolbar or sidebar entry.
  The entry's menu also offers **Open in new tab** and **Copy address**. When only
  the URL matches a sidebar search, the entry shows the matching part of that URL.
  Shift+F10 opens the same menu on a focused entry.
  Hover a link or Tab to it to preview its destination.
  Clicking the zoom percentage or pressing Ctrl+0 resets page zoom.
  Classic tries to keep the focused control or a visible passage in view as text rewraps.
  In the menu, use the minus and plus controls or the left and right arrow keys to adjust zoom. Switching tabs preserves an unfinished edit.
  Escape hides suggestions first. With suggestions closed, Escape cancels the edit.
- **Find** (Ctrl/Cmd+F) shows the current match and count inside the toolbar as you type. Enter and
  Shift+Enter move between matches. A new search starts near the current reading position.
  Press Ctrl/Cmd+F again to select the current query and keep its position.
  Changing zoom during Find shows the percentage. In narrow windows it appears briefly at the bottom.
  After Escape, reopening Find on the same page selects the last query and
  restores its filters. Classic checks the current selection before showing a match number.
  Within ten minutes of closing a regular tab, undoing the close in the
  same window can recover the query. Press Ctrl/Cmd+F on the same URL to see it.
  If you cleared the selection, choose **Show match** or press Enter. Press F3 to repeat
  the previous search even from an empty Find field.
  If a filter leaves no matches, choose **Clear filters** (**Clear** in narrow windows) to retry the same text.
  With no filters, choose **Edit search** to select the query and try a shorter phrase.
  The filter controls stay in place as you type or toggle a filter.
  Press Space to toggle the focused filter again. Tab can reach
  the other toolbar controls without ending the search.
  Use Match case (Alt+C) and Whole words (Alt+W) to refine the search. Find looks within
  individual text nodes and visible, enabled text, search, telephone and URL inputs
  and textareas. A match in a field stays highlighted while typing in Find.
  Find skips passwords and counts up to 1,000 matches. Ctrl/Cmd+L lets you inspect the address.
  Escape cancels an address edit and resumes Find. Escape in Find returns to the page
  and leaves the matched text selected in the usual selection colors.
  If the match is in a link, press Enter to open it. Escape again clears the match
  unless the page handles Escape.
  F3 and Ctrl+G repeat the last Find. In Classic, Ctrl+F selects the previous
  query after returning to the same address in the same tab. If the last
  match remains selected, Find highlights it again without moving the page. Escape in a tab menu
  returns to Find. With the document itself focused, Ctrl+Home followed by Tab
  starts from the first control, even after returning to a match with Back.
  Hold Shift to move backwards. After a match, Escape then Tab moves to the next focusable element
  from the match. F6 switches between page and toolbar. In Classic, Tab after the
  last page control reaches the tab strip. Shift+Tab before the first page
  control reaches the other end of the toolbar.
- [Classic usability report](docs/armature/classic-usability.md) and [paired browser tests](etc/classic/README.md).
- **The bookmarks toolbar** (Ctrl/Cmd+Shift+B) shows bookmarks under the toolbar.
- **The sidebar** holds Tabs, Bookmarks and History panels (Ctrl/Cmd+B and Ctrl/Cmd+H). Drag its edge to resize it.
  Bookmarks with a long shared prefix show their distinguishing words. A
  search highlights the match. Hover over a bookmark for the full title and URL.
  Following a link while saving a new bookmark leaves a brief confirmation in that tab.
- **A new tab** opens a home page: a search box, shortcut tiles for bookmarks and most-visited sites, and recently
  closed tabs, downloads and history.
- **Settings** is a page of its own: General, Appearance (layout, theme, toolbars and sidebar), Search (the default
  search engine) and Privacy and saved data (passwords, cards and addresses).

There are twelve themes: Daylight, Linen, Meadow and Wisteria (light), Overcast, Clay, Lagoon and Heather (midtone),
and Slate, Ember, Pine and Nightshade (dark). Automatic, the default, follows the system between Daylight and Slate.
`node support/armature/check-chrome-themes.mjs` checks every theme against WCAG AA contrast.

With a persistent profile, launching without a URL reopens the previous windows, tabs, and selected tab in each
window. Back and Forward reload saved URLs on demand (up to 50 entries in each direction per tab). Session
restore saves HTTP(S) addresses, blank pages, and new tabs. It does not save form contents or resubmit POST bodies.
Passing a URL opens that page directly. Previous windows can then be restored from the menu or the Command Bar.

**Chromeless** shows nothing at rest: the page has the whole window. There, a fresh desktop session, a new tab and a
new window open the board: a page of tiles under the Command Bar's field. The tiles are Tabs, Bookmarks, History,
Previous windows, Recently closed and Downloads. "Arrange tiles", at the top right, lets you drag a tile by its grip
to move it, drag its corner to resize it, and add or remove tiles from a tray; the arrangement is remembered. The
grip and the corner also take the arrow keys, Tab moves through the tiles and their rows, and Escape ends arranging.
A tile is as tall as what it holds until you size it. The board is CSS masonry (`display: grid-lanes`) when
experimental features are on and a dense grid otherwise.

In Chromeless two surfaces are drawn over the page when called.

- **The Command Bar** is the address field, the tab switcher and the menu in one. Ctrl/Cmd+L opens it with the
  address selected, Ctrl/Cmd+T for a new tab, Ctrl/Cmd+F to find in the page, and Ctrl/Cmd+Shift+A to switch tabs.
  With nothing typed it lists the open tabs and leads to History, Bookmarks, Downloads and Settings. Typing searches
  tabs, bookmarks, history and commands, and Enter opens an address or a search (Ctrl/Cmd+Enter in a new tab).
- **The drawer** is the same bar against the left edge, as tall as the window. Tapping Alt on its own opens and
  closes it, and so does resting the pointer in the top-left corner and clicking the Armature mark that appears
  there. Drag its right edge to resize it (220 px to two thirds of the window); the width is remembered. Its
  drawer button keeps it open, with the page laid out beside it. New tab, History, Bookmarks, Downloads, Settings
  and "All commands" stay at its foot, and the star on the site's row bookmarks the page.

Tabs are grouped into lines (Classic calls them tab groups). A tab opened from a page becomes a branch of the tab
that opened it, a tab opened with Ctrl/Cmd+T joins the line of the tab you were on, and "New line" starts a group.
Lines can be folded, renamed and closed whole. Dragging a tab onto a line's name moves it there with the tabs opened
from it, and dragging it onto "New line" gives it a line of its own. The arrangement is saved with the session. A
site with an open tab shows its own icon; other rows show a letter.

Escape, or a click on the page, puts either surface away. The site's name appears in the top-left corner for three
seconds when the site changes and while a page loads. F11 toggles browser fullscreen, where both surfaces stay
available. Downloads accepts public HTTP(S) file URLs and tracks pages saved as HTML.

Bundled chrome scripts can call `window.armature.tabs()` to get tab IDs, then use `queryDOM`, `mutateDOM`, and
`evaluateScript` on a target with a tab ID and `frame: "top"`. A query returns a document ID that edits and script
evaluations must include. Navigation to a new document invalidates the previous ID while that document is inactive.

### Native inline SVG

Armature builds supported inline SVG scenes directly from computed style in layout. This path supports
shapes, paths, solid fills, strokes, dashes, linear and radial gradients, CSS transforms, nested
viewports and group opacity. SVG images and inline features that still need the SVG parser use the
same native rasterizer. Set `--pref=layout_servo_svg_enabled=false` to use the SVG parser for all inline SVG.

The initial Windows build passed all 39 `svg/shapes` tests with the preference on and off, including
29 reftests and 38 scripted assertions. Seven additional stroke and viewport-resize reftests passed
with native SVG enabled. See the [native SVG notes](docs/armature/svg-native.md).

### WebNN: neural networks in the browser

Armature implements the W3C [Web Neural Network API](https://webmachinelearning.github.io/webnn/) (WebNN), which
lets web pages build and run machine-learning models on the device's own hardware. Upstream Servo has no WebNN at
all; Chromium ships it behind a flag and Firefox has only an experimental prototype.

- **The whole API:** `navigator.ml`, `MLContext`, `MLGraphBuilder` with every operator in the specification (about 95,
  from `add` to `lstm`), `MLGraph`, `MLOperand` and `MLTensor`, in windows and workers.
- [rustnn](https://github.com/rustnn/rustnn) compiles and runs graphs on a dedicated thread. The default runtime
  is [ONNX Runtime](https://onnxruntime.ai/). Builds with `webnn-litert` also support LiteRT on the CPU. Choose the
  backend under **Settings → AI**.
- The 30 November conformance run scored **90.23%** across 598 `webnn/` tests and passed 12,776 of 13,755 subtests.

Try it with the `webnn` Cargo feature (on by default) and ONNX Runtime installed (Arch: `onnxruntime-cpu`; or point
`ORT_DYLIB_PATH` at `libonnxruntime.so`):

```
./target/release/servoshell --pref dom_webnn_enabled page.html
```

```js
const context = await navigator.ml.createContext();
const builder = new MLGraphBuilder(context);
const desc = {dataType: "float32", shape: [2, 2]};
const x = builder.input("x", desc);
const y = builder.relu(builder.add(x, builder.constant(desc, new Float32Array([10, 20, 30, 40]))));
const graph = await builder.build({y});
const input = await context.createTensor({...desc, writable: true});
const output = await context.createTensor({...desc, readable: true});
context.writeTensor(input, new Float32Array([1, 2, 3, 4]));
context.dispatch(graph, {x: input}, {y: output});
console.log(new Float32Array(await context.readTensor(output)));  // [11, 22, 33, 44]
```

WebNN currently runs on the CPU. Next: hardware acceleration, starting with AMD's XDNA2 NPU, either through ONNX
Runtime's NPU execution provider or a new rustnn backend. The remaining gaps are listed in
the [WebNN notes](docs/armature/webnn.md).

## Details and limits

Per-area detail (what changed, what is still missing) is in [docs/armature](docs/armature/README.md), along with how the
numbers above were measured.

- Accessibility support remains partial. Linux clients can read ordinary paragraph text,
  receive text insertion events and receive Find status through platform announcements.
  External HTML labels can name controls. The Linux bridge does not expose the label
  relationship separately, and WebDriver still lacks the computed name command.
  The [AT-SPI test](etc/classic/README.md#keyboard-focus-through-linux-accessibility)
  checks traversal, events and text ranges. Screen reader speech and virtual cursor movement remain unverified.
- [Shipping choices](etc/classic/choices.html) shows remaining form differences.
  Checkboxes can stretch across a rectangular box. Custom controls can retain
  the browser's marks, and accent colors still differ from Firefox.
- Hover follows changes under a stationary mouse, including changes inside a
  modal dialog. Some boundary and capture events still differ from Firefox.
  The [desktop test](etc/classic/README.md#resuming-work-and-following-a-stationary-pointer)
  records the event order on two links that trade places.
- The desktop shell now enables `:has()`. Some dynamic matches still fail and changing
  a matching class can be expensive on large lists. Compare with
  `--pref=layout_css_has_selector_enabled=false` in [the desktop trials](docs/armature/classic-usability.md#round-21--keep-every-tab-in-reach).
- CSS counter support still lacks some predefined and custom numbering systems, counter-style descriptors, and
  `CSSCounterStyleRule` mutation. Four reversed-list counter scope reftests still fail.
- `margin-trim` still needs flex and grid item trimming and some block fragmentation cases; its WPT directory remains
  excluded from the default CSS run.
- Vertical in-flow and orthogonal box placement remain incomplete. Some nested shrink-to-fit cases, border, padding,
  dynamic resize, and grid percentage sizing still fail with the new sizing path. In
  `css-writing-modes/relpos-inline-overflowing-block-vrl.html`, the corrected absolute box now exposes the existing
  misplaced inline box, causing a reproducible reftest failure. Vertical coordinate conversion also remains
  provisional when the containing block's block size is indefinite; several containment and vertical text reftests
  still fail. Two text-combine reftests regress with the logical default block margins; vertical-rl block placement
  still needs a coordinated fix for fragment positions and the root box offset.
- Text overflow still has gaps in vertical and right-to-left text and when scrolling.
  Proportional fonts can produce different input widths from Firefox.
- `line-clamp: auto` now applies block-size limits to direct lines, but `line-clamp` still needs ellipsis placement
  when the last line has nested inline boxes, floats, or emergency wrap opportunities, counting lines inside
  descendant blocks, hiding out-of-flow descendants whose containing block follows the clamp point, vertical and
  right-to-left text, and the legacy `-webkit-box` display behavior.
- Container queries still have failures involving hidden ancestors, unsupported query forms, and other dynamic
  cases. Six previously passing subtests in `query-evaluation.html` and `display-none.html` now fail, and three
  existing timeout cases remain.
- Implicit `@scope` roots are not passed from stylesheet owners to layout. Scopes without a prelude can therefore
  match outside the intended root or fail to style that root; three previously passing subtests now fail.
- WebGL2 texture overload coverage remains incomplete (`tex-unpack-params.html` still errors), and 368 dEQP files
  remain disabled.
- Four subtests (two in `XMLSerializer-serializeToString.html`, two doctype subtests in `xml-serialization.xhtml`)
  expect behaviour that the DOM Parsing spec changed in August 2026 and that Armature follows: a doctype ID that
  contains `"` is quoted with `'`, and an attribute keeps its own prefix when the element does not declare that
  prefix itself (an open web-platform-tests change updates the tests). One more expects a redundant `xmlns=""` to be
  kept, which the spec drops.
- Four `mimesniff` Request/Response cases involving commas in `Content-Type` still fail. The network HTTP library
  cannot send control bytes that Fetch accepts in DOM headers, so the header-value round-trip tests still fail.
  One `response-consume` subtest expects the generated `URLSearchParams` charset to be `utf-8`, while Fetch specifies
  `UTF-8` and MIME serialization preserves parameter case.
- 25 popover subtests still fail in the latest run: layout has no real top layer or `::backdrop` (open popovers are
  drawn as `position: fixed`), some focus navigation cases remain incomplete, four inactive-document cases expect
  listeners to run despite the DOM Standard's fully active document check, and 6 other tests contradict the spec.
- `TextEncoder.encodeInto()` and `TextDecoder` streaming into a `SharedArrayBuffer` (about 210 subtests) fail because
  Servo has no cross-origin isolation, so shared memory is off in every global.
- Fetch priority hints are reflected in the DOM but do not yet affect network request scheduling.
- Not enabled from Stylo: anchor positioning, `@starting-style`, `@page` margin rules, custom media,
  `background-clip: text`/`border-area`, `random()`, tree-counting functions and a few more, because
  Servo's layout or CSSOM would panic on them; `size`, `page-orientation` and `page`, which need `@page` support.
  `resize` has no resize handles, and `subgrid` is parsed but not laid out.
- One `-webkit-box` balance reftest still fails. Two radial-gradient masking reftests also fail after their
  absolutely positioned aspect-ratio boxes gain height. Their WPT expectations record those failures.
- Web Animations: script animations on pseudo-elements beyond `::before` and `::after` are not yet applied; CSS
  functional pseudo-elements such as `::part()` and `::highlight()` are not yet supported; and
  changing `iterationComposite` on a CSS animation does not yet affect its style-generated keyframes.
  Script keyframe offsets do not yet accept percentage or named timeline-range strings from Web Animations 2.
  `commitStyles()` of an animation below others
  briefly recomputes the style of the target without them, which can start transitions. A `CSSAnimation` per repeated name in `animation-name` is missing
  (Stylo matches animations by name), `getKeyframes()` does not keep keyframes that share an offset but not an easing
  apart and shows additive keyframe values already added, and a finished `CSSTransition` cannot be replayed once
  style has dropped it. Container query units in keyframes are not supported, as in style sheets.
- SVG documents are drawn by the same code as inline SVG, which handles `<use>` and some nested images
  less well than drawing the file as an image did, so a few `.svg` reftests that used to pass now fail. `<use>` still
  lacks a DOM shadow tree, including the instance event path and synchronized event listeners; direct references to
  SVG anchors activate through their source element. SMIL effects cover basic lengths, enumerations, numbers,
  presentation properties and motion. Full repeat and syncbase timing, `TimeEvent` details, and many animated
  attributes are still missing. Some geometry methods still reconstruct values from attributes rather than used CSS
  values. Script's text geometry is measured glyph by glyph without shaping or full font baseline metrics. Text-path
  layout is incomplete
  for advanced typography and path animation modes. One text-path `textLength` bounding-box test reads its box before
  the Ahem font loads, so its result depends on font-loading timing.
- SVG `getBBox()` intersects clipping bounds as rectangles rather than calculating the exact clipped silhouette, and
  marker sizing does not cover every `preserveAspectRatio` and orientation case. Eight WPT cases expect zero for
  graphics inside definitions, clip paths, masks or `display:none` containers; Armature returns their own geometry,
  as the current [SVG 2 bounding-box text](https://www.w3.org/TR/SVG2/coords.html#BoundingBoxes) describes. Two
  `lh`/`rlh` tests compare the 32-bit `SVGLength.value` with a layout double using exact equality. One `ex` test
  measures its reference before Ahem loads, so its expected value can change with font-loading timing.
- SVG DOM stroke hit testing does not yet project non-scaling strokes through 3D CSS transforms.
- SVG clip-path hit testing does not yet cover text outlines or the viewBox of a referenced `<symbol>` inside a clip path.
- CSS `filter: url(...)` remains unsupported in computed style, even for an unencoded local fragment.
- Some SVG non-scaling stroke reftests still differ at raster edges or under CSS transforms. The embedded SVG viewport
  correction currently covers data URL images with a `viewBox` and a `vector-effect` attribute.
- Undo history covers text controls only. Password fields are excluded. Assigning a new
  value from script, changing the input type or starting an IME replacement can clear
  the history. History is local to the live editor and is not restored with a tab.
  Rich text and document editing do not share this mechanism.
- Many editing tests still fail: deleting across differently styled blocks, whitespace handling, and cases where the
  tests expect browser behaviour that differs from the editing spec (Armature follows the spec). `formatBlock` and
  `insertHTML` are disabled in `contenteditable=plaintext-only` hosts.
- The tentative ARIA reflection test still has 30 failing subtests.
- WebAssembly, WebSockets, MathML, XMLHttpRequest, Shadow DOM and Web Audio still have failures, each needing a whole
  feature: `WebSocketStream` (and WebSocket over HTTP/2), MathML layout, WebAssembly type reflection (a SpiderMonkey
  build option), the Shadow DOM reference-target feature, and a configurable audio render quantum
  (`renderSizeHint`). XMLHttpRequest also lacks request header case preservation and `.asis` responses without a body.
- WebRTC is not complete. `RTCPeerConnection.generateCertificate()` (the `RTCCertificate` interface exists) is missing;
  the stats API only exposes the base `RTCStats` members (`type`/`id`/`timestamp`), the transport objects only expose
  state, and the contributing-source, synchronization-source and jitter-buffer members of `RTCRtpReceiver` and
  `RTCRtpSender` and the receiver's parameters are missing. Codec capabilities are a static list and
  `setCodecPreferences()` is not forwarded to the backend; changing ICE servers does not reconfigure an existing backend;
  DOM transceivers created by kind only get a backend track when their direction allows sending. With the pure-Rust
  `webrtc` backend, local capture and canvas tracks are encoded (Opus/VP8) and sent, and remote Opus/VP8 is
  decoded into `<video>`/WebAudio tracks; H.264 and other codecs are not decoded. Remaining core limitations:
  a partial ICE restart cannot be adopted per-section in answers (the core tracks one credential pair, so
  the `restartIce()` partial-restart ufrag expectations fail), the remote end of a channel whose peer
  connection was closed does not receive an `error` event (the core emits the same close event for abort
  and graceful reset), closing a negotiated channel does not reach the remote end, and the rebundled-mid
  unordered-send and step-by-step ICE-restart data-flow scenarios time out. The `webrtc` WPT directory is
  not enabled because it needs a much more complete peer connection implementation.
- Conformance outside the directories above has not been measured or improved, and other missing features have not
  been implemented.
- Nothing here has been reviewed by the upstream Servo maintainers.

For Servo's documentation, contribution guidelines and community channels, see the
[Servo project](https://github.com/servo/servo). The build instructions below are Servo's own.

## Getting started

For more detailed build instructions, see the Servo Book under [Getting the Code] and [Building Servo].

[Getting the Code]: https://book.servo.org/building/getting-the-code.html
[Building Servo]: https://book.servo.org/building/building.html

### macOS

- Download and install [Xcode](https://developer.apple.com/xcode/) and [`brew`](https://brew.sh/).
- Install `uv`: `curl -LsSf https://astral.sh/uv/install.sh | sh` 
- Install `rustup`: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `./mach bootstrap`
- Build servoshell: `./mach build`

### Linux

- Install `curl`:
  - Arch: `sudo pacman -S --needed curl`
  - Debian, Ubuntu: `sudo apt install curl`
  - Fedora: `sudo dnf install curl`
  - Gentoo: `sudo emerge net-misc/curl`
- Install `uv`: `curl -LsSf https://astral.sh/uv/install.sh | sh` 
- Install `rustup`: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `./mach bootstrap`
  - On Arch, which `./mach bootstrap` doesn't support, also install `protobuf` (the `webnn` feature needs `protoc`
    to build) and, to run WebNN, `onnxruntime-cpu`.
- Build servoshell: `./mach build`

### Windows

- Download [`uv`](https://docs.astral.sh/uv/getting-started/installation/#standalone-installer), and [`rustup`](https://win.rustup.rs/)
  - Be sure to select *Quick install via the Visual Studio Community installer*
- Ensure that [`winget`](https://learn.microsoft.com/en-us/windows/package-manager/winget/) is available. It should be preinstalled on Windows 10 1809+ and Windows 11, otherwise can be [`manually installed`](https://github.com/microsoft/winget-cli#installing-the-client).
- In the Visual Studio Installer, ensure the following components are installed:
  - **Windows 10/11 SDK (anything >= 10.0.19041.0)** (`Microsoft.VisualStudio.Component.Windows{10, 11}SDK.{>=19041}`)
  - **MSVC v143 - VS 2022 C++ x64/x86 build tools (Latest)** (`Microsoft.VisualStudio.Component.VC.Tools.x86.x64`)
  - **C++ ATL for latest v143 build tools (x86 & x64)** (`Microsoft.VisualStudio.Component.VC.ATL`)
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `.\mach bootstrap`
- Build servoshell: `.\mach build`

### Android

- Ensure that the following environment variables are set:
  - `ANDROID_SDK_ROOT`
  - `ANDROID_NDK_ROOT`: `$ANDROID_SDK_ROOT/ndk/28.2.13676358/`
 `ANDROID_SDK_ROOT` can be any directory (such as `~/android-sdk`).
  All of the Android build dependencies will be installed there.
- Install the latest version of the [Android command-line
  tools](https://developer.android.com/studio#command-tools) to
  `$ANDROID_SDK_ROOT/cmdline-tools/latest`.
- Run the following command to install the necessary components:
  ```shell
  sudo $ANDROID_SDK_ROOT/cmdline-tools/latest/bin/sdkmanager --install \
   "build-tools;36.0.0" \
   "emulator" \
   "ndk;29.0.14206865" \
   "platform-tools" \
   "platforms;android-37" \
   "system-images;android-37;google_apis;x86_64"
  ```
- Follow the instructions above for the platform you are building on
