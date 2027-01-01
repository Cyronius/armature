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

`updateChrome` and `updateBrowser` carry the whole state. The shell sends the next one only when the last call has
returned, and leaves out the states in between.

| Function | Argument | When |
|---|---|---|
| `updateChrome(tabs)` | Array of tabs, in window order: `{id, active, url, title, loading, waiting, pending, failed, checked, zoom, bound, back, forward, opener, beside, was, asleep, unsent, loads, icon, dialog}` | A tab changed. `loading` is true from the moment an address is asked for, and `pending` is that address until its page arrives. An address that a page asked for is not in `pending`, so that it cannot stand over that page. `failed` says that the tab shows an error page in place of `url`; `checked` that the shell knows. `zoom` is in percent. `bound` is where a tab that a page opened is going, as a name for the tab only. `beside` is the tab that was in front when Ctrl+T opened this one. `was` is the id a reopened tab had before it was closed. `group` is `{name, colour}`, the group that a reopened tab had, or null. `asleep` says that a restored tab has not loaded its page yet: it does when it is selected, or at a reload after its first load was stopped, and until then its `title` and `icon` are the last ones known. `unsent` is the address of a new tab whose first page was stopped, which goes back to the address field once. `loads` counts the documents of the tab: an address that changes without a new count was changed by the page itself. `icon` is a data URL or null. `dialog` is the tab's oldest open page dialog or null (see below). |
| `updateBrowser(state)` | `{window: [width, height], drawer, board, lines, settings, systemTheme, bookmarks, history, downloads, closed, canReopen, canReopenWindow, reopensWindow, canRestore, profileData, ...}` | Browser-wide state changed. `settings` is what the `settings` op last stored, or null. `history` is `{change, count, pages, sites}`: a number that goes up at each change, the number of pages, the newest 40 as `{url, title, time, ofSite}` (`ofSite` counts the pages of the same site), and the sites that were visited most as `{url, ofSite}`. `closed` lists the closed tabs as `{url, title}`. `reopensWindow` says that `reopenTab` brings back a window next. An address of a tab is cut after 65,536 characters. `localAccess` lists the sites that always reach local servers as `{origin, place}`, where `place` is `computer` or `network`. The setting `historyRange` (`week`, `month`, `quarter` or `year`) says how long a page stays after its last visit. `pageProcesses` says whether this run keeps pages in their own processes, or is null where that is not offered. The setting of the same name changes it at the next start. `systemTheme` is `"light"` or `"dark"`, and the state is sent again when the system changes it. `profileData` says whether this run keeps saved passwords, cards and addresses (see below). `origin` and `scheme` describe the active page and are null for anything but `http` and `https`. `distrusted` says that the engine refused this site's certificate and the user went on, so its identity is not confirmed. `version` is the shell's version. `privacy` marks a privacy window. `unclean` says that the last run ended early, and `previous` is `{windows, tabs}`, what `restoreTabs` would open. `downloads` lists the transfers of all windows, oldest first. A privacy window has its own list: `{name, url, status, active, path, bytes, finished}`, where `path` is set once the file is saved and `finished` is in milliseconds. `here` marks a transfer that this window started. `old` marks a transfer of an earlier run, which has no `finished`. `profileProblem` names a fault of the saved profile, or is empty; `unsaved` means that the last save failed. |
| `updateHistory(found)` | `{place, text, most, change, count, pages}` | Answer to `findHistory`. `count` says how many pages match, and `pages` holds the newest of them, as in `history` of `updateBrowser`. |
| `chromeEvent(event)` | `{type}`: `summon` (lone Alt), `dismiss` (press on the page), `corner` / `cornerLeave` (pointer at the top-left corner), `pointer` / `pointerUp` with `x`, `y` while the interface holds the pointer capture; `fieldMenu` with `{id, items}` for a right-click in one of the interface's own text fields | Input the shell saw outside the interface. The items of a field menu are `{label, enabled, index}`; answer with `dialogResponse` and keep the field focused, as the action applies to it. |
| `updateIcons(icons)` | `{url: icon}` | Answer to `siteIcons`. An icon is a `data:` URL or `null`. |
| `finishChromeRequest(reply)` | `{id, result}` or `{id, error}` | Answer to a request that carried an `id`. |
| `openBrowserPanel(name)` | `find` (Ctrl+F), `switcher` (Ctrl+Shift+A), `bookmarks` (Ctrl+B), `history` (Ctrl+H), `downloads` (Ctrl+J), `bookmark` (Ctrl+D) or `bookmarksBar` (Ctrl+Shift+B) | A shell shortcut asked for a panel, to bookmark the page, or to show or hide the bookmarks toolbar. All but the first two are sent only when the page did not use the key itself. |
| `openBrowserPanel(name)` | `tab1`–`tab8` and `tabLast` (Ctrl+1–9), `tabNext` and `tabPrevious` (Ctrl+Tab, Ctrl+Page Down and their opposites) | Switch tabs in the order the interface draws them. |
| `openBrowserPanel(name)` | `moveTabForward`, `moveTabBack` (Ctrl+Shift+Page Down and Page Up) | Move the tab in front one place, inside its group. |
| `openBrowserPanel(name)` | `pageFills`, `pageLeaves` | A page starts or stops to fill the screen. Only a `surface` with `fullscreen: true` is drawn until it leaves. |
| `openBrowserPanel(name)` | `findNext` (F3, Ctrl+G) and `findPrevious` (with Shift) | Repeat the last search in the page, also while the bar is closed. Sent only when the page did not use the key itself. |
| `openBrowserPanel(name)` | `filesStopped` | A page tried to save more than ten files after one press, or more than one file without a press. The rest is dropped. |
| `openBrowserPanel(name)` | `tabsStopped` | A page tried to open many tabs after one press. |
| `openBrowserPanel(name)` | `otherApp:` and an address | A pressed link needs another app, and Armature does not open that kind of link or the system has no app for it. |
| `openBrowserPanel(name)` | `fileRefused:` and a file name | The system could not open a finished download or its folder. |
| `openBrowserPanel(name)` | `privacyReopen` | Ctrl+Shift+T in a privacy window, which keeps no closed tabs. |
| `openBrowserPanel(name)` | `nothingClosed` | Ctrl+Shift+T, and no closed tab or window is left to open again. |
| `openBrowserPanel(name)` | `enter` and `leave` (F6), `downloadStarted` | Take the keyboard, or give it up; and show that a file the page linked to is being downloaded. |
| `focusAddress(since)` | The time of the key press, in milliseconds since 1970 | Ctrl+L, and a new tab. Letters that were typed since that time belong in the field. |

