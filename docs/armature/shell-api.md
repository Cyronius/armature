# Shell API

The browser interface (`ports/servoshell/desktop/chrome.html`, or any other frontend that replaces it) is an
ordinary web page in a privileged WebView. It uses only web technologies. Everything it needs from outside the web
platform comes from servoshell through the messages below. Keep this file in step with
`ports/servoshell/desktop/chrome.rs` when adding to the API.

## Desktop accessibility

The desktop uses a single platform adapter per window. With
`accessibility_enabled` and a platform request, the adapter attaches the visible
chrome and active page in window coordinates. The frontend supplies semantic
HTML, labels and real DOM focus. It receives no access to page accessibility
data. The shell routes a platform click to its owning WebView. It does not
supply a trusted input gesture. A hidden tab detaches until it becomes active
and sends a new tree. Headless launches retain their explicit preference.

## Transport

- **Interface → shell:** `console.log("armature-chrome:" + JSON.stringify({op, ...params}))`. The shell reads these
  from the chrome WebView's console only. Requests that expect an answer carry an `id`; the answer arrives through
  `finishChromeRequest`.
- **Shell → interface:** the shell calls functions the page defines on `window`, each with one JSON argument.

The chrome WebView is hidden from devtools and WebDriver.

## Shell → interface

| Function | Argument | When |
|---|---|---|
| `reportValidation(detail)` | `{message, field, zoom}` or null. The optional field rectangle is `[left, top, width, height]` in viewport CSS pixels. Multiply by page zoom and add the content origin. | The active page reports an unhandled form error. Show the untrusted message as plain text inside the page area without taking focus. A missing rectangle (including a subframe) calls for an unanchored notice. Null dismisses it on input, resize or focus loss. Also clear it on navigation or tab change. |
| `updateChrome(tabs)` | Array of tabs, in window order: `{id, active, url, title, loading, back, forward, opener, icon, dialog}` | A tab changed. `icon` is a data URL or null. `dialog` is the tab's oldest open page dialog or null (see below). |
| `updateBrowser(state)` | `{window: [width, height], drawer, board, lines, settings, systemTheme, bookmarks, history, downloads, closed, canReopen, canReopenWindow, canRestore, networkError, profileData, ...}` | Browser-wide state changed. `settings` is what the `settings` op last stored, or null. `systemTheme` is `"light"` or `"dark"`, and the state is sent again when the system changes it. `profileData` says whether this run keeps saved passwords, cards and addresses (see below). |
| `chromeEvent(event)` | `{type}`: `summon` (lone Alt, or F10 or Alt+F in Classic), `dismissHint` (Escape, also clears a Classic tab selection), `closeSelected` (Ctrl+W for tabs selected in the strip), `stopped` (Escape cancels a pending navigation), `dismiss` (press on the page), `focusContent` (F6 from the chrome), `corner` / `cornerLeave` (pointer at the top-left corner), `pointer` / `pointerUp` with `x`, `y` while the interface holds the pointer capture | Input the shell saw outside the interface. |
| `finishChromeRequest(reply)` | `{id, result}` or `{id, error}` | Answer to a request that carried an `id`. |
| `updateStatus(text)` | A string or null | The active view's status changed. Display hovered link destinations as text. Null clears the preview. |
| `openBrowserPanel(name)` | `revealActiveTab` | Bring the selected Classic tab into view when its numbered shortcut is repeated, preserving page focus. |
| `openBrowserPanel(name)` | `enterForward` / `enterBackward` or `leaveForward` / `leaveBackward` | Classic reached a sequential focus boundary through Tab or Shift+Tab. Enter targets the active tab or end of the toolbar. Leave requests sequential entry back into the document via `focusPage`. A page handling Tab itself suppresses the transition. |
| `openBrowserPanel(name)` | `closeWindow` (Ctrl+Shift+W), `find` (Ctrl+F), `findNext` (F3, Ctrl+G), `findPrevious` (Shift+F3, Ctrl+Shift+G), `switcher` (Ctrl+Shift+A), `bookmarks` (Ctrl+B), `history` (Ctrl+H) or `bookmarksBar` (Ctrl+Shift+B) | A shell shortcut asked for a panel, or to show or hide the bookmarks toolbar. The last three are sent only when the page did not use the key itself. |
| `focusNewTab()` | — | Focus a new address field. Preserve typing if already editing it. |
| `focusAddress()` | — | Ctrl+L or F6 from the page. |
| `restoreTabPlacements(entries)` | Array of `{old, id, placement}` | Before the next tab list, associate each restored tab ID with its old ID and the opaque placement supplied at close. A null placement identifies a single-tab close. The frontend can recover the old opener and group by ID. Translate parent IDs through the same array. |

