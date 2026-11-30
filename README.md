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

The table uses the 7 November 2026 run of 61,548 selected web-platform-tests as its baseline.
Two builds ran on the same machine: upstream Servo at the commit Armature forked from
(`90c3f623175`, 30 October 2026) and Armature at `568f69bdeac`. As on [wpt.fyi](https://wpt.fyi/), each test counts
once, with partial credit for the share of its subtests that pass; the last column counts individual subtests. The
Total row reports 63,770 more passing subtests than upstream Servo (2,088,378 against 2,024,608) and predates the
WebGL rerun. The CSS row records Armature's 15 November 2026 result on the current test selection; its upstream and
subtest figures are carried forward until the next full-suite rerun. On 22 November 2026 the 10,601 tests under
`html/` scored 67.9% before the batch of canvas, `dir`, body margin, lazy loading and render-blocking, preload scanner, lazy loading, form
control, pseudo-class, history, template and editing-attribute work described in [docs/armature/html.md](docs/armature/html.md) and 79.8% after it. On 23 November,
behaviour ported from Gecko (form controls, charset detection, media and text tracks) raised it to 80.05%, and modal
dialogs, the top layer and canvas text and pattern fixes then raised it to 81.11%; the HTML row has not been remeasured
against upstream Servo yet.

On 24 November 2026, the Windows release build passed all 61 `clipboard-apis/` test cases and all
247 subtests. The previous Armature build fully passed 13 of 61 test cases and scored 27.4% with
partial credit. The current suite checks CSS preservation and sanitization in HTML and SVG and
delegates `clipboard-write` to the cross-origin frame used to test write cancellation. The Clipboard
row uses the 7 November upstream score and the 24 November Armature score. The Total row still
reflects the earlier full-suite run.

A full run of Armature alone on 25 November 2026, with service workers newly enabled, scored **79.65%** across 62,223
tests (upstream Servo was not rerun). Enabling service workers lets the `.any.serviceworker.html` variants of about
450 tests run instead of erroring. Several rows in the table are out of date: in that run SVG scored 88.3%, IndexedDB
73.4%, Fetch 79.1%, Referrer Policy 92.8% and Workers 96.4%.

On 29 November 2026, SVG-only release runs covered 1,422 tests. On the 1,401 test IDs shared with the Firefox 161.0
reference, Armature scored **88.48%** with the default renderer and **89.27%** with native SVG enabled. Firefox
scored **89.73%** on those IDs. The native SVG renderer is available through `--pref=layout_servo_svg_enabled`.
See the [SVG measurement notes](docs/armature/measurement-notes.md#svg-rerun-history).

The Firefox column combines the [24 November 2026 public Firefox 160.0.1 run on Ubuntu 22.04][firefox-wpt]
with a targeted headless Firefox 160.0.1 run on Windows for IDs missing or skipped in the public report.
Scores average the subtest pass fraction for each matched test ID. Tests without subtests count as a full
pass or a failure. Parentheses show coverage where some IDs still have no result. Some Servo-specific
tests depend on private Servo APIs. The [measurement notes](docs/armature/measurement-notes.md#firefox-reference)
give the run details and describe where the Firefox and Servo test selections differ.

[firefox-wpt]: https://storage.googleapis.com/wptd/056c528ccb5844b01628e0cd667520535dee16cc/firefox-160.0.1-linux-22.04-d60efb357b-summary_v2.json.gz

| Area | Tests | Firefox | Upstream Servo | Armature | Change (points) | Subtests newly passing |
|---|--:|--:|--:|--:|--:|--:|
| CSS | 29,542 | 84.0% | 67.0% | **78.87%** | +11.9 | +23,261 |
| HTML | 10,253 | 81.0% | 66.7% | 68.1% | +1.4 | +18,030 |
| WebGL conformance | 2,939 | 97.3% (2,539/2,939) | 40.5% | **82.2%** | +41.7 | — |
| Referrer Policy | 1,483 | 93.5% | 86.3% | 87.0% | +0.7 | +11 |
| SVG | 1,411 | 89.1% | 24.9% | 46.7% | +21.8 | +3,658 |
| Encoding | 1,345 | 99.3% | 98.3% | 98.3% | +0.0 | +9 |
| Servo-specific tests | 1,229 | 63.4% | 75.6% | 75.6% | -0.0 | +4 |
| Fetch | 957 | 83.4% | 66.6% | 66.8% | +0.2 | +47 |
| Content Security Policy | 918 | 88.0% | 79.5% | 80.0% | +0.5 | +10 |
| Editing | 860 | 90.0% | 49.8% | 51.4% | +1.6 | +8,857 |
| DOM | 845 | 85.8% | 76.3% | 85.9% | +9.6 | +2,107 |
| IndexedDB | 820 | 99.3% | 57.4% | 57.4% | +0.0 | +0 |
| WebSockets | 799 | 86.1% | 68.1% | 68.1% | +0.0 | +0 |
| MathML | 624 | 84.1% | 45.6% | 46.8% | +1.2 | +40 |
| WebAssembly | 615 | 85.4% (537/615) | 65.3% | 68.9% | +3.6 | +449 |
| XMLHttpRequest | 440 | 97.5% | 92.1% | 93.8% | +1.7 | +88 |
| Mixed Content | 388 | 96.1% | 87.6% | 87.4% | -0.1 | -1 |
| Shadow DOM | 366 | 75.5% | 67.3% | 68.2% | +0.9 | +28 |
| Web Audio | 355 | 72.6% | 58.9% | 62.0% | +3.1 | +126 |
| Workers | 336 | 95.4% | 91.8% | 92.1% | +0.3 | +1 |
| Web Crypto | 334 | 66.9% | 97.5% | 99.4% | +1.9 | +2,036 |
| Streams | 317 | 93.4% | 91.6% | 94.1% | +2.4 | +320 |
| Trusted Types | 249 | 99.4% | 86.7% | 89.2% | +2.6 | +85 |
| Web Animations | 204 | 91.1% | 27.6% | 86.7% | +59.1 | +3,479 |
| Custom Elements | 203 | 95.0% | 76.1% | 79.5% | +3.4 | +156 |
| Upgrade Insecure Requests | 197 | 50.7% | 73.6% | 73.1% | -0.5 | -6 |
| DOM Parsing | 94 | 52.9% | 43.5% | 48.8% | +5.2 | +51 |
| Compression Streams | 78 | 94.9% | 70.2% | 73.7% | +3.5 | +63 |
| Clipboard | 61 | 63.7% | 25.8% | **100.0%** | +74.2 | — |
| Focus | 43 | 90.7% | 60.9% | 60.9% | +0.0 | +0 |
| Scroll-driven Animations | 17 | 100.0% | 21.6% | 100.0% | +78.4 | +372 |
| WebNN | 598 | 0.4% | — | **89.9%** | — | +12,772 |
| Everything else | 3,604 | 79.8% | 69.5% | 69.6% | +0.1 | +606 |
| **Total** | **61,548** | **84.5%** (61,124/61,602) | **66.5%** | **69.5%** | **+2.9** | **+63,770** |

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
- **Conformance:** `webnn/` in web-platform-tests passes 12,772 of 13,755 subtests (89.9%).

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
