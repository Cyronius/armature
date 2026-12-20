# Viewers

A viewer is an internal web page that displays a resource the engine does not render itself. PDF and Markdown are
the first ones, but the mechanism is generic: a registry of viewers keyed by content type, a capability that limits
each viewer to the resource it was opened for, and a per-type choice in settings.

The shell is not involved in deciding what to render. Like downloads, content dispatch is a browser concern, so it
lives in servoshell and every shell gets it. Shells only draw the chrome around a viewer (the tab toolbar, the
"ask" prompt, the settings list), through the shell API.

## Goal

Make Armature read what people actually open, not only web pages. A PDF, a Markdown file, a folder or an archive
opens in a viewer that is as much a part of the browser as the shell is: a web page, registered by a manifest,
limited to the single resource it was opened for, and working the same in every shell. Reading is always safe and
never executes anything; every action that leaves the browser (print, save, share, open externally) is explicit and
user-driven, and is the only way content or authority escapes the viewer.

## Principles

- Viewers are web pages bundled as resources, like the shell. No native viewer UI.
- The web platform's own rendering always wins: HTML, plain text, images, SVG and XML never go to a viewer.
- A viewer gets access to one resource (a document, a directory or an archive) and nothing else.
- The user's per-type choice wins over automatic dispatch.
- A viewer never makes a document executable, and nothing in the browser launches an executable.

## Registry

Each viewer is a directory of resources plus a manifest entry. The bundled registry is a static file
(`ports/servoshell/desktop/viewers.json`, or an equivalent resource) so that a viewer can be added without touching
dispatch code.

```json
{
  "id": "markdown",
  "name": "Markdown",
  "kind": "html",
  "mimeTypes": ["text/markdown", "text/x-markdown"],
  "extensions": ["md", "markdown"],
  "entry": "markdown/index.html",
  "defaultFor": ["text/markdown"],
  "canShowSource": true
}
```

- `kind` is `html` (renders as a document), `canvas` (paints, like PDF) or `text` (a plain reader). It tells the shell
  what toolbar actions make sense and tells the security review what to expect.
- `priority` breaks ties when two viewers claim a type; the user's choice overrides it.
- `canShowSource`: the viewer can offer the original bytes.

A manifest can also match on scheme and kind rather than MIME. The folder view is
`{"matches": {"schemes": ["file"], "directory": true}}`. `mimeTypes` and `extensions` are just other keys of the
same predicate, so a viewer never needs dispatch code of its own.

## Resolving a type

Dispatch happens for top-level navigations only, and for `embed`, `iframe` and `object` when the type is one a
viewer handles (a PDF inside a page should not fall back to a blank frame). Subresources are never intercepted.

Order of decisions:

1. `Content-Disposition: attachment` means download. A viewer never overrides it.
2. A directory (or an archive entry path) matches by scheme and kind first: the folder view. There is no per-type
   choice for it.
3. The user's saved choice for the type: `internal`, `external`, `download`, or `ask`.
4. A specific `Content-Type` from the server, looked up in the registry.
5. A generic type (`text/plain`, `application/octet-stream`, no type) or a `file:` URL: fall back to the extension,
   via `mime_guess` as `protocols/resource.rs` already does.
6. Nothing matches: render natively if the engine can, otherwise download.

Content type and extension are not required to agree. They often cannot: a URL such as `/download?id=42` has no
extension, raw GitHub serves `.md` as `text/plain`, and many hosts serve PDFs as `application/octet-stream`. The
rules above prefer the specific server type, use the extension only when the type is generic, and never let
sniffing promote content *to* HTML or an executable (the "gotta sniff 'em all" dangerous types). A disagreement is a
hint in the "ask" prompt ("this looks like a PDF, but the server says text/plain"), never a gate, and an explicit
user choice always wins.

## Capability

When the browser opens a viewer it mints a capability for one resource root, usually a document:

```rust
struct ViewerCapability {
    handle: String,          // 128 random bits, hex
    source: ResourceSource,  // never given to the page
    root: RootKind,          // File, Directory or Archive
    mime: Option<Mime>,      // none for a directory
    disposition: Disposition,
    length: Option<u64>,
}
```

`ResourceSource` is a byte provider (a URL, a directory path, an archive entry), not a `Url`, because a directory
and an archive member are roots too.

The viewer loads from `armature-viewer://<handle>/` and reads through the same scheme:
`armature-viewer://<handle>/content`. A servoshell protocol handler serves those bytes by fetching `source` with
the session's network stack, so cookies and authentication work without ever being exposed to the page, and
`Range` requests are supported for large files.

- The handle is opaque and unguessable, and exists only while the viewer is open. Navigating or closing the tab
  drops it.
- The viewer origin is separate from the chrome origin. A viewer gets none of the chrome's privileges: no
  `mutateDOM`, no `profile.*`, no settings.
- The viewer is told the document's display name and type through its entry URL, never the source URL, so it cannot
  read anything else by rewriting a path.
- For `Directory`, `armature-viewer://<handle>/entries` lists the directory and files under it are read through
  the same handle. Symlinks that resolve outside the root are refused.
- For `Archive`, `entries` lists the members and `content?path=...` reads one, decompressed under the limits in the
  archive section. An entry opened as a document gets its own capability whose source is that entry, so viewers
  nest naturally.

Extraction is not a capability. Getting files out of an archive or a folder is a save through the download path
and the file chooser, never a write from the viewer.

Rejected alternative: passing bytes over the shell API's JSON console transport. A 50 MB PDF would be base64 in
`console.log` messages. The scheme handler gives normal `fetch`, streaming and ranges instead.

Relative subresources (images in a Markdown file, fonts and CMaps for a PDF) are an open question below.

## Viewer page contract

- Fetch content from `armature-viewer://<handle>/content`. It is the only resource the page can reach.
- Draw the content and in-page controls (zoom, page navigation, source toggle). Tab-level actions (open
  externally, save, show source) are the shell's, driven by what `updateChrome` reports for the tab.
- Work without the shell: the same viewer page runs headless and in any shell.
- Treat the document as untrusted. Markdown produces HTML and must be sanitized; a PDF viewer must not hand PDF
  JavaScript any authority (PDF.js disables embedded JS anyway).

## Shell API additions

Following the style of `shell-api.md`:

### Shell → interface

`updateChrome`'s tab entries gain `viewer`, when a viewer is showing:
`{id, name, kind, canShowSource, mime}`. There is no source URL in it.

### Interface → shell

| `op` | Parameters | Effect |
|---|---|---|
| `viewer.external` | `{tab}` optional | Open the document in the system's default application. Refused for executable types. |
| `viewer.save` | `{tab}` optional | Save the document with a file chooser. |
| `viewer.source` | `{tab}` optional | Navigate the tab to the original document, bypassing the viewer for this load. |
| `contentHandling.list` | `{id}` | Reply with every entry, defaults merged with overrides: `[{mime, extensions, name, choice, defaultChoice, viewers: [{id, name}]}]`. |
| `contentHandling.set` | `{id, mime, extensions?, choice}` | Create or update an entry. `choice` is `internal`, `external`, `download` or `ask`. Stored with the profile, not with the shell's opaque settings blob, because servoshell acts on it. |
| `contentHandling.remove` | `{id, mime}` | Drop the user's entry for that type, back to the registry default. |
| `contentHandling.reset` | `{id}` | Drop every user entry. |

The "ask" prompt is a page dialog like the others: `{id, kind: "content", mime, url, name, options}` answered with
`dialogResponse` and the chosen `option`. It belongs to its tab and is not modal.

