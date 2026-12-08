# Shell API

The browser interface (`ports/servoshell/desktop/chrome.html`, or any other frontend that replaces it) is an
ordinary web page in a privileged WebView. It uses only web technologies. Everything it needs from outside the web
platform comes from servoshell through the messages below. Keep this file in step with
`ports/servoshell/desktop/chrome.rs` when adding to the API.

## Transport

- **Interface → shell:** `console.log("armature-chrome:" + JSON.stringify({op, ...params}))`. The shell reads these
  from the chrome WebView's console only. Requests that expect an answer carry an `id`; the answer arrives through
  `finishChromeRequest`.
- **Shell → interface:** the shell calls functions the page defines on `window`, each with one JSON argument.

The chrome WebView is hidden from devtools and WebDriver.

## Shell → interface

| Function | Argument | When |
|---|---|---|
| `updateChrome(tabs)` | Array of tabs, in window order: `{id, active, url, title, loading, back, forward, opener, icon, dialog}` | A tab changed. `icon` is a data URL or null. `dialog` is the tab's oldest open page dialog or null (see below). |
| `updateBrowser(state)` | `{window: [width, height], drawer, board, lines, bookmarks, history, downloads, closed, canReopen, canRestore, profileData, ...}` | Browser-wide state changed. `profileData` says whether this run keeps saved passwords, cards and addresses (see below). |
| `chromeEvent(event)` | `{type}`: `summon` (lone Alt), `dismiss` (press on the page), `corner` / `cornerLeave` (pointer at the top-left corner), `pointer` / `pointerUp` with `x`, `y` while the interface holds the pointer capture | Input the shell saw outside the interface. |
| `finishChromeRequest(reply)` | `{id, result}` or `{id, error}` | Answer to a request that carried an `id`. |
| `openBrowserPanel(name)` | Panel name | A shell shortcut asked for a panel. |
| `focusAddress()` | — | Ctrl+L. |

### Page dialogs

`tab.dialog`, when set, is `{id, kind, ...}`. For `alert`, `confirm` and `prompt` it is `{id, kind, message, value}`:

- `message`: text from the page. Show it as page content, never as browser text. Show the origin from `tab.url`
  next to it.
- `value`: the prompt's default text (`prompt` only).

For `menu` (a context menu) it is `{id, kind, x, y, items}`. `x` and `y` are the pointer's position in the
window, and each item is `{label, enabled}` or `{separator: true}`. Draw it there with a surface anchored `at` that
point. A menu is not modal: a press on the page sends `dismiss`, and switching tabs closes it.

For `select` (a `<select>` popup) it is `{id, kind, x, y, top, width, multiple, selected, items}`. `x`, `y` is the
element's bottom-left corner and `top` its top edge, so the popup can open above the element when there is no room
below; `width` is the element's width. `selected` lists option ids. Each item is `{id, label, enabled, grouped}` or
an option group heading `{group}`. Answer with `selected`; a dismissal keeps the page's selection. Like a menu, it is
not modal.

For `color` (an `<input type=color>` picker) it is `{id, kind, x, y, top, width, color}`, placed like a select, with
`color` as `#rrggbb` or null. Answer with `color` as `#rrggbb`; anything else keeps the page's colour. It is not modal.

For `login` (HTTP authentication) it is `{id, kind, origin, proxy, secure}`: the origin asking, whether it is a
proxy, and whether the connection is encrypted. Answer with `username` and `password`; Cancel fails the request.

For `passkey` (creating or using a passkey, or setting up the passkey vault) it is `{id, kind, stage, origin, rpId,
userName, accounts, strength, minStrength, message}`. Unlike the others it changes while it is open, so redraw it on
every `updateChrome`. `stage` is one of:

- `unavailable`: the profile cannot keep passkeys (`message` may say why). Offer Cancel.
- `setup` / `unlock`: ask for the vault passphrase (twice for setup). While typing in setup, send
  `{action: "strength", passphrase}`; `strength` (0–4) comes back, and setup needs at least `minStrength`. Then send
  `{action: "unlock", passphrase, confirmation}`.
- `working`: the vault is opening.
- `ready`: setup finished from settings. Send `{action: "done"}`.
- `create`: ask to save a passkey for `userName`. Send `{action: "create"}`.
- `choose`: pick one of `accounts` (`{index, name}`). Send `{action: "sign", account: index}`.
- `none`: no passkey matches this site.

Any other action, such as `{action: "cancel"}`, refuses the request. The site's time limit also ends the prompt.
Passphrases reach the shell as ordinary strings.

For `permission` it is `{id, kind, origin, feature}`, where `feature` is worded to follow "wants to" (for example
`know your location`) and `origin` may be `"null"` for an opaque origin. Answer with `accept` (Allow) or not (Block).
It neither holds the page nor takes the keyboard, a press on the page leaves it open, and it waits with its tab
until answered.

