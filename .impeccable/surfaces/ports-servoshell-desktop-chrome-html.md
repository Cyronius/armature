---
version: 1
slug: "ports-servoshell-desktop-chrome-html"
primary_target: "ports/servoshell/desktop/chrome.html"
related_targets: ["ports/servoshell/desktop/chrome.rs","resources/resource_protocol/newtab.html"]
---

# Surface brief: the desktop browser shell (`servoshell --web-chrome`)

Mode: Operate. Scope: the whole browser interface, drawn by `ports/servoshell/desktop/chrome.html` inside the shell
in `chrome.rs`, `gui.rs` and `headed_window.rs`, plus the new tab page in `resources/resource_protocol/`.

Audience and job: the maintainer daily driving, and people trying Armature cold. They are reading a web page; the
interface is what they reach for to go somewhere else, find a tab, or get at history, bookmarks and downloads.

Chosen on 2026-11-29, after two concept rounds:

- B, the Drawer, with A (the Command Bar alone) built first and C for new tabs and new windows.
- B revision: the drawer is resizable by dragging its edge, down to a minimum width and up, and it keeps the width
  the user chose.
- C revision: not a route map. A board of masonry tiles where the user chooses which widgets to show, where each
  sits and how big it is. First widgets come from what the browser has (tabs and lines, bookmarks, history,
  downloads). Named for later: an AI box, weather, news.
- Working assumptions the user has not contradicted: Alt tapped alone is the key; tabs live on the left only.

Settled by the build on 2026-11-29:

- The board ships six tiles: Tabs, Bookmarks, History, Previous windows, Recently closed and Downloads. A tray
  names the three that come later (AI box, Weather, News).
- Tiles are edited in an arranging mode, entered from "Arrange tiles" at the top right or from All commands. In it
  a tile is moved by its grip and sized by its corner, with the pointer or with the arrow keys, and added or removed
  from the tray. A tile is as tall as what it holds until its size is set by hand.
- Dragging a tab onto a line's name moves it there with the tabs opened from it.
- Site icons come from the shell for sites with an open tab; other rows show a letter on a derived colour.
- The new tab page is the board, drawn by `chrome.html` itself; `newtab.html` is what the page behind it shows.

Changed on 2026-12-13 (the user's decision, recorded in PRODUCT.md):

- The default layout is Classic: a standing tab strip and toolbar, friendly in the way Firefox is, with a bookmarks
  toolbar, a sidebar (Tabs as Lines, Bookmarks, History), a settings page and a home page for new tabs.
- Chromeless, everything below, stays as a layout the user can choose in Settings. Its contract is unchanged except
  that its palette is now whichever theme is chosen.
- Twelve themes in three bands plus Automatic. Slate is the palette this brief was written in.

## Direction contract: Classic (default since 2026-12-13)

THESIS: The browser people already know, drawn by the engine it runs on. Tabs on top, one toolbar, one menu. The
earlier refusal of a standing toolbar is withdrawn for this layout.

OWN-WORLD: Two rows. A 40 px tab strip on the frame colour, its tabs 32 px rounded rectangles, the selected one in
the toolbar's colour with a 1 px edge. A 42 px toolbar: back, forward, reload at the left, a centred address field
up to 760 px wide with site information at its start and the bookmark star at its end, then downloads (once there
is one), the sidebar and the menu. An optional 30 px bookmarks toolbar under it. System font at 13 px, one weight
step, 16 px line icons at 1.5 px. Colour comes only from the theme's tokens. Popups over a page (suggestions, the
menu, page dialogs) are opaque square rectangles with a 1 px edge; pages the interface draws itself (home,
settings) may round corners and cast one soft shadow. No motion but the loading spinner.

STORY: The visitor opens the browser and knows where everything is. They type in the field, click a tab, open the
menu for the rest, and pick a theme they like in Settings.

FIRST VIEWPORT: Tab strip, toolbar, then the page. On a new tab: the mark and name, a search box that hands off to
the address field, shortcuts, recent activity.

FORM: Classic browser frame with a left sidebar and full-page settings and home. Lines survive as tab groups: a
coloured mark under each grouped tab in the strip, and the route map in the sidebar's Tabs panel.

## Direction contract: Chromeless (2026-11-29, now optional)

THESIS: No browser until you call it. The page has the whole window; one key or one corner brings back a single
surface. Refused: the standing toolbar and tab strip every browser ships.

OWN-WORLD: Dark slate-blue ground (#161a23) with raised (#232937) and active (#3b4661) steps, one pale blue for
focus and progress (#93b8ff), amber (#f0b95a) held for attention and given to no line and no site icon. System
font at 13 px, one weight step for rank. Icons are
16 px line drawings at 1.5 px. Lines are drawn as a route map: a coloured stroke per group, ringed stations per
tab, 45 degree branches. Surfaces are opaque rectangles with square corners and a 1 px edge, because the shell
draws them over the page without transparency. The board covers the whole window, so its tiles and its field may
round their corners and cast a shadow.

STORY: The visitor reads the page undisturbed. They tap Alt or touch the top-left corner, see where they are and
what is open, type or pick, and the interface leaves again.

FIRST VIEWPORT: The page, edge to edge, and nothing else. Called up with Alt or the corner: the drawer, the Command
Bar docked to the left edge at the width the user left it (280 px at first): the mark, back, forward, reload and
the pin, then the field, which has focus, then the site and the lines with the current tab selected. New tab,
History, Bookmarks, Downloads, Settings and All commands stay at its foot above one line of key hints. Called up
with Ctrl+L, or by a view such as History: the same bar hung from the top edge, centred, 640 px wide. The site's
name sits in the top-left corner for three seconds when the site changes.

FORM: Command-first shell with a summoned left drawer (Lines with groups) and a tile board for new tabs; a
composite of the user's picks from two rounds rather than one dealt card. seed:9dbaaff5e8d5a148

Signature interaction: the lone Alt. Motion grammar: surfaces appear and leave in one step, with no easing; the
only moving thing is the loading spinner.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