A tab in `updateChrome` may report `pending`, a provisional destination for display while
a navigation is waiting for a response. HTTP(S) destinations omit credentials. Other
destinations expose just a scheme. Always use the committed `url` for identity, history,
permissions and bookmarks. `loading` includes this pending phase. During Find, a successful
selection sets the starting point for sequential keyboard navigation.

The active view's `networkError` in `updateBrowser` means the engine substituted a local error
document after a failed request. Show the original address for correction. Omit the lock and
certificate details even for an HTTPS URL. The flag follows the active document during history traversal.
The active view's `zoom` in `updateBrowser` is a rounded percentage, or null without an active view.
For recovery, `updateBrowser` reports `reopenCount` (the number of recoverable tabs in the latest
action) and `reopenBatch` (an opaque string for the latest single or bulk close).
Restoring clears the token even when older actions remain available via
`canReopen`. Use the token for a temporary Undo button. For a single
recoverable tab, `reopenTitle` is its page title, capped at 128 characters, or null if
missing or identical to its address. Treat it as untrusted text. The `closed` list
contains up to 20 individual HTTP(S) URLs. The undo stack is per window and keeps whole actions
up to 20 tabs, retaining the newest action even if it exceeds 20 tabs. Private windows skip
recovery. Single and bulk recovery retain tab position, zoom and available HTTP(S) back and forward URLs.
Local files can be reopened from this in-memory stack. Their paths stay out of `closed` and
the saved session. In regular windows reopening a tab and reloading it in Classic can recover scroll position
and eligible edits in matching fields. A prefilled text or search input needs
a label, ID, name or aria-label. For single-line controls compare defaults after
removing line breaks. For textareas normalize line endings and exclude the default text
from the wrapping label used for identity. Recovery requires
the original default and an untouched live value. Explicit deletion counts as an edit. The original and
edited text share a 16,384 code unit budget with serialized radio group identities. Checkboxes
must still have the same value and default checked state. An unidentified
checkbox in a table row or list item may match using its position and unique
row text when it is the sole control. Pages with more than 256 controls
skip that fallback. The word “pass” in a longer checkbox caption such as
“Driver has loading pass” can describe a document. Credential terms still
exclude the control. Free-text fields retain the stricter filter.

Recovery treats named radio buttons with the same form owner as one choice.
All options must qualify, have distinct identities and retain their original
order, values, labels and defaults. A group with more than one default,
more than 32 options or a newly selected option is skipped. Pages with more
than 256 inputs and textareas skip radio recovery. Only a selection that
differs from the default is saved. If the active editor qualifies, the snapshot
includes its selection. Restore focus only in a visible document with no other active control.
The snapshot lasts at most ten minutes in
memory, requires the exact page URL and excludes credential URLs, password forms,
sensitive fields and non-default autocomplete policies. It never
submits a form or dispatches input events. The same rules apply to a regular
window restored with `reopenWindow`, including one closed via its last tab.
Each recoverable tab has its own zoom and recovery state in history order,
even when several tabs have identical addresses. Field data is separate
from the serialized session and unavailable to shell frontends. Changing
content and script-managed forms can still lose work.

During close recovery and Classic reload, `WebView::capture_followed_links`
returns an opaque, single-use handle for the current page. After load,
`restore_followed_links` consumes it. The same ten-minute and exact-URL
limits apply. The document checks the anchor's position, ID and resolved
destination before restoring its color. The scan skips shadow trees and
credential URLs, stops at 65,536 nodes and retains up to 128 marks with
a combined 16 KiB of IDs and destinations. If the snapshot is unavailable,
restoration skips it without blocking. These handles stay out of saved
sessions and frontend messages. They provide no browsing history lookup.

For Classic, a pending top-level navigation can also capture the outgoing document.
The shell holds at most one such preceding entry per open tab. On close it attaches
that snapshot only if the URL and index match the immediately preceding history
entry. After an explicit undo, Back to that entry can restore eligible fields,
even when the closed page was a load error. The same ten-minute limit and field
rules apply. The data stays out of the chrome messages, saved session and profile.
The capture is asynchronous. It can miss a document that has already gone away.

### Page dialogs

`tab.dialog`, when set, is `{id, kind, ...}`. For `alert`, `confirm` and `prompt` it is `{id, kind, message, value}`:

- `message`: text from the page. Show it as page content, never as browser text. Show the origin from `tab.url`
  next to it.
- `value`: the prompt's default text (`prompt` only).