The bundled shell's settings get a Content list, and any other shell that draws settings does the same through these
ops. Each row shows the type's name and extensions, the current viewer, and the choice. A user entry can be removed
(back to the default) and the whole list reset. "Add file type" opens a small form (MIME type, optional extensions,
choice) and sends `contentHandling.set`. The list belongs to the browser's profile data, so no shell owns it.

## Document actions

Actions that leave the browser go through one vocabulary shared by pages, viewers, the shell and the OS: `print`,
`save`, `download`, `share` and `openExternal`. The shell is the only part that talks to the OS; a page or viewer
only asks. Standard web APIs map onto it instead of getting parallel private ones:

| Web platform | Action |
|---|---|
| `window.print()` | `print` |
| `navigator.share()` / `canShare()` | `share` |
| `<a download>`, `Content-Disposition` | `download` (already handled) |
| `window.open(url)` | `openTab` (already handled) |

An action record is `{id, action, tab, target: {kind: "document" | "link", url?, mime?, name?}, options}`, answered
through `finishChromeRequest` with `{id, result: "done" | "cancelled" | "error", error?}`.

- A page or viewer can only act on itself: its own document, or a URL it could navigate to. Never another tab.
- Page-initiated actions need a user gesture, and the shell may still refuse (policy, rate limit).
- No content leaves the machine without a visible user action. Sharing a file is the user's choice in the share UI.
- The shell draws this UI (print preview, share target picker) as web chrome; only the OS dialogs are native.
- Headless has no UI: `print` may write a PDF to a file, `share` fails.

- **print**: needs pagination and `@media print` in layout, which is real work of its own; the print preview UI
  waits on it. The PDF viewer prints the source document, not the rendered canvas.
- **save**: a page saves as HTML or its original bytes; a viewer saves its document (`viewer.save` above).
- **share**: the OS share sheet where there is one; otherwise copy link / save file. A page shares its URL, a file
  shares its path, and only when the user picks it.
- **openExternal**: `viewer.external` above for a viewer; a page's link only from a context menu.

## Executables

Executable content is classified by both type and extension (`application/x-msdownload`, `application/vnd.microsoft.portable-executable`,
`application/x-mach-binary`, `application/x-elf`, `application/java-archive`; `.exe .dll .msi .scr .com .bat .cmd .ps1 .jar` and the like).

- No viewer, ever, and "external" is not an option for these types.
- The only choices are `download` and `ask`. The ask prompt says what it is and offers Download or Cancel.
- A downloaded executable is marked as coming from the internet (Zone.Identifier / Mark of the Web on Windows, the
  quarantine attribute on macOS) so the OS's own protection sees it.
- Opening one from the downloads list requires a second explicit confirmation, and `openDownload` must not pass it
  to `open_with_desktop` silently.
- Scanning: never upload a file automatically. The default is the OS (Defender, SmartScreen). An optional
  "check this file" action looks up the file's hash first, which sends no content; uploading the file itself is a
  separate, explicit consent.

## Built-in viewers

### Markdown

- CommonMark plus tables and strikethrough. The first version renders in the page with a sanitizer; a Rust renderer
  compiled to Wasm is the later option if big files are slow.
- Raw HTML in the document is disabled by default, and can be enabled per document by the user.
- Links: `http`, `https`, `mailto` and `file` only. `javascript:` and `data:` are dropped.
- Source toggle: the bytes, as text.

### PDF

- PDF.js, bundled, loaded lazily the first time a PDF is opened.
- Needs canvas and a text layer. The worker is a spike: run PDF.js on the main thread if workers are a problem.
- Range requests through the capability, so a large PDF is not read into memory at once.
- Password-protected PDFs ask in the viewer, not in the shell.

### Folder view

Navigating to a directory (`file:///C:/code/`) shows a read-only listing. It is not a per-type choice: a directory
has no MIME type, and "ask" or "external" makes no sense for it.

- Entries are ordinary navigations, so each file is dispatched normally afterwards (a `.md` opens Markdown, an
  image renders natively). Breadcrumbs navigate to parent directories.
