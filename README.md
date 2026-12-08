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

Each points column uses the Armature results for the test IDs covered by that comparison.

[firefox-161-wpt]: https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz

| Area | Tests | Firefox 161.0 | Servo (fork point) | Armature, 30 Nov | vs. Servo (points) | vs. Firefox (points) |
|---|--:|--:|--:|--:|--:|--:|
| CSS | 34,847 | 84.50% (28,822/29,211) | 67.0% | 92.66% | +25.7 | +8.16 |
| HTML | 10,601 | 81.10% (10,214/10,253) | 66.7% | 95.89% | +29.2 | +14.79 |
| WebGL conformance | 2,939 | — | 40.5% | 98.16% | +57.7 | — |
| Referrer Policy | 1,483 | 93.54% | 86.3% | 94.20% | +7.9 | +0.66 |
| SVG | 1,422 | 89.73% (1,401/1,422) | 24.9% | 97.96% | +73.1 | +8.23 |
| Encoding | 1,345 | 99.33% | 98.3% | 100.00% | +1.7 | +0.67 |
| Servo-specific tests | 1,248 | — | 75.6% | 75.87% | -0.1 | — |
| Fetch | 957 | 84.96% | 66.6% | 98.22% | +31.6 | +13.26 |
| Content Security Policy | 942 | 87.99% | 79.5% | 95.12% | +15.6 | +7.13 |
| Editing | 860 | 89.96% | 49.8% | 99.42% | +49.6 | +9.46 |
| DOM | 845 | 85.86% | 76.3% | 98.46% | +22.2 | +12.60 |
| IndexedDB | 820 | 99.30% | 57.4% | 99.88% | +42.5 | +0.58 |
| WebSockets | 799 | 86.11% | 68.1% | 99.75% | +31.7 | +13.64 |
| MathML | 624 | 84.41% | 45.6% | 96.15% | +50.6 | +11.74 |
| WebAssembly | 615 | 85.43% (537/615) | 65.3% | 99.35% | +34.1 | +13.92 |
| XMLHttpRequest | 440 | 97.54% | 92.1% | 99.77% | +7.7 | +2.23 |
| Mixed Content | 388 | 96.12% | 87.6% | 93.04% | +5.4 | -3.08 |
| Shadow DOM | 366 | 82.45% (328/366) | 67.3% | 98.91% | +31.6 | +16.46 |
| Web Audio | 355 | 72.65% | 58.9% | 79.76% | +20.9 | +7.12 |
| Workers | 336 | 95.38% | 91.8% | 99.11% | +7.3 | +3.73 |
| Web Crypto | 334 | 66.89% | 97.5% | 100.00% | +2.5 | +33.11 |
| Streams | 317 | 93.36% | 91.6% | 100.00% | +8.4 | +6.64 |
| Trusted Types | 249 | 99.42% | 86.7% | 94.78% | +8.1 | -4.64 |
| Web Animations | 207 | 91.90% | 27.6% | 97.10% | +69.5 | +5.20 |
| Custom Elements | 203 | 95.11% (202/203) | 76.1% | 98.52% | +22.4 | +3.41 |
| Upgrade Insecure Requests | 197 | 51.52% (194/197) | 73.6% | 97.46% | +23.9 | +45.94 |
| DOM Parsing | 94 | 78.69% (58/94) | 43.5% | 93.62% | +50.1 | +14.93 |
| Compression Streams | 78 | 94.87% | 70.2% | 100.00% | +29.8 | +5.13 |
| Clipboard | 61 | 71.50% | 25.8% | 91.80% | +66.0 | +20.30 |
| Focus | 43 | 90.70% | 60.9% | 98.84% | +37.9 | +8.14 |
| Scroll-driven Animations | 17 | 100.00% | 21.6% | 100.00% | +78.4 | +0.00 |
| WebNN | 598 | 0.43% | — | 1.84% | — | +1.41 |
| Everything else | 3,604 | 80.19% (3,592/3,604) | 69.5% | 70.74% | +1.2 | -9.22 |
| **Total** | **62,223** | **83.99% (57,419/62,223)** | **66.5%** | **79.72%** | **+13.1** | **-3.99** |

| Opt-in preview | Tests | Firefox 161.0 | Servo (fork point) | Armature, 6 Dec | vs. Servo (points) | vs. Firefox (points) |
|---|--:|--:|--:|--:|--:|--:|
| Web Speech, targeted | 10 | — | — | 90.00% | — | — |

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