### Page dialogs

`tab.dialog`, when set, is `{id, kind, ...}`. For `alert`, `confirm` and `prompt` it is `{id, kind, message, value, origin}`:

- `message`: text from the page. Show it as page content, never as browser text. Show `origin` next to
  it.
- `origin`: the origin of the document that asked, `"null"` when it is opaque. A frame can ask, so compare it with
  the origin of `tab.url` and name both when they differ.
- `value`: the prompt's default text (`prompt` only).

For `menu` (a context menu) it is `{id, kind, x, y, items}`. `x` and `y` are the pointer's position in the
window, and each item is `{label, enabled, index, needs}` or `{separator: true}`. Answer with the item's `index`. `needs`, when
set, is the tab field (`back` or `forward`) that must be true for the item to be of use. An item with `download`
instead of `index` is a file to pass to the `download` op; dismiss the menu then. Draw it there with a surface anchored `at` that
point. A menu is not modal: a press on the page sends `dismiss`, and switching tabs closes it. A press on the interface does
not reach the page, so dismiss it there yourself.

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

For `permission` it is `{id, kind, origin, feature, target, always}`, where `feature` is worded to follow "wants to" (for example
`know your location`) and `origin` may be `"null"` for an opaque origin. Answer with `accept` (Allow) or not (Block).
`target` is the host and port when a site wants to reach a server on this computer or in its network, and null
otherwise. The answer then holds until the page of the tab leaves. If `always` is true, the answer can also carry
`always: true`, and the site is not asked about again (see `removeLocalAccess`).
It neither holds the page nor takes the keyboard, a press on the page leaves it open, and it waits with its tab
until answered.

For `device` (choosing a Bluetooth device) it is `{id, kind, devices}`, each device `{name, address}`. Answer with
`accept` and `index`, the chosen device's place in `devices`; anything else cancels.

For `app` (a pressed link for another app, such as a mail or telephone link) it is `{id, kind, app, address}`: the kind
of app (`mail`, `phone` or `meeting`) and the link. Answer with `accept` to give the link to the app the system has for
it. The address is text from the page. Do not accept a press that comes at once after the dialog appears.

For `silent` it is `{id, kind}`: the page has not answered for 8 seconds. Answer with `accept` to stop the page, or without
it to wait. The dialog goes by itself when the page answers.

For `resend` it is `{id, kind}`: the user reloads a page that is the direct answer to a sent form. Answer with `accept` to
send the form again, or without it to leave the page as it is. A form that is sent twice can repeat an order, so do not accept
a press that comes at once after the dialog appears. An embedder gets the same question as
`WebViewDelegate::request_form_resend`, and by default the page loads without the form.