For `device` (choosing a Bluetooth device) it is `{id, kind, devices}`, each device `{name, address}`. Answer with
`accept` and `index`, the chosen device's place in `devices`; anything else cancels.

An alert, confirm, prompt, login, passkey prompt or device chooser belongs to its tab. The shell holds pointer input to that tab's page until the dialog is answered, and
keeps the interface focused while that tab is active. Other tabs and shell shortcuts keep working. Answer with
`dialogResponse`. If the tab closes first, the page gets its default answer.

## Interface → shell

| `op` | Parameters | Effect |
|---|---|---|
| `ready` | — | The interface is loaded and can receive messages. |
| `surface` | `{anchor: "left" \| "center" \| "at", x, y, width, height: number \| "full", reserve}` | The rectangle the interface draws in, at the top of the window, or with `anchor: "at"` at `x`, `y` (moved back inside the window near an edge). Opaque. `reserve` lays the page out beside it. Width 0 draws nothing. |
| `capture` / `release` | — | Start or stop receiving `pointer` events while dragging outside the surface. |
| `focusChrome` / `focusPage` | — | Move keyboard focus to the interface or back to the page. |
| `navigate` | `{url}` | Load in the active tab. |
| `openTab` | `{url}` | Open a tab. |
| `newTab`, `back`, `forward`, `reload` | `{tab}` optional | Tab commands. |
| `reopenTab`, `restoreTabs` | — | Reopen the last closed tab, or restore the previous session. |
| `fullscreen` | — | Toggle browser fullscreen. |
| `bookmark` | — | Toggle a bookmark for the active tab. |
| `drawer` | `{width, pinned}` | Remember the drawer's width and whether it stays open. |
| `lines`, `board` | `{data}` | Opaque layout state the shell keeps with the session. |
| `download` | `{url}` | Download to the user's downloads folder. |
| `savePage` | — | Save the active page as HTML. |
| `find` | `{text, backward}` | Find in the active page. |
| `dialogResponse` | `{id, accept, value, index, selected}`, or `{id, action, ...}` for a passkey prompt | Answer a page dialog. `accept: false` is Cancel (an alert treats it as OK). `value` is the prompt's text. `index` is the chosen menu item, counting separators. `selected` is the chosen option ids of a select; the shell ignores disabled or unknown ids. `username` and `password` answer a login, `color` a colour picker. |
| `profile.*` | `{id, ...}` | Saved passwords, cards and addresses; see below. |
| `queryDOM`, `mutateDOM`, `evaluateScript` | `{id, target, ...}` | Scripting access to a tab, answered through `finishChromeRequest`. |

## Saved passwords, cards and addresses

When `updateBrowser`'s `profileData` is true, the shell keeps an encrypted store of saved logins, cards and addresses
(Firefox's own stores; see `docs/armature/profile-data.md`). Every request carries an `id` and is answered through
`finishChromeRequest` with `result` or `error`; an `error` is a sentence that can be shown to the user. `entry` names
a saved item by the `id` its list gave.

| `op` | Parameters | Result |
|---|---|---|
| `profile.logins.list` | — | `[{id, origin, formActionOrigin, httpRealm, username, timeCreated, timeLastUsed, timePasswordChanged, timesUsed}]`, sorted by site |
| `profile.logins.add` | `{login: {origin, username, password, formActionOrigin?, httpRealm?, usernameField?, passwordField?}}` | The new item's id |
| `profile.logins.update` | `{entry, login}` | — An empty `password` keeps the saved one. |
| `profile.logins.delete` | `{entry}` | — |
| `profile.logins.reveal` | `{entry}` | The password |
| `profile.cards.list` | — | `[{id, name, lastFour, expMonth, expYear, cardType}]` |
| `profile.cards.add` | `{card: {name, number, expMonth, expYear}}` | The new item's id |
| `profile.cards.update` | `{entry, card}` | — An empty `number` keeps the saved one. |
| `profile.cards.delete` | `{entry}` | — |
| `profile.cards.reveal` | `{entry}` | The card number |
| `profile.addresses.list` | — | `[{id, name, organization, streetAddress, addressLevel3, addressLevel2, addressLevel1, postalCode, country, tel, email}]` (the `autocomplete` tokens the fields fill) |
| `profile.addresses.add` | `{address: {...the same fields}}` | The new item's id |
| `profile.addresses.update` | `{entry, address}` | — |
| `profile.addresses.delete` | `{entry}` | — |

- List results never carry a password or a card number. Only `reveal` gives one, and only after the system has
  confirmed it is the user (polkit action `org.armature.Browser.reveal-secret`, which asks for the login password and
  then trusts the session for a few minutes). Allow a long timeout for `reveal`, as the user is typing a password.
- No card security code is stored or accepted.
- A website is saved as its origin (`https://example.com`). A login with neither `formActionOrigin` nor `httpRealm`
  belongs to its site's forms.