| Focused conformance run | Tests | Firefox 161.0 | Armature | vs. Firefox (points) |
| --- | --: | --: | --: | --: |
| [Service Worker registration and navigation](docs/armature/measurement-notes.md#7-december-2026-service-worker-registration-storage) | 23 | 88.85% | 90.56% | +1.71 |
| [WebRTC transceivers, senders, and data channels](docs/armature/measurement-notes.md#7-december-2026-webrtc-rtp-senders) | 10 | 98.33% | 55.31% | -43.02 |
| [WebRTC receivers and track events](docs/armature/measurement-notes.md#7-december-2026-webrtc-receivers-and-track-events) | 10 | 96.67% | 59.39% | -37.27 |
| [Canvas video capture and WebRTC](docs/armature/measurement-notes.md#7-december-2026-canvas-video-capture-and-webrtc) | 9 | 100.00% | 94.79% | -5.21 |
| [HTML popovers](docs/armature/measurement-notes.md#8-december-2026-desktop-popovers) | 126 | 92.29% | 92.25% | -0.04 |

In the 30 November targeted runs, the 1,422 SVG tests scored 88.34% with the default settings and
89.18% with `--pref=layout_servo_svg_enabled`. [SVG measurement notes](docs/armature/measurement-notes.md#svg-rerun-history)

The 6 December Linux media run covered the following targeted WPT selections. Firefox results use
the same test IDs. [Media playback measurement notes](docs/armature/measurement-notes.md#media-source-playback)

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
The Armature shell enables `dom_adoptedstylesheet_enabled` and `dom_intersection_observer_enabled` for sites such
as GitHub. Use `--pref name=false` to turn either off.
A fresh desktop session, a new tab and a new window open the board: a page of tiles under the Command Bar's
field. The tiles are Tabs, Bookmarks, History, Previous windows, Recently closed and Downloads. "Arrange tiles",
at the top right, lets you drag a tile by its grip to move it, drag its corner to resize it, and add or remove
tiles from a tray; the arrangement is remembered. The grip and the corner also take the arrow keys, Tab moves
through the tiles and their rows, and Escape ends arranging. A tile is as tall as what it holds until you size it.
The board is CSS masonry (`display: grid-lanes`) when experimental features are on and a dense grid otherwise.
With a persistent profile, launching without a URL reopens the previous windows, tabs, and selected tab in each
window. Back and Forward reload saved URLs on demand (up to 50 entries in each direction per tab). Session
restore saves HTTP(S) addresses, blank pages, and new tabs. It does not save form contents or resubmit POST bodies.
Passing a URL opens that page directly. Previous windows can then be restored from the Command Bar.

The shell shows nothing at rest: the page has the whole window. Two surfaces are drawn over the page when called.

- **The Command Bar** is the address field, the tab switcher and the menu in one. Ctrl/Cmd+L opens it with the
  address selected, Ctrl/Cmd+T for a new tab, Ctrl/Cmd+F to find in the page, and Ctrl/Cmd+Shift+A to switch tabs.
  With nothing typed it lists the open tabs and leads to History, Bookmarks, Downloads and Settings. Typing searches
  tabs, bookmarks, history and commands, and Enter opens an address or a search (Ctrl/Cmd+Enter in a new tab).
- **The drawer** is the same bar against the left edge, as tall as the window. Tapping Alt on its own opens and
  closes it, and so does resting the pointer in the top-left corner and clicking the Armature mark that appears
  there. Drag its right edge to resize it (220 px to two thirds of the window); the width is remembered. Its
  drawer button keeps it open, with the page laid out beside it. New tab, History, Bookmarks, Downloads, Settings
  and "All commands" stay at its foot, and the star on the site's row bookmarks the page.

Tabs are grouped into lines. A tab opened from a page becomes a branch of the tab that opened it, a tab opened with
Ctrl/Cmd+T joins the line of the tab you were on, and "New line" starts a group. Lines can be folded, renamed and
closed whole. Dragging a tab onto a line's name moves it there with the tabs opened from it, and dragging it onto
"New line" gives it a line of its own. The arrangement is saved with the session. A site with an open tab shows
its own icon; other rows show a letter.

Escape, or a click on the page, puts either surface away. The site's name appears in the top-left corner for three
seconds when the site changes and while a page loads. F11 toggles browser fullscreen, where both surfaces stay
available. Downloads accepts public HTTP(S) file URLs and tracks pages saved as HTML.

Bundled chrome scripts can call `window.armature.tabs()` to get tab IDs, then use `queryDOM`, `mutateDOM`, and
`evaluateScript` on a target with a tab ID and `frame: "top"`. A query returns a document ID that edits and script
evaluations must include. Navigation to a new document invalidates the previous ID while that document is inactive.

### Experimental native SVG

Armature's native rasterizer paints SVG images, including SVG drawn into canvas, and serialized inline SVG.
Enable `--pref=layout_servo_svg_enabled=true` to build supported inline SVG scenes directly from layout.
The layout path supports shapes, paths, solid fills, strokes, dashes, linear and radial gradients,
transforms, nested viewports and group opacity.

The initial Windows build passed all 39 `svg/shapes` tests with the preference on and off, including
29 reftests and 38 scripted assertions. Seven additional stroke and viewport-resize reftests passed
with native SVG enabled. See the [native SVG notes](docs/armature/svg-native.md).

### WebNN: neural networks in the browser

Armature implements the W3C [Web Neural Network API](https://webmachinelearning.github.io/webnn/) (WebNN), which
lets web pages build and run machine-learning models on the device's own hardware. Upstream Servo has no WebNN at
all; Chromium ships it behind a flag and Firefox has only an experimental prototype.

- **The whole API:** `navigator.ml`, `MLContext`, `MLGraphBuilder` with every operator in the specification (about 95,
  from `add` to `lstm`), `MLGraph`, `MLOperand` and `MLTensor`, in windows and workers.
- **Real execution:** graphs are compiled and run by [ONNX Runtime](https://onnxruntime.ai/), through the Rust
  [rustnn](https://github.com/rustnn/rustnn) crate, on a dedicated thread so pages stay responsive.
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