For `menu` (a context menu) it is `{id, kind, x, y, items}`. `x` and `y` are the pointer's position in the
window, and each item is `{label, enabled}` or `{separator: true}`. Draw it there with a surface anchored `at` that
point. An editable text control includes Undo and Redo with current availability.
Always reply using the original item index, including separators. The engine
rechecks history and editability at activation. A menu is not modal: a press on the page sends `dismiss`, and switching tabs closes it.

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
| `surface` | `{anchor: "left" \| "center" \| "at", x, y, width, height: number \| "full", reserve, regions, inset}` | The rectangle the interface draws in, at the top of the window, or with `anchor: "at"` at `x`, `y` (moved back inside the window near an edge). Opaque. `reserve` lays the page out beside it. Width 0 draws nothing. `regions` and `inset` are optional; see below. |
| `capture` / `release` | — | Start or stop receiving `pointer` events while dragging outside the surface. |
| `focusChrome` / `focusPage` | Optional `{forward}` for `focusPage` | Move focus to the interface or resume the page at its current control. For sequential entry use `forward: true` for the first control or `false` for the last. An empty document gets viewport focus. |
| `tabSelection` | `{tab}` | Publish the active tab ID anchoring a multiple selection. Clear it with null. Ctrl+W on that same active tab sends `closeSelected` so the frontend can supply the current IDs and placements in one `closeTabs` request. |
| `navigate` | `{url}` | Load in the active tab. A newer address supersedes a pending top-level load. |
| `openTab` | `{url}` | Open a tab. |
| `newTab`, `back`, `forward` | — | Open a new tab or navigate the active tab's history. |
| `reload` | `{tab}` optional | Reload the named tab without selecting it. Omit the ID to reload the active tab. A stale ID is ignored. |
| `closeWindow` | `{count}` | Close this window only when its current tab count matches. Classic asks for confirmation with multiple tabs. |
| `closeTabs` | `{tabs}` | Map tab IDs to opaque placement data. Close the matching tabs as one action. Stale IDs are ignored. When the active tab closes and the published strip order is current, select the next surviving visible tab to the right, then try the left. If all tabs close, open a new tab to keep the window available. |
| `reopenWindow` | none | Restore the most recently closed regular window when `canReopenWindow` is true. Up to ten in-memory entries include tab histories, selection, zoom and eligible per-tab recovery data as described above. Excludes private windows. |
| `reopenTab` | `{batch}` optional | Reopen the last close action. Supply the `reopenBatch` token to limit Undo to that specific action. A stale token does nothing. A regular window can restore eligible text and the reading position in the same URL for ten minutes. Content state stays out of the chrome messages and disk session. |
| `restoreTabs` | — | Restore the previous session. |
| `fullscreen` | — | Toggle browser fullscreen. |
| `pageScheme` | `{scheme: "light" \| "dark" \| "system"}` | The colour scheme pages see as `prefers-color-scheme`. `"system"` (or any other value) goes back to the system's. |
| `otherTabs` | `{id}` | Reply with an array of `{id, window, title, url}` for tabs in other regular windows. Window numbers label this snapshot only. Private windows always receive an empty list. |
| `switchWindowTab` | `{tab, id?}` | Activate an ID from `otherTabs` and request foreground focus. A regular window supplying a request ID receives a boolean indicating that the tab still existed and was selected. Window activation is asynchronous and subject to desktop policy. Private windows cannot use this operation. |
| `windowHasFocus` | `{id}` | Reply with the originating window's native keyboard focus state. Classic checks after a tab switch so it can explain a declined activation. |
| `resetZoom`, `zoomIn`, `zoomOut` | — | Reset the active page to 100% or change its zoom by ten percentage points. |
| `stopNavigation` | `{tab}` | Cancel the provisional top-level navigation for the active tab. Committed documents and iframe loads remain intact. The engine checks the pending pipeline ID before cancellation. |
| `tabOrder` | `{count, visible}` | Publish all-tab count and an ordered list of visible tab IDs for numbered shortcuts and cycling. Repeated or unknown IDs invalidate the snapshot. After creation or closing, the shell uses creation order until the next valid snapshot. |
| `tabHistory` | `{id, tab, direction}` | Request up to 15 nearest history steps toward `back` or `forward` in the active tab. Returns an array of `{index, current, url}` in nearest-first order. Omits internal pages and strips web credentials. |
| `traverseTab` | `{tab, index, current, url}` | Jump to a previously listed history entry. The tab, current index and sanitized destination must still match. |
| `renameBookmark` | `{url, title}` | Rename the existing bookmark with this URL in a regular window, including entries selected from the sidebar or toolbar. Blank titles are ignored. Saves up to 512 characters. |
| `copyBookmarkAddress` | `{url}` | Return true if a regular window sent this saved URL to the active view's clipboard delegate. Return false for private windows, missing or invalid entries and unavailable views. The result does not confirm an OS clipboard read. |
| `restoreBookmark` | `{url}` | Undo the last `removeSavedBookmark` in this regular window. The URL must match the in-memory entry, be absent from the profile and have been removed less than a minute ago. Restore its title and position. The frontend offers Undo for 12 seconds. |
| `removeSavedBookmark` | `{url}` | Remove the specified existing bookmark in a regular window, even if a different page is active. |
| `bookmark` | `{add}` or `{remove}` optional | Toggle a bookmark for the active tab. With `add` set to the displayed URL, only add the bookmark if the URL is still active and unsaved. With `remove` set to the confirmed URL, only remove an existing bookmark if that URL is still active. For Escape during an initial save, pass `cancel: true` with `remove` to require an exact match with that window’s latest newly inserted entry. Private windows may not change bookmarks. It applies to `http`, `https` and `file` pages; `updateBrowser`'s `canBookmark` says whether the active tab is one, and `bookmarked` whether it is already bookmarked. |
| `drawer` | `{width, pinned}` | Remember the drawer's width and whether it stays open. |
| `lines`, `board` | `{data}` | Opaque layout state the shell keeps with the session. Classic can include a zero-based `slot` in each tab placement in `lines` to preserve display order through close and restore. Older sessions without it use the original tab order. |
| `settings` | `{data}` | Opaque settings the shell keeps with the profile and hands back as `settings` in `updateBrowser`. A value over 64 KB of JSON is ignored. |
| `download` | `{url}` | Download to the user's downloads folder. |
| `savePage` | — | Save the active page as HTML. |
| `find` | `{text, backward, tab?, restart?, resume?, advance?, matchCase?, wholeWords?, finish?, inspect?}` | Find in the active page. Optional tab ID guards against a late request after a switch. On restart, `resume` can specify a one-based match number for the same query after correcting a typo. Optional booleans `matchCase` and `wholeWords` refine a literal match in each text node and in visible, enabled text, search, telephone and URL fields or textareas. The search excludes passwords. Both default to false. Whole words use Unicode letters, combining marks, numbers and connector punctuation as word characters. A new search starts at the visible selection or the top of the viewport and wraps to the first match if needed. When `advance` accompanies restart, move one match in the requested direction before selecting. An empty restart clears the document selection. Set `finish` on the final query when closing before an incremental search has fired. This requests the same focus handoff as `finishFind` after a match. Set `inspect` to count without selecting, focusing or scrolling. An existing, exact browser Find selection regains its active highlight. This returns `[index, count]` with index zero if there is no exact current match. Ordinary Find returns `[index, count, wrapped]` with a one-based index, or two zeros on a miss. |
| `finishFind` | `{tab}` | On dismissal, return a document match to ordinary selection colors. Give keyboard focus to a link containing the most recent browser-selected match if that selection is unchanged and the tab is still active. This does not follow the link. |
| `dialogResponse` | `{id, accept, value, index, selected}`, or `{id, action, ...}` for a passkey prompt | Answer a page dialog. `accept: false` is Cancel (an alert treats it as OK). `value` is the prompt's text. `index` is the chosen menu item, counting separators. `selected` is the chosen option ids of a select; the shell ignores disabled or unknown ids. `username` and `password` answer a login, `color` a colour picker. |
| `profile.*` | `{id, ...}` | Saved passwords, cards and addresses; see below. |
| `queryDOM`, `mutateDOM`, `evaluateScript` | `{id, target, ...}` | Scripting access to a tab, answered through `finishChromeRequest`. |

