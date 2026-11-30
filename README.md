# Armature: Servo, accelerated with AI

Armature is an unofficial fork of [Servo](https://github.com/servo/servo) that uses AI to accelerate development of
the engine. It is built with an AI coding assistant (Claude Code), and progress is measured by
[web-platform-tests](https://web-platform-tests.org/) conformance. It is **not** affiliated with or endorsed by the
Servo project.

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
at `a8ec884e70b`, up **0.07 percentage points** from the 25 November run on the same test IDs.
Each test has equal weight and earns partial credit for the share of its subtests that pass.
[Measurement details](docs/armature/measurement-notes.md#30-november-2026-full-run)

On the 57,419 test IDs with a result in the Firefox 161.0 Ubuntu 22.04 report, Armature scored
**80.00%** and Firefox scored **83.99%**. Parentheses in the Firefox column show how many tests
had results for each area. [Firefox 161.0 WPT report][firefox-161-wpt]

The historical fork-point comparison reports 69.5% for Armature and 66.5% for upstream Servo
across 61,548 selected tests. The Servo build used `90c3f623175`.
[Historical Servo comparison](docs/armature/measurement-notes.md#historical-servo-comparison)

[firefox-161-wpt]: https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz

| Area | Tests | Armature, 30 Nov | Armature, 25 Nov | Change (points) | Firefox 161.0 |
|---|--:|--:|--:|--:|--:|
| CSS | 29,211 | 79.19% | 79.12% | +0.06 | 84.50% (28,822/29,211) |
| HTML | 10,253 | 81.89% | 81.94% | -0.05 | 81.10% (10,214/10,253) |
| WebGL conformance | 2,939 | 81.92% | 82.17% | -0.25 | — |
| Referrer Policy | 1,483 | 92.84% | 92.84% | 0.00 | 93.54% |
| SVG | 1,422 | 88.20% | 88.34% | -0.13 | 89.73% (1,401/1,422) |
| Encoding | 1,345 | 99.17% | 99.17% | 0.00 | 99.33% |
| Servo-specific tests | 1,248 | 75.87% | 75.63% | +0.24 | — |
| Fetch | 957 | 79.11% | 79.07% | +0.04 | 84.96% |
| Content Security Policy | 918 | 80.38% | 80.22% | +0.16 | 87.99% |
| Editing | 860 | 51.41% | 51.40% | 0.00 | 89.96% |
| DOM | 845 | 86.67% | 86.58% | +0.09 | 85.86% |
| IndexedDB | 820 | 73.32% | 73.44% | -0.12 | 99.30% |
| WebSockets | 799 | 68.95% | 69.08% | -0.13 | 86.11% |
| MathML | 624 | 47.32% | 47.00% | +0.32 | 84.41% |
| WebAssembly | 615 | 68.86% | 69.16% | -0.30 | 85.43% (537/615) |
| XMLHttpRequest | 440 | 94.05% | 93.93% | +0.11 | 97.54% |
| Mixed Content | 388 | 90.52% | 90.39% | +0.13 | 96.12% |
| Shadow DOM | 366 | 68.52% | 68.52% | 0.00 | 82.45% (328/366) |
| Web Audio | 355 | 62.04% | 62.04% | 0.00 | 72.65% |
| Workers | 336 | 96.06% | 96.36% | -0.30 | 95.38% |
| Web Crypto | 334 | 100.00% | 100.00% | 0.00 | 66.89% |
| Streams | 317 | 94.07% | 94.07% | 0.00 | 93.36% |
| Trusted Types | 249 | 90.82% | 90.69% | +0.13 | 99.42% |
| Web Animations | 204 | 93.20% | 93.69% | -0.49 | 91.90% |
| Custom Elements | 203 | 80.13% | 80.13% | 0.00 | 95.11% (202/203) |
| Upgrade Insecure Requests | 197 | 73.18% | 74.20% | -1.02 | 51.52% (194/197) |
| DOM Parsing | 94 | 48.25% | 48.25% | 0.00 | 78.69% (58/94) |
| Compression Streams | 78 | 100.00% | 100.00% | 0.00 | 94.87% |
| Clipboard | 61 | 73.72% | 27.41% | +46.31 | 71.50% |
| Focus | 43 | 63.18% | 60.85% | +2.33 | 90.70% |
| Scroll-driven Animations | 17 | 100.00% | 100.00% | 0.00 | 100.00% |
| WebNN | 598 | 90.23% | 89.94% | +0.29 | 0.43% |
| Everything else | 3,604 | 70.74% | 70.55% | +0.18 | 80.19% (3,592/3,604) |
| **Total** | **62,223** | **79.72%** | **79.65%** | **+0.07** | **83.99% (57,419/62,223)** |

The targeted Windows clipboard run on 24 November passed all 61 tests and 247 subtests.
[Clipboard measurement notes](docs/armature/measurement-notes.md#targeted-html-and-clipboard-runs)

In the 30 November targeted runs, the 1,422 SVG tests scored 88.34% with the default settings and
89.18% with `--pref=layout_servo_svg_enabled`. [SVG measurement notes](docs/armature/measurement-notes.md#svg-rerun-history)

## Added features

Capabilities Armature has that upstream Servo does not, beyond fixes that raise conformance.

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
