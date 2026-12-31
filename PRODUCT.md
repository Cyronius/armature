# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- **The maintainer, daily driving.** Uses Armature for real browsing and mixes keyboard shortcuts with the pointer,
  depending on the moment.
- **People trying Armature.** Someone who builds or downloads it to see what it is. They have not been taught
  anything, so every function has to be findable cold.

Both audiences are in scope at once: usable without instruction, with fast paths for the expert.

## Product Purpose

Armature is an unofficial fork of Servo developed with AI coding agents, measured by web-platform-tests conformance.
The desktop frontend (`servoshell --web-chrome`) is the browser people actually sit in. Its aim, in the maintainer's
words: a lightweight experience where the browser mostly stays out of the way.

## Positioning

The browser's own interface is an HTML document rendered by Armature's engine, so the frontend is also a standing
demonstration of what the engine can lay out and paint.

## Operating Context

Desktop windows through winit on Linux, macOS and Windows. On Windows the interface draws the title bar, to leave the
space to the page: in Classic the window buttons stand in the tab strip, in Chromeless they come only with Alt. The window can be
any size, including narrow tiles. The web frontend is the desktop default. Since 2026-12-13 it has two layouts,
chosen in Settings: Classic (a standing tab strip and toolbar, the default) and Chromeless (nothing at rest).

## Capabilities and Constraints

Functions the frontend has (all must survive a redesign):

- Tabs: open, close, select, reopen the last closed tab, searchable tab switcher, session restore of previous
  windows. Tabs are grouped into lines that can be named, folded, closed whole and rearranged by dragging. In
  Classic tabs are plain, and a group exists only when the user makes one.
- Navigation: back, forward, reload, one field for addresses and searches (DuckDuckGo by default).
- Bookmark the current page; lists for bookmarks, history and downloads; download a URL; save the page as HTML.
- Find in page, browser fullscreen (F11), site information (origin and HTTP/HTTPS).
- Settings: a page of its own (`servo:newtab#settings`, drawn by the interface): layout, theme, toolbar and sidebar
  switches, default search engine, saved passwords, cards and addresses, and a link to `servo:preferences`.
- New tab: in Classic a home page (search, shortcuts, recent activity); in Chromeless a board of tiles. Both are
  drawn by the interface itself, over `resources/resource_protocol/newtab.html`.
- Classic only: bookmarks toolbar (Ctrl+Shift+B), sidebar with Tabs, Bookmarks and History panels.

Confirmed on 2026-12-30:

- **Extensions:** Armature aims to run extensions in the manifest format that Firefox uses. The first stage works with
  a command line option and has no interface yet (`docs/armature/webextensions.md`).
- **Read aloud:** a built-in reader comes after the extensions. It loads only on demand. It does not exist yet.
- **Local connections:** a site from the internet asks before it reaches this computer or the local network. The user
  can allow one site once or always. No switch allows every site.
- **History expires** after a time that the user chooses in Settings. A page that is used again counts as new.
- **Crashes:** a page that crashes costs only its own tab, and a crash leaves a log in the profile. The separate page
  processes are the default on Windows and contain crashes, not attacks (`docs/armature/page-processes.md`).

Technical constraints (from `ports/servoshell/desktop/chrome.rs`, `chrome.html`, `gui.rs`), as of the chromeless
build of 2026-11-29 on branch `chromeless-shell`:

- The interface is one HTML file embedded as a `data:` URL under a strict CSP: inline script and style only, images
  only as `data:` URLs handed over by the shell, no external fonts or network requests.
- Classic: the view is as large as the window, and the shell draws only the rectangles the interface names
  (`surface.regions`) and lays the page out inside `surface.inset`. Each region is opaque, so a popup over a page
  is still a square, flat rectangle. The points below describe Chromeless.
- It renders in a single WebView per window. At rest it has no rectangle at all. When called it asks the shell
  for one opaque rectangle, which is drawn over the page: no transparency, so no rounded corners, shadows or
  dimming of the page there. Only a pinned drawer takes room from the page.
