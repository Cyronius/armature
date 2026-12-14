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
| CSS | 29,211 | 84.50% (28,822/29,211) | 67.0% | 79.19% | +12.2 | -5.19 |
| HTML | 10,253 | 81.10% (10,214/10,253) | 66.7% | 81.89% | +15.2 | +0.96 |
| WebGL conformance | 2,939 | — | 40.5% | 81.92% | +41.4 | — |
| Referrer Policy | 1,483 | 93.54% | 86.3% | 92.84% | +6.5 | -0.70 |
| SVG | 1,422 | 89.73% (1,401/1,422) | 24.9% | 88.20% | +63.2 | -1.24 |
| Encoding | 1,345 | 99.33% | 98.3% | 99.17% | +0.9 | -0.16 |
| Servo-specific tests | 1,248 | — | 75.6% | 75.87% | -0.1 | — |
| Fetch | 957 | 84.96% | 66.6% | 79.11% | +12.5 | -5.85 |
| Content Security Policy | 918 | 87.99% | 79.5% | 80.38% | +0.9 | -7.61 |
| Editing | 860 | 89.96% | 49.8% | 51.41% | +1.6 | -38.56 |
| DOM | 845 | 85.86% | 76.3% | 86.67% | +10.4 | +0.81 |
| IndexedDB | 820 | 99.30% | 57.4% | 73.32% | +15.9 | -25.99 |
| WebSockets | 799 | 86.11% | 68.1% | 68.95% | +0.9 | -17.16 |
| MathML | 624 | 84.41% | 45.6% | 47.32% | +1.7 | -37.09 |
| WebAssembly | 615 | 85.43% (537/615) | 65.3% | 68.86% | +3.6 | -6.57 |
| XMLHttpRequest | 440 | 97.54% | 92.1% | 94.05% | +1.9 | -3.50 |
| Mixed Content | 388 | 96.12% | 87.6% | 90.52% | +2.9 | -5.60 |
| Shadow DOM | 366 | 82.45% (328/366) | 67.3% | 68.52% | +1.2 | -7.92 |
| Web Audio | 355 | 72.65% | 58.9% | 64.07% | +5.2 | -8.58 |
| Workers | 336 | 95.38% | 91.8% | 96.06% | +4.3 | +0.68 |
| Web Crypto | 334 | 66.89% | 97.5% | 100.00% | +2.5 | +33.11 |
| Streams | 317 | 93.36% | 91.6% | 94.07% | +2.5 | +0.71 |
| Trusted Types | 249 | 99.42% | 86.7% | 90.82% | +4.1 | -8.60 |
| Web Animations | 204 | 91.90% | 27.6% | 93.20% | +65.6 | +1.30 |
| Custom Elements | 203 | 95.11% (202/203) | 76.1% | 80.13% | +4.0 | -15.07 |
| Upgrade Insecure Requests | 197 | 51.52% (194/197) | 73.6% | 73.18% | -0.4 | +21.76 |
| DOM Parsing | 94 | 78.69% (58/94) | 43.5% | 48.25% | +4.7 | -7.24 |
| Compression Streams | 78 | 94.87% | 70.2% | 100.00% | +29.8 | +5.13 |
| Clipboard | 61 | 71.50% | 25.8% | 73.72% | +47.9 | +2.22 |
| Focus | 43 | 90.70% | 60.9% | 98.84% | +37.9 | +8.14 |
| Scroll-driven Animations | 17 | 100.00% | 21.6% | 100.00% | +78.4 | +0.00 |
| WebNN | 598 | 0.43% | — | 90.23% | — | +89.80 |
| Everything else | 3,604 | 80.19% (3,592/3,604) | 69.5% | 70.74% | +1.2 | -9.22 |
| **Total** | **62,223** | **83.99% (57,419/62,223)** | **66.5%** | **79.72%** | **+13.1** | **-3.99** |

The targeted Windows clipboard run on 24 November passed all 61 tests and 247 subtests.
[Clipboard measurement notes](docs/armature/measurement-notes.md#targeted-html-and-clipboard-runs)

In the 30 November targeted runs, the 1,422 SVG tests scored 88.34% with the default settings and
89.18% with `--pref=layout_servo_svg_enabled`. [SVG measurement notes](docs/armature/measurement-notes.md#svg-rerun-history)

## Added features

Capabilities Armature has that upstream Servo does not, beyond fixes that raise conformance.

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

Sites can use `new DynamicsCompressorNode(context)` or `context.createDynamicsCompressor()` in
real-time and offline audio graphs. The compressor supports mono and stereo input, parameter
automation, and gain-reduction metering. Custom JavaScript audio processors using `AudioWorklet`
or `ScriptProcessorNode` remain unsupported. [Web Audio test results](docs/armature/measurement-notes.md#web-audio-rerun)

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

The shell has two layouts, chosen in Settings under Appearance. **Classic** is the default.

Classic keeps a tab strip and a toolbar at the top of the window: Back, Forward, Reload, one field for addresses and
searches, Downloads, the sidebar button and the menu. Tapping Alt on its own opens the menu.

- **Tabs** scroll with the wheel when there are more than fit. A right-click on a tab offers Reload, Close, Close
  other tabs and Move to a new group. Tab groups show a name and a coloured mark in the strip.
- **The address field** selects the address on Ctrl/Cmd+L or a click. Typing searches tabs, bookmarks, history and
  commands in a list under the field, and Enter opens an address or a search (Ctrl/Cmd+Enter in a new tab). The
  star bookmarks the page.
- **The bookmarks toolbar** (Ctrl/Cmd+Shift+B) shows bookmarks under the toolbar.
- **The sidebar** holds Tabs, Bookmarks and History panels (Ctrl/Cmd+B and Ctrl/Cmd+H). Drag its edge to resize it.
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