An alert, confirm, prompt, login, passkey prompt, device chooser or app question belongs to its tab. The shell holds pointer input to that tab's page until the dialog is answered, and
keeps the interface focused while that tab is active. Other tabs and shell shortcuts keep working. Answer with
`dialogResponse`. If the tab closes first, the page gets its default answer.

## Interface → shell

| `op` | Parameters | Effect |
|---|---|---|
| `ready` | — | The interface is loaded and can receive messages. |
| `surface` | `{anchor: "left" \| "center" \| "at", x, y, width, height: number \| "full", reserve, regions, inset}` | The rectangle the interface draws in, at the top of the window, or with `anchor: "at"` at `x`, `y` (moved back inside the window near an edge). Opaque. `reserve` lays the page out beside it. Width 0 draws nothing. `regions` and `inset` are optional; see below. |
| `surfaceResized` | `{width, height}` | The size of the document in CSS pixels, sent after each `resize` event. Something new on the surface shows with the first frame after it. |
| `shows` | `{tab}` | The interface shows this tab as the one in front. The shell keeps the last page in view until the first frame after it, at most for a second, so that a page never stands under the address of another. Send it again after 80 ms, in case no frame came. |
| `titleBar` | `{left, right, height, button, covers}` | Where the interface draws the title bar, when `ownTitle` is true; see below. |
| `window` | `{action: "minimize" \| "maximize" \| "close"}` | Do what the button of a title bar does. `maximize` also restores the window and leaves browser fullscreen. Windows only. |
| `capture` / `release` | — | Start or stop receiving `pointer` events while dragging outside the surface. |
| `focusChrome` / `focusPage` | — | Move keyboard focus to the interface or back to the page. |
| `fieldMenu` | — | Open the edit menu of the interface's own text field that has the keyboard, as a right click on it does. The shell answers with the `fieldMenu` event. |
| `navigate` | `{url, search, tab}` | Load in the tab `tab`, or without it in the active tab. With `search`, the text goes to the shell's own search engine, whatever it looks like; without it, the shell decides what the text is. `armature:preferences` is the name that people see for the built-in page `servo:preferences`; the shell reads both, and `updateChrome` keeps `servo:`. |
| `openTab` | `{url, search, behind}` | The same in a new tab. With `behind: true` the tab opens behind the page in front. |
| `newTab`, `back`, `forward` | — | Commands for the active tab. |
| `stop` | — | Keep the active tab on its page while another one is on its way (`waiting`), and end the load of the page it shows. A tab whose first page was stopped reports `servo:newtab`. |
| `selectTab` | `{tab}` | Show a tab and give its page the keyboard. |
| `closeTab` | `{tab, batch}` | Close a tab. Tabs closed with the same `batch`, an optional number, come back together with `reopenTab`, also after a restart. |
| `newWindow` | — | Open a window. |
| `newPrivacyWindow` | — | Open a privacy window. |
| `reload` | `{tab}` optional | Reload a tab, or the active one. |
| `moveTab` | `{tab, before}` | Put a tab in front of another in the window's order, or last when `before` is null. |
| `reopenTab`, `restoreTabs` | — | Reopen the last closed tab, or the last tabs closed together, with their history and in their old places, or restore the previous session. Without such a tab, `reopenTab` opens the window that closed last in this run. |
| `closeAnyway`, `keepOpen` | — | The answer to `openBrowserPanel("closing")`, which asks before a close that stops a download. |
| `fullscreen` | — | Toggle browser fullscreen. |
| `zoom` | `{step}` | Zoom the active page in (`1`) or out (`-1`) by a tenth, or back to its actual size (`0`). The zoom belongs to the site: its other tabs follow, and the profile keeps it. |
| `pageScheme` | `{scheme: "light" \| "dark" \| "system"}` | The colour scheme pages see as `prefers-color-scheme`. `"system"` (or any other value) goes back to the system's. |
| `bookmark` | — | Toggle a bookmark for the active tab. It applies to `http`, `https` and `file` pages; `updateBrowser`'s `canBookmark` says whether the active tab is one (never in a privacy window), and `bookmarked` whether it is already bookmarked. |
| `renameBookmark`, `removeBookmark` | `{url, title}`, `{url}` | Change or remove a bookmark. |
| `restoreBookmark` | `{url, title, at}` | Put a removed bookmark back at its place in the list. |
| `removeLocalAccess` | `{origin}` | Take back the permission of a site to reach this computer and its network. |
| `removeHistory` | `{url, site}` | Forget one page, or with `site: true` every page of its site. |
| `findHistory` | `{place, text, most}` | Ask for the newest `most` pages (5,000 at the most) that hold every word of `text` in the title or the address. An empty `text` finds all. The answer is `updateHistory`, and it names the same `place`. |
| `siteIcons` | `{urls}` | Ask for the saved icons of these pages, which `updateIcons` brings. Not in a privacy window. |
| `clearSiteData` | `{id}` | Delete the cookies, HTTP logins, cache, web storage, databases and service workers of every site, except in privacy windows. The answer comes when it is done, and is an error when a file could not be deleted. |
| `clearHistory` | — | Forget every page, the zoom of the sites, the recently closed tabs of every window, the earlier windows that `restoreTabs` would open, and the list of downloads. The files stay. |
| `drawer` | `{width, pinned}` | Remember the drawer's width and whether it stays open. |
| `lines` | `{data}` | How the tabs are arranged: `{groups, tabs}`. A group is `{key, name, colour, folded, plain}`, where `key` tells it from every other group and `plain` marks the tabs that nobody put in a group. A tab is `{id, g, p}`: its id, the place of its group in `groups`, and the place of the tab that opened it, or -1. The shell saves it with the session and brings it up to date with the tabs that are open. |
| `board` | `{data}` | Opaque layout state the shell keeps with the profile. |
| `settings` | `{data}` | Opaque settings the shell keeps with the profile and hands back as `settings` in `updateBrowser`. `data` holds only what changed, and the rest stays as it is. A value over 64 KB of JSON is ignored. |
| `download` | `{url, index}` | Download to the user's downloads folder. `index` names a transfer that failed or was cancelled, and the new one takes its place in the list. |
| `cancelDownload` | `{index}` | Stop a transfer, by the `index` of its entry in `downloads`. |
| `removeDownload` | `{index}` | Take a transfer that has ended off the list. The file stays. |
| `openDownload`, `showDownload` | `{index}` | Open a finished file, or its folder, with the desktop. When the file is gone, its `status` says so and `path` becomes null. |
| `certificate` | `{id}` | Read the active page's certificate. The result is `{issuer, expires}`, with `expires` as `YYYY-MM-DD`. It does not say that the certificate is trusted; `distrusted` does. |
| `dismissUnclean` | — | Stop saying that the last run ended early. |
| `savePage` | — | Save the active page as HTML. |
| `find` | `{text, backward, stay}` | Find in the active page. `stay` keeps the current match while it still matches, for a search that runs as the user types. |
| `dialogResponse` | `{id, accept, value, index, selected}`, or `{id, action, ...}` for a passkey prompt | Answer a page dialog. `accept: false` is Cancel (an alert treats it as OK). `value` is the prompt's text. `index` is the chosen menu item's `index`. `selected` is the chosen option ids of a select; the shell ignores disabled or unknown ids. `username` and `password` answer a login, `color` a colour picker. |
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
  the surface. Only they are drawn and take the pointer. The page shows, and gets the pointer, everywhere else. The
  interface is still laid out at the surface's full size, so a region shows what the document has at that place.
  Without `regions`, or with an empty list, the whole surface is drawn.