- On a new tab the rectangle is the whole window, and rounded corners and shadows are available inside it.
- The shell sends tab state (id, title, URL, loading, back/forward, opener, site icon) and browser state as JSON.
- Download progress is a byte count; the shell does not know a transfer's total size.
- When a page takes the screen (a video, say) the interface is hidden. In browser fullscreen (F11) it stays
  available.
- Engine gaps that shape it: no `text-overflow: ellipsis`, a native placeholder paints as if selected, and
  `display: grid-lanes` works only with experimental features on.

## Brand Commitments

- Name: Armature. Mark: the looped "@"-like glyph used on the menu button and the new tab page.
- Confirmed on 2026-11-29 as decisions every redesign keeps:
  - tabs can sit on top or on the left, as a setting (narrowed later the same day: see below);
  - one Armature menu holds history, bookmarks, downloads and settings;
  - controls stay hidden until they matter (Downloads appears after the first transfer);
  - the dark slate-blue palette and the system font.
- Said on 2026-11-29 after the first concept round:
  - **Confirmed:** the Command Bar (one summoned bar for addresses, searches, tab switching, history, bookmarks and
    commands) is part of every direction.
  - **Confirmed:** no floating island.
  - **Preferred:** nothing on screen at rest; the page fills the window and the interface is called up by one key
    or by moving to a corner, which brings up the Armature mark and everything behind it. The key
    was settled on 2026-12-30: see below.
  - **Preferred:** tabs as Lines (a tab remembers which tab opened it), with tab groups added.
- Confirmed later on 2026-11-29, after the second round:
  - Calling the interface opens a drawer on the left that holds the tabs as Lines with groups. The Command Bar is
    built first and the drawer stands on it.
  - The drawer can be resized by the user, down to a minimum width and up, and keeps the width it was left at.
  - A new tab or a new window shows a board of masonry tiles. The user chooses which widgets are on it, where each
    sits and how big it is. Named for later: an AI box, weather, news.
- Built on 2026-11-29 and **confirmed** on 2026-12-30, for Chromeless: tabs live on the left only, and Alt tapped alone
  opens the interface. Classic keeps its tabs on top.
- Decided on 2026-12-13, reversing "nothing on screen at rest" as the default:
  - **Confirmed:** a traditional interface, friendly in the way Firefox is, is the default layout ("Classic"): tabs
    on top, a toolbar with back, forward, reload, a centred address field, downloads and one menu, an optional
    bookmarks toolbar, a sidebar for tabs (as Lines), bookmarks and history, a full settings page and a home page
    for new tabs. Nothing is taken from Mozilla: icons, names and palettes are Armature's own.
  - **Confirmed:** the chromeless layout stays, as a choice in Settings.
  - **Confirmed:** twelve themes in three bands (four light, four midtone, four dark), plus Automatic, which is the
    default and follows the system between Daylight and Slate. Slate is the earlier dark slate-blue palette.
    Every theme meets WCAG AA (4.5:1 for text, 3:1 for control edges and marks).
  - The system font stays. "Controls stay hidden until they matter" still holds inside the toolbar (Downloads
    appears after the first transfer; the bookmark star only on a page that can be bookmarked).

## Product Principles

1. The page is the point. The interface takes as little of the window and of attention as it can: two rows in
   Classic, none in Chromeless.
2. Familiar first. A person who has used any browser finds tabs, the address field and the menu where they expect.
3. Controls appear when they matter, and leave when they stop mattering.
4. Usable cold, fast for the expert: every function reachable by pointer and by keyboard.
5. One place for everything else: the menu at the right of the toolbar (the drawer, in Chromeless).
6. The person chooses the look. Themes change colour only; layout and behaviour stay the same in all of them.
7. Minimal resources. Armature uses as little memory and processor time as it can. Rare features (AI, WebNN, fonts,
   codecs, extensions) load only when they are needed and can be unloaded again.

## Accessibility & Inclusion

- WCAG AA is the required level, in every theme: 4.5:1 for text, 3:1 for control edges and marks.
- Every function works with the keyboard alone.
- The interface and the pages give the system their accessibility tree, so that a screen reader can read them
  (`docs/armature/accessibility.md` lists what is missing).