### Surface regions and insets

A standing layout, such as a toolbar across the top with a sidebar below it and popups over the page, is not one
rectangle. For it, ask for a surface the size of the window and say which parts of it are drawn:

```js
{op: "surface", anchor: "left", width: windowWidth, height: "full",
 regions: [{x: 0, y: 0, width: windowWidth, height: 40}, {x: 0, y: 40, width: 240, height: windowHeight - 40}],
 inset: {top: 40, left: 240}}
```

- `regions`: up to 8 rectangles `{x, y, width, height}` in CSS pixels from the surface's top-left corner, clipped to
  the surface. Add `passThrough: true` to draw a region without intercepting pointer input, for
  example a link destination along the bottom edge. Interactive regions still take priority where
  they overlap. The page shows and receives the pointer outside the regions. The
  interface is still laid out at the surface's full size, so a region shows what the document has at that place.
  Without `regions`, or with an empty list, the whole surface is drawn.
- `inset`: `{top, left}` in CSS pixels, each 0 when left out. The page is laid out in the window without that much
  of its top and left. `reserve: true` is a left inset of the surface's width. Insets do not depend on the regions:
  cover the inset space with regions, and add regions for popups that lie over the page.

Positions the shell gives the interface (`x`, `y`, `top` of a page dialog, `pointer` events) are in window
coordinates whatever the insets are.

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