- `inset`: `{top, left}` in CSS pixels, each 0 when left out. The page is laid out in the window without that much
  of its top and left. `reserve: true` is a left inset of the surface's width. Insets do not depend on the regions:
  cover the inset space with regions, and add regions for popups that lie over the page.

Positions the shell gives the interface (`x`, `y`, `top` of a page dialog, `pointer` events) are in window
coordinates whatever the insets are.

### Title bar

On Windows the window has no title bar of its own (`desktop/title_bar.rs`), so that the page gets that space.
`ownTitle` in `updateBrowser` is then true, and the interface draws the window buttons and leaves a free place to move
the window. It says where they are:

```js
{op: "titleBar", left: 300, right: 138, height: 40, button: 46, covers: [{x: 500, y: 30, width: 100, height: 200}]}
```

- The title bar is `height` tall, from `left` to `right` CSS pixels before the right edge of the window. A drag moves the
  window, a double click maximizes it, and a right click opens the menu of the window.
- `button` is the width of one button. Minimize, maximize and close stand at the right edge, in this order.
- `covers`: up to 8 rectangles in the title bar where the interface takes the pointer itself, such as an open menu.
- A title bar of height 0 is a valid answer. The window can then only be moved with the keyboard.

Windows handles the pointer there, and not the interface: it moves and snaps the window and shows its layouts over the
maximize button, also while the interface is busy. The interface hears about it with these events:

| `chromeEvent` | Fields | When |
|---|---|---|
| `window` | `{maximized, active, hot, pressed}` | The window or a button looks different now. `hot` and `pressed` are the `action` of a button or null. The answer to each `titleBar` too. |
| `titlePress` | — | A press on the title bar or a button. Open menus close. |
| `titleMiddle` | — | A click there with the middle button. |

An interface that sends no `titleBar` in 5 seconds, or that crashes 3 times in a minute, gets the title bar of Windows
back, so that the window can always be closed. The top 4 pixels of the window resize it.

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
