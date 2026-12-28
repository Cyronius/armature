# Browser extensions

Armature runs extensions in the WebExtensions format that Firefox and Chrome use. This is stage 1: the base. An
extension loads from a folder with a command line option, and there is no interface for it yet.

```
servoshell --load-extension=path/to/extension
```

Repeat the option for more extensions. Errors and warnings of the manifest go to the log. Without an extension there is
no extra process, thread or script.

## Parts

| Part | Place | Work |
|---|---|---|
| Reader | `components/webextensions` | Reads the manifest, the messages and the permissions. It contains no engine code. |
| Host | `ports/servoshell/desktop/extensions/mod.rs` | Decides what an extension may do, and connects its scripts and pages. |
| Bridge | `ports/servoshell/desktop/extensions/bridge.js` | Gives a script the `browser` object, which is also `chrome`. |
| Files | `ports/servoshell/desktop/extensions/protocol.rs` | Serves `moz-extension://` addresses. |
| Storage | `ports/servoshell/desktop/extensions/storage.rs` | Keeps the data of `browser.storage`. |
| Engine | `UserScript`, `UserStyleSheet`, `UserScriptPort` | Runs scripts in [isolated worlds](isolated-worlds.md) and carries their messages. |

A script of an extension reaches the host only through its port. The engine gives the port to the bridge and removes it
before another script runs. The engine writes the source of each message: the document, its address and the name of the
world. The host finds the extension and its rights from that, never from the text of the message. In a page process that
an attacker controls, this source is not reliable. So the host gives content scripts only the functions that they need.

## Supported

- **Manifest:** versions 2 and 3, `background` (page, scripts, or a service worker script that runs as a page),
  `content_scripts`, `web_accessible_resources`, `default_locale`, the id from `browser_specific_settings`.
- **Everywhere:** `runtime` (`id`, `getURL`, `getManifest`, `getVersion`, `getPlatformInfo`, `sendMessage`, `connect`,
  `onMessage`, `onConnect`, `lastError`), `i18n`, `extension.getURL`, and `storage` with its permission.
- **Pages of the extension only:** `runtime.onInstalled`, `runtime.onStartup`, and `alarms` with its permission.
- Each function returns a promise, or takes a callback as its last argument.

A key or a permission that is not supported gives a warning. The extension loads without it.

WebDriver can install the extension in a folder and remove it again, with its data. While WebDriver controls the browser,
the pages of an extension also have `browser.test`. A web page gets the results only if its address contains `.extension`,
as those of the web platform tests do.

## Behaviour

- **Background page:** it opens at the start of the browser and when an event needs it. After 30 seconds without
  work it closes. An open port or a message without an answer keeps it open. A page with manifest version 2 stays
  open, unless `persistent` is `false`.
- **Events** wait for a background page that starts. Its `load` event marks the moment when all its listeners are known.
- **Storage:** `local` and `sync` are in `extensions/<name>/storage.json` in the profile. `sync` stays on this computer.
  `session` is only in memory, and content scripts need `setAccessLevel` for it. The limits are 10 MB for `local` (100 MB
  with `unlimitedStorage`), 100 KB for `sync` and 10 MB for `session`. Values are JSON, so a `Date` becomes a text.
- **Alarms** end with the browser. The shortest period is 30 seconds.
- **Style sheets** of an extension rank as the first of the page's own. So a rule of the page wins at the same weight.
- **Where extensions do not work:** privacy windows, the interface, `servo:` pages and the pages of other extensions.

## Protection of the files

The host name in `moz-extension://` addresses is new at each start, so that a page cannot find out which extensions are
there. A page of the web gets only the files that `web_accessible_resources` shares with it. A page of an extension runs
only script files of that extension: a content security policy blocks inline scripts and `eval`.

## Not there yet

Stage 2 brings `tabs`, `scripting`, buttons with popups, menus and the interface to install and remove extensions.
See [issue 3](https://github.com/Cyronius/armature/issues/3). Also missing:

- `content_security_policy` of the manifest, and content scripts in the world of the page.
- `sender.tab`, `runtime.getBackgroundPage`, `runtime.openOptionsPage`, and messages between extensions.
- `fetch` of an extension page to other sites without CORS.
