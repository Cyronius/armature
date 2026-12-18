# Browser feature gaps

A working list of the features that mainstream browsers (Chrome, Firefox, Safari) have and Armature does not,
as of 6 December 2026. It is drawn from the per-area status docs under `docs/armature/` and from what is
actually present in the source tree. It deliberately focuses on capability holes, not individual WPT
failures; see `docs/armature/` and the README conformance table for test-level detail.

Context: Armature is in good shape on the tested core — 92.66% on selected CSS tests, 95.89% on HTML, and
98%+ on Fetch, DOM, WebSockets, IndexedDB and WebAssembly. The gaps below are the exceptions, concentrated in
layout features that were never implemented, isolation/offline APIs, and browser-shell features.

## Engine and web platform

### 1. CSS multi-column layout is entirely missing

`column-count`, `column-width`, balancing, `column-span: all` and column rules are parsed but not laid out.
`docs/armature/multicol.md` is labelled "Status: proposal, not started" (5 December 2026), with a separate
handoff doc. About 370 `css-multicol` tests carry failure expectations. This is a common feature for
article and magazine-style layouts that Firefox and Chrome handle well.

### 2. No cross-origin isolation

COOP and COEP headers are parsed for documents and workers, but `crossOriginIsolated` is *always false*
because opener policies are incomplete and do not work across processes (`docs/armature/html.md`). As a
result SharedArrayBuffer and `Atomics.wait` are effectively unavailable — the DOM notes cite about 210
`TextEncoder.encodeInto()` / `TextDecoder` streaming subtests that fail for this reason. Isolation-gated
APIs cannot be used.

### 3. Service workers cannot intercept fetch

Registration and execution now work in WPT runs, but roughly 45 tests waiting on fetch interception,
`clients` or back-forward cache support simply time out (`docs/armature/other.md`). There is no real
offline or PWA behaviour. Push API, Background Sync and Web Locks have no WebIDL at all.

### 4. Whole API families are absent

Checked against `components/script_bindings/webidls/` — the following have no interface files:

- Web Speech (speech synthesis and recognition)
- Payment Request
- Web Share
- WebUSB, Web Serial, WebHID, Web MIDI, Web NFC
- File System Access
- WebTransport and `WebSocketStream`

Some of these are Chromium-only, but speech synthesis and share/payment are broadly available in other
browsers. WebRTC, WebGPU, Bluetooth and WebXR do have interfaces in the tree, but are far less mature than
the core engine; WebRTC's GStreamer backend is still marked TODO in places.

### 5. Rendering, layout and forms

From `docs/armature/css.md` and `docs/armature/html.md`:

- No ruby, `::first-line`, `text-spacing-trim`, anchor positioning, `@starting-style`, `@page` margin
  rules, `background-clip: text`, or intrinsic `auto-fill` tracks. `subgrid` is parsed but not laid out;
  Grid Lanes subgrid and `resize` handles are missing.
- Fieldset/legend rendering (the legend drawn over the border) is not implemented.
- MathML layout is missing; the parser is there but not the layout.
- `showPicker()` validates the request but shows no native picker.
- Canvas text is not reordered for bidi, and uses estimated baselines for web fonts whose `BASE` table the
  OpenType sanitiser drops.
- Drag and drop works only for draggable elements inside one document — not for selections, text, links
  started without a draggable element, other documents, or the operating system.
- Editing commands are limited to a subset of `document.execCommand`; many editing tests still fail.
- CSS Typed OM is incomplete: broader value types and iteration remain unfinished, and many property
  tests need `computedStyleMap()`.

### 6. Partial but present features

- WebVTT: 248 timeouts in the December conformance run (`docs/armature/conformance-runs.md`).
- WebGL2: 368 dEQP files still disabled (`docs/armature/webgl.md`).
- Web Audio: no configurable audio render quantum (`renderSizeHint`).
- WebNN: works but CPU-only; `accelerated` is always false, with no GPU or NPU backend
  (`docs/armature/webnn.md`). GPU-device overloads and `MLTensor` export are missing.
- WebSockets: no `WebSocketStream` and no WebSocket over HTTP/2.
- WebAssembly: no type reflection (a SpiderMonkey build option).
- Clipboard: rich native formats and system-wide change notifications on platforms other than Windows are
  still pending (`README.md`).

## Browser shell and product features

- **No extensions/add-ons.** Nothing in `ports/servoshell` implements an extension system.
- **No built-in DevTools UI.** A remote devtools server exists, but there is no inspector/console panel in
  the shell.
- **No printing or PDF viewer.** `window.print()` is an explicit no-op ("There is no printing, which the
  specification allows", `components/script/dom/window/window.rs`), and there is no PDF viewer in the tree.
- **Privacy mode exists**, but no actual spellchecking — `spellcheck` is only reflected as an attribute
  in the DOM. Privacy mode isolates site data and suppresses shell history/session writes; see below.
- **Shell swapping is only a design document** (`docs/armature/shells.md`), not an implemented feature.
- **Form autofill is minimal** (lowercased autofill values only); there is no password manager, though a
  profile-local passkey vault exists.
- Session restore does not save form contents or resubmit POST bodies (`README.md`).

## Privacy mode limits

Privacy windows use the engine's private resource and storage threads, so cookies, HSTS, auth cache, HTTP
cache, localStorage, IndexedDB and Cache Storage are separate from normal windows and are not written to
the profile. The shell also suppresses history, bookmarks, downloads list, board/drawer changes and session
snapshots while a privacy window is open. Remaining limits:

- Downloads still write files to the user's Downloads directory (they are not kept in memory).
- Page-created popups from a privacy window inherit its privacy, but auxiliary windows opened under
  WebDriver use ordinary storage.
- The profile-local passkey vault still persists passkeys to disk; it is not isolated by privacy mode.

## Sources

- `README.md` — conformance table, added features, shell and clipboard notes
- `docs/armature/css.md`, `html.md`, `dom.md`, `other.md` — per-area "What has not been done" sections
- `docs/armature/multicol.md`, `multicol-handoff.md` — multi-column proposal, not started
- `docs/armature/webgl.md`, `webnn.md`, `editing.md`, `svg.md` — feature-specific gaps
- `docs/armature/conformance-runs.md` — per-directory run results
- `components/script_bindings/webidls/`, `ports/servoshell/`, `components/script/dom/window/window.rs`