- `entries` returns names, kinds, sizes and modification times through the capability, never raw filesystem paths.
  Hidden files are listed only when the user asks.
- Writes (delete, rename, new folder, moves) are out of scope: that is a larger privilege than reading and needs
  its own capability and confirmation story.
- "Open in file manager" is an external action, the same `open_with_desktop` path downloads use for folders.

### Archive view

A zip is a directory with compression, so it is the folder view over an `Archive` root. `docx`, `xlsx`, `pptx`
and `jar` are zips too, so the same viewer can inspect them. Browsing a `.jar` is fine even though the executable
policy forbids running it: listing is not executing.

- Entries are dispatched by name and type when opened, through a nested capability.
- The archive's central directory is read with range requests, so a large archive is not downloaded to list it.
- Extraction is a save, not a viewer power: the user picks a destination in the file chooser and every file goes
  through the download path, Mark of the Web included.
- Limits, enforced while streaming and never trusting header sizes: a total uncompressed budget (1 GiB), a
  per-entry cap, an entry count cap, a compression ratio cap (100:1) and an archive nesting depth, all counted
  globally. Abort past them.
- Entry names are untrusted: normalize separators, refuse absolute paths and `..` on extraction, and never create
  symlink entries or follow them while browsing.
- Encrypted archives prompt in the viewer. AES is supported if the crate does; ZipCrypto is shown as weak.
- `tar` and `tar.gz` come later; the provider abstraction makes them a small addition.

## Wasm

Speedups belong in hot numeric code, not in the viewer's DOM code. Prefer compiling Rust to Wasm (we already have
Rust) over compiling JS or TS: AssemblyScript is the practical TS-like subset, but it covers static, numeric code
only. PDF image decoding and colour management are the plausible wins, and PDF.js already ships small Wasm modules
for those. Measure before adding any.

## Phases

1. **Dispatch skeleton.** Registry loading, type resolution, downloads as the fallback, the `contentHandling`
   CRUD ops, and the Content list in the bundled shell (`chrome.html`) with add, edit, remove and reset. Unit tests
   in `ports/servoshell/test.rs` style for the resolution table. No viewer yet.
2. **Capability.** The `armature-viewer` protocol handler and a trivial text viewer, to prove the origin split,
   ranges and teardown.
3. **Markdown.** Sanitizer, source toggle, the settings row and the ask prompt.
4. **PDF.** Spike PDF.js (canvas, worker, fonts), then ship it.
5. **Folder and archive view.** Directory and archive roots, the zip provider with its limits, no extraction yet.
6. **Document actions.** Share and save first; print once layout has pagination and `@media print`.
7. **Executables.** Classification, the download warning, Mark of the Web, the hash lookup.

Third-party viewer installation is deliberately out of scope: the registry is bundled and the user's choice is
per type. Running installed code in a viewer would need its own sandbox story first.

## Open questions

- **Relative subresources.** An image next to a Markdown file is arguably part of the document. Proposal: the
  capability also serves subresources under the document's base, read-only, restricted to the same directory
  subtree for `file:` and the same origin for `http(s)`; the viewer's document itself stays the only navigable
  resource. Needs a decision before Markdown ships.
- **Where the chooser lives.** A "Content" section in settings, or a separate Applications panel mirrored from
  Firefox. The API above is the same either way.
- **Toolbar ownership.** Tab-level actions in the shell, in-page actions in the viewer, as proposed; confirm no
  shell wants to draw the whole thing itself.
- **PDF.js worker support** in this engine.
- **Print layout.** Pagination and `@media print` are a layout feature of their own; the print UI is only as good
  as they are.
- **Per-site overrides** (`example.com` always downloads PDFs): useful, later.

## Conformance

None of this is web-platform behavior. Interception is embedder-side and only for top-level navigations, so WPT
runs are unaffected; the headless port has no shell or viewer registry.
