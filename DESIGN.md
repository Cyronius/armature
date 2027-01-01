---
name: Armature
description: A desktop browser with a familiar tab strip and toolbar, twelve colour themes, and an optional layout that draws nothing until it is called.
colors:
  frame: "#10141b"
  toolbar: "#232937"
  ground: "#161a23"
  raised: "#232937"
  hover: "#2b3345"
  active: "#3b4661"
  field: "#10141b"
  line: "#414a60"
  line-strong: "#67728a"
  text: "#f3f4f9"
  dim: "#aab3c7"
  faint: "#8a94a9"
  disabled: "#5a6379"
  text-on-active: "#c6cddd"
  accent: "#93b8ff"
  accent-fill: "#5171b3"
  accent-fill-hover: "#4a66a0"
  on-accent: "#ffffff"
  attention: "#f0b95a"
  danger-fill: "#8a3d3d"
  on-danger: "#ffffff"
  selection: "#3d568a"
  shadow: "rgba(0, 0, 0, 0.5)"
  route-1: "#ed8c85"
  route-2: "#db9d4f"
  route-3: "#79bf7b"
  route-4: "#25c2c9"
  route-5: "#81abf7"
  route-6: "#d290d5"
  tint-1: "#934951"
  tint-2: "#8c541f"
  tint-3: "#497032"
  tint-4: "#017272"
  tint-5: "#39659b"
  tint-6: "#79508a"
  on-tint: "#ffffff"
  daylight-frame: "#dee1e6"
  daylight-toolbar: "#f5f7f8"
  daylight-ground: "#f1f2f4"
  daylight-raised: "#fcfcfd"
  daylight-hover: "#e6e8eb"
  daylight-active: "#d8dce0"
  daylight-field: "#fefeff"
  daylight-line: "#d5d7da"
  daylight-line-strong: "#878c93"
  daylight-text: "#1f2225"
  daylight-dim: "#4b5159"
  daylight-faint: "#5c646e"
  daylight-disabled: "#a0a6ae"
  daylight-text-on-active: "#43484e"
  daylight-accent: "#286ac8"
  daylight-accent-fill: "#2365c2"
  daylight-accent-fill-hover: "#0e54af"
  daylight-on-accent: "#ffffff"
  daylight-attention: "#a15e11"
  daylight-danger-fill: "#b63032"
  daylight-on-danger: "#ffffff"
  daylight-selection: "#c0d9fd"
  daylight-shadow: "rgba(24, 28, 40, 0.16)"
  daylight-route-1: "#d05b55"
  daylight-route-2: "#b17107"
  daylight-route-3: "#35923e"
  daylight-route-4: "#048d93"
  daylight-route-5: "#4d7eda"
  daylight-route-6: "#b162b6"
  daylight-tint-1: "#b75a64"
  daylight-tint-2: "#ab6520"
  daylight-tint-3: "#538235"
  daylight-tint-4: "#0b8484"
  daylight-tint-5: "#4278bc"
  daylight-tint-6: "#9563ab"
  daylight-on-tint: "#ffffff"
typography:
  heading:
    fontFamily: "system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: 1.25
  section:
    fontFamily: "system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 600
    lineHeight: 1.45
  field:
    fontFamily: "system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.25
  address:
    fontFamily: "system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.25
  body:
    fontFamily: "system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.25
  title:
    fontFamily: "system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 600
    lineHeight: 1.25
  label:
    fontFamily: "system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.25
  label-strong:
    fontFamily: "system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 600
    lineHeight: 1.25
  key:
    fontFamily: "system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 400
    lineHeight: 1.25
  glyph-letter:
    fontFamily: "system-ui, sans-serif"
    fontSize: "18px"
    fontWeight: 600
    lineHeight: 1
  icon-letter:
    fontFamily: "system-ui, sans-serif"
    fontSize: "10px"
    fontWeight: 700
    lineHeight: 1
rounded:
  none: "0"
  icon: "4px"
  inset: "5px"
  control: "6px"
  frame: "8px"
  surface: "10px"
  search: "12px"
spacing:
  hair: "2px"
  tight: "6px"
  row: "10px"
  tile: "12px"
  bar: "16px"
  board: "24px"
components:
  tab-strip:
    backgroundColor: "{colors.frame}"
    height: "40px"
    padding: "0 6px"
  tab:
    backgroundColor: "{colors.frame}"
    textColor: "{colors.dim}"
    typography: "{typography.body}"
    rounded: "{rounded.frame}"
    height: "32px"
    width: "200px"
    padding: "0 6px 0 10px"
  tab-hover:
    backgroundColor: "{colors.hover}"
    textColor: "{colors.text}"
  tab-selected:
    backgroundColor: "{colors.toolbar}"
    textColor: "{colors.text}"
  tab-narrow:
    width: "40px"
    padding: "0 6px"
  tab-grouped-strip:
    rounded: "7px"
    height: "25px"
  tab-group-chip:
    backgroundColor: "{colors.frame}"
    textColor: "{colors.text}"
    typography: "{typography.label-strong}"
    height: "14px"
  tab-group-chip-hover:
    textColor: "{colors.text}"
  toolbar:
    backgroundColor: "{colors.toolbar}"
    height: "42px"
    padding: "0 6px"
  toolbar-button:
    textColor: "{colors.dim}"
    rounded: "{rounded.frame}"
    size: "32px"
  toolbar-button-hover:
    backgroundColor: "{colors.hover}"
    textColor: "{colors.text}"
  strip-button:
    textColor: "{colors.dim}"
    rounded: "{rounded.frame}"
    size: "30px"
  address-field:
    backgroundColor: "{colors.field}"
    textColor: "{colors.text}"
    typography: "{typography.address}"
    rounded: "{rounded.frame}"
    height: "32px"
    width: "760px"
    padding: "0 3px"
  suggestions:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.text}"
    rounded: "{rounded.none}"
    width: "480px"
  bookmarks-toolbar:
    backgroundColor: "{colors.toolbar}"
    typography: "{typography.label}"
    height: "30px"
    padding: "2px 6px 0"
  bookmark-chip:
    backgroundColor: "{colors.toolbar}"
    textColor: "{colors.dim}"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    height: "24px"
    padding: "0 0 0 8px"
  bookmark-chip-hover:
    backgroundColor: "{colors.hover}"
    textColor: "{colors.text}"
  menu:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.text}"
    rounded: "{rounded.none}"
    width: "300px"
    padding: "4px"
  sidebar:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.text}"
    rounded: "{rounded.none}"
    width: "280px"
  sidebar-switch-tab:
    textColor: "{colors.dim}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    height: "28px"
    padding: "0 8px"
  sidebar-switch-tab-selected:
    backgroundColor: "{colors.active}"
    textColor: "{colors.text}"
    typography: "{typography.title}"
  sidebar-filter:
    backgroundColor: "{colors.field}"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    height: "30px"
  home-search:
    backgroundColor: "{colors.field}"
    textColor: "{colors.faint}"
    typography: "{typography.field}"
    rounded: "{rounded.search}"
    height: "46px"
    padding: "0 16px"
  home-tile:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.text}"
    rounded: "{rounded.frame}"
    padding: "14px 8px 12px"
  home-tile-hover:
    backgroundColor: "{colors.hover}"
  home-glyph:
    backgroundColor: "{colors.tint-1}"
    textColor: "{colors.on-tint}"
    typography: "{typography.glyph-letter}"
    rounded: "{rounded.surface}"
    size: "40px"
  settings-nav-item:
    textColor: "{colors.dim}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    height: "32px"
    padding: "0 12px 0 10px"
  settings-nav-item-current:
    backgroundColor: "{colors.active}"
    textColor: "{colors.text-on-active}"
    typography: "{typography.title}"
  theme-card:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    typography: "{typography.title}"
    rounded: "{rounded.frame}"
    padding: "5px 5px 7px"
  switch:
    backgroundColor: "{colors.field}"
    rounded: "{rounded.surface}"
    width: "34px"
    height: "20px"
  switch-on:
    backgroundColor: "{colors.accent-fill}"
    textColor: "{colors.on-accent}"
  segmented:
    backgroundColor: "{colors.field}"
    rounded: "{rounded.frame}"
    padding: "2px"
  segmented-choice:
    rounded: "{rounded.inset}"
    height: "24px"
    padding: "0 12px"
  segmented-choice-on:
    backgroundColor: "{colors.active}"
    textColor: "{colors.text-on-active}"
  settings-button:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    height: "30px"
    padding: "0 14px"
  button-primary:
    backgroundColor: "{colors.accent-fill}"
    textColor: "{colors.on-accent}"
    rounded: "{rounded.control}"
    height: "28px"
    padding: "0 14px"
  button-primary-hover:
    backgroundColor: "{colors.accent-fill-hover}"
  site-tag:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.none}"
    height: "26px"
    padding: "0 12px 0 10px"
  corner-mark:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.text}"
    rounded: "{rounded.none}"
    size: "40px"
  corner-mark-hover:
    backgroundColor: "{colors.hover}"
  command-bar:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.none}"
    width: "640px"
  command-bar-board:
    backgroundColor: "{colors.ground}"
    rounded: "{rounded.surface}"
  drawer:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.text}"
    rounded: "{rounded.none}"
    width: "280px"
  field-bar:
    textColor: "{colors.text}"
    typography: "{typography.field}"
    height: "30px"
    padding: "0 4px"
  field-drawer:
    backgroundColor: "{colors.field}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    height: "30px"
    padding: "0 8px"
  tool:
    textColor: "{colors.dim}"
    rounded: "{rounded.control}"
    size: "28px"
  tool-hover:
    backgroundColor: "{colors.hover}"
    textColor: "{colors.text}"
  tool-pressed:
    backgroundColor: "{colors.active}"
    textColor: "{colors.text}"
  tool-disabled:
    textColor: "{colors.disabled}"
  row:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    height: "30px"
    padding: "0 10px"
  row-hover:
    backgroundColor: "{colors.hover}"
  row-selected:
    backgroundColor: "{colors.active}"
  row-line-head:
    typography: "{typography.title}"
  row-close:
    textColor: "{colors.faint}"
    rounded: "{rounded.inset}"
    size: "22px"
  crumb:
    backgroundColor: "{colors.active}"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    height: "26px"
    padding: "0 6px 0 9px"
  key-cap:
    textColor: "{colors.dim}"
    typography: "{typography.key}"
    rounded: "{rounded.icon}"
    padding: "1px 5px"
  site-icon:
    textColor: "{colors.on-tint}"
    typography: "{typography.icon-letter}"
    rounded: "{rounded.icon}"
    size: "16px"
  tile:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    rounded: "{rounded.surface}"
  tile-head:
    textColor: "{colors.faint}"
    typography: "{typography.label}"
    height: "34px"
    padding: "0 12px"
  tile-row:
    backgroundColor: "{colors.raised}"
  tile-row-hover:
    backgroundColor: "{colors.active}"
  tray:
    backgroundColor: "{colors.field}"
    padding: "10px 24px"
  tray-choice:
    textColor: "{colors.dim}"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    height: "28px"
    padding: "0 10px"
  tray-choice-on:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
  tray-choice-later:
    textColor: "{colors.faint}"
  foot:
    textColor: "{colors.faint}"
    typography: "{typography.label}"
    height: "30px"
    padding: "0 16px"
---

# Design System: Armature

## Overview

**Creative North Star: "The Browser You Know, Drawn by Its Own Engine"**

Armature's interface is an HTML document rendered by the engine it runs on. By default it is the browser people
already know: tabs on top, one toolbar, one menu, and the page under them. It is dense and quiet, built from 30px
rows and 16px line icons, with the system font at 13px and almost no ornament. The person chooses the colour; a
theme changes colour only, never layout or behaviour.

On 2026-12-13 the default was reversed. Until then the interface drew nothing at rest and came in one dark palette.
Now a standing layout, **Classic**, is the default, and colour comes from twelve themes plus Automatic. What stayed:
the earlier layout, now called **Chromeless**, is a choice in Settings and everything recorded for it here still
holds; the dark palette is the Slate theme; the system font, the 30px row, the line icons, the route map and the
rule that nothing moves are shared by both layouts.

**Classic** stands two rows over the page: a 40px tab strip and a 42px toolbar, with an optional 30px bookmarks
toolbar and an optional sidebar on the left (Tabs, Bookmarks, History). Popups hang under the toolbar. A new tab
shows a home page, and Settings is a page of its own.

**Chromeless** draws nothing at rest: the page has the whole window. One key (Alt tapped alone) or the top-left
corner brings back exactly one surface, and it leaves when its job is done. Its surfaces are the site tag and the
corner mark in the top-left corner, the Command Bar hung from the top edge, the drawer (the same bar docked to the
left edge, with the tabs drawn as lines on a route map), and the board, a grid of tiles that a new tab shows.

In both layouts, anything drawn over a page is an opaque rectangle, so it is square-cornered and flat, with a 1px
edge. Only pages the interface draws itself (the home page, Settings, the board) round their surfaces and cast a
shadow.

Nothing moves. Surfaces appear and leave in one step, with no easing and no transitions on hover, focus or state.
The loading spinner is the single moving thing in the system.

**Key Characteristics:**

- Classic by default: tab strip, toolbar, then the page. Chromeless as a choice: nothing at rest.
- Twelve themes in three bands, plus Automatic. Every one passes WCAG AA, checked by a script.
- Components name colour roles; none holds a hex.
- The system font at 13px, with one weight step for rank.
- 16px line icons drawn at 1.5px, inline.
- Tabs as a route map: a coloured stroke per group, a ringed station per tab, 45 degree branches. Classic calls the
  group a "tab group"; Chromeless calls it a "line".
- Square, flat and opaque over a page; rounded and shadowed only on pages the interface owns.
- No motion except the spinner.

## Colors

Colour is a set of roles. Each theme gives every role a value, `applyTheme()` writes them to CSS custom properties
on the root, and components use only those properties. The frontmatter records the two themes Automatic chooses
between: the plain keys are Slate, the `daylight-` keys are Daylight.

### Primary

- **Accent** (`accent`): focus rings, the caret, a focused field's border, the light of the spinner,
  a pressed bookmark star, the chosen theme card's border, a chosen radio dot, the dot on the
  downloads button while a transfer runs, the resize edge of the sidebar or drawer while hovered or dragged, and the
  outline of a lifted tile or a drop target. It marks where the user is and what is in progress.
- **Accent Fill** (`accent-fill`, `accent-fill-hover`) with **On Accent** (`on-accent`): the one filled button of a
  dialog or editor (Save, OK), a switch that is on, and the tick badge on the chosen theme.
- **Selection** (`selection`): selected text.

### Secondary

- **Attention** (`attention`): attention only. The open padlock when the page is plain HTTP, and the text of a
  warning or an error in a dialog, the editor and Settings.
- **Danger Fill** (`danger-fill`) with **On Danger** (`on-danger`): a Delete button once it is armed, and "Clear history".

### Tertiary

- **Routes** (`route-1` to `route-6`): one per tab group, taken in order by the first group that does not already
  have it. They colour the group's stroke, plate and station rings in the route map, and the
  bracket of a group in the strip. Nothing else.
- **Tints** (`tint-1` to `tint-6`) with **On Tint** (`on-tint`): the grounds a site's letter sits on when the
  shell has no icon for it, at 16px in rows and tabs and at 40px on the home page. The tint is picked from the
  site's name, so a site keeps its place in the set.

### Neutral

- **Frame** (`frame`): the tab strip and the window behind it. The outermost step.
- **Toolbar** (`toolbar`): the toolbar, the bookmarks toolbar and the selected tab, which reads as part of it.
- **Ground** (`ground`): the sidebar, every popup, the home page, Settings, the board, and the inside of a station.
- **Raised** (`raised`): theme and layout cards, Settings buttons, board tiles, a tray choice that is on the board.
- **Hover** (`hover`): a row, tab, tool, chip or home tile under the pointer.
- **Active** (`active`): the selected row, a pressed tool, the crumb, the chosen sidebar panel, Settings section
  and segment, and plain dialog buttons.
- **Field** (`field`): where text is typed or a value is set: the address field, the sidebar's filter, the home
  search box, dialog inputs, the track of a switch and of a segmented control, and the Chromeless tray.
- **Edge** (`line`): dividers between regions (under the toolbar, beside the sidebar), card borders, and the edge of a Chromeless surface.
- **Strong Edge** (`line-strong`): the edge that has to be seen. Every Classic popup's border, the ring around the
  selected tab and a list's selected row, the current row of the sidebar, a pressed toolbar button, the chosen segment, panel and
  Settings section, scrollbar thumbs, the border of every field that takes text (address, dialog, editor, drawer), of the
  sidebar filter, the home search box, switches, segmented controls and Settings buttons, key caps, and the dashed
  outlines of arranging mode.
- **Text** (`text`), **Dim** (`dim`) for icons, unselected tabs and secondary controls, **Faint** (`faint`) for
  labels, hints, counts, shortcuts and a field's prompt, **Disabled** (`disabled`) for a control that cannot act.
- **Text on Active** (`text-on-active`): what faint text becomes on a hovered or selected row, and the label of the
  chosen Settings section or segment.
- **Shadow** (`shadow`): the colour of every shadow, so a theme sets its strength.

### Themes

Twelve themes in three bands of four. The band is set by the ground's lightness (L*): light is 88 or more, dark is
22 or less, midtone sits between 34 and 48 or between 64 and 78. A midtone theme may carry dark text (Overcast,
Clay) or light text (Lagoon, Heather). Daylight and Slate are in the frontmatter in full; the other ten:

| Theme | Band | Character | Frame | Ground | Text | Accent |
| --- | --- | --- | --- | --- | --- | --- |
| `linen` | light | Warm cream paper, ink-blue accent | `#f2dec3` | `#faf1e5` | `#282016` | `#0877a0` |
| `meadow` | light | Pale green, leafy accent | `#cfeacf` | `#eaf6ea` | `#1b251b` | `#167f43` |
| `wisteria` | light | Soft lilac, violet accent | `#e5dbfb` | `#f4effe` | `#231f2b` | `#814ebd` |
| `overcast` | midtone | Even mid-grey, dark text; the default midtone | `#a8acb0` | `#bbbec2` | `#131619` | `#06458a` |
| `clay` | midtone | Terracotta, dark text, deep teal accent | `#d1a081` | `#ddb79e` | `#1e130c` | `#01514f` |
| `lagoon` | midtone | Dim sea-teal, light text, aqua accent | `#204d52` | `#305d62` | `#e8fdff` | `#76efe5` |
| `heather` | midtone | Dusty mauve, light text, rose accent | `#573b50` | `#664a60` | `#fef5fb` | `#fec6df` |
| `ember` | dark | Charcoal brown, orange accent | `#1e1009` | `#28170f` | `#fef1eb` | `#ffa166` |
| `pine` | dark | Forest green, mint accent | `#07180f` | `#0d2016` | `#e9f8ef` | `#66d59f` |
| `nightshade` | dark | Plum-violet, orchid accent | `#170f21` | `#20162b` | `#f6f1fe` | `#d8a3f8` |

Their full values live in the `THEMES` array in `ports/servoshell/desktop/chrome.html`, which is the source.

### Named Rules

**The Token Rule.** A component names a role (`var(--hover)`), never a hex. A new colour need is a new role given a
value in all twelve themes, or it is not added.

**The Automatic Rule.** Automatic is the default. It follows the system: Slate when the system is dark, Daylight
otherwise. Slate is the earlier brand palette.

**The AA Gate.** Every theme passes `node support/armature/check-chrome-themes.mjs`, which must end with
"12 themes, 0 failures". It requires 4.5:1 for Text, Dim and Faint on the grounds they sit on, Text on Active on
Active, On Accent on both fills, On Danger, On Tint on every tint, Attention on Ground and Toolbar, and Accent on
Ground, Toolbar, Raised and Field. It requires 3:1 for Strong Edge on Toolbar, Ground, Field and Raised, for every
route on Ground, Frame and Toolbar, and for Accent on Frame, Hover and Active. A theme is changed only with the
gate run after it.

**The Held Attention Rule.** Attention means "look at this" and nothing else. It is given to no tab group, no tint
and no decoration, so that when it appears it is read.

**The One Accent Rule.** Accent marks focus, progress and "this is on". Accent Fill is for the single filled button
and the on state of a switch. Neither fills a surface or a row, and neither is a brand colour: it changes with the
theme.

**The Row Colour Rule.** A row, a tab, a chip and a home tile each carry their background in one variable, and the
fade at the end of the title runs to that same variable. A new ground or state sets the variable; it never paints
over it.

## Typography

**Display Font:** none. The interface has no display type.
**Body Font:** the system font (`system-ui`, with `sans-serif`)
**Label/Mono Font:** the same family. Numbers that change or line up use tabular figures.

**Character:** The user's own system font, small and plain, so the interface reads as part of the desktop and not
as a page competing with the one behind it. The content security policy allows inline style and script only, so no
font is ever loaded.

### Hierarchy

- **Heading** (600, 20px): the name beside the mark on the home page, and "Settings" at the top of its page.
- **Section** (600, 15px, 22px line): a section's heading in Settings.
- **Field** (400, 15px, 1.25): text typed into the Chromeless Command Bar and its prompt; the home search box.
- **Address** (400, 14px): the address field in the toolbar and its prompt.
- **Body** (400, 13px, 1.25): rows, tabs, commands, menus, filters, empty states.
- **Title** (600, 13px, 1.25): the name of a tab group, the chosen sidebar panel and Settings section, a theme's
  name on its card. The only bold in a list.
- **Label** (400, 12px, 1.25): section labels, bookmark chips, descriptions under a setting, the
  site tag, key hints. Sentence case, never uppercase, never letterspaced.
- **Label Strong** (600, 12px): a tile's name, a group heading on the home page and in Settings.
- **Key** (400, 11px): a shortcut in a key cap.
- **Glyph Letter** (600, 18px, 1): the capital on a 40px tint on the home page.
- **Icon Letter** (700, 10px, 1): the capital on a 16px tint.

### Named Rules

**The One Step Rule.** Rank is one step of weight, 400 to 600, at the same size. Size separates roles (20, 15, 14,
13, 12, 11), not importance within a role. The 700 belongs only to the 10px letter on a tint, where 600 would not
hold.

**The Fade Rule.** A title that does not fit stays on one line and fades out into the row's own colour: over its
last 28px in a row, 14px on a home tile, 10px on a bookmark chip. The engine draws no ellipsis, so never design for
one.

## Layout

### Classic

The interface's view is as large as the window. It tells the shell two things: the insets the page is laid out
inside (top and left), and the rectangles of the interface that are to be drawn. The shell draws only those named
regions, each opaque, so the page shows everywhere else.

- **Tab strip:** 40px high on Frame, 6px at the sides, 2px between tabs. A tab is 200px wide, 32px high, and
  shrinks to 40px, where it drops its title and shows only its icon; the selected tab then keeps 64px so its close
  button stays. While a group exists, its name stands over the tabs, so all tabs are 25px high with 7px corners
  and stand at the foot of the strip. The strip keeps its height, so the page never moves. When folded groups take
  the room, their names give way first, down to 72px. A new-tab button (30px, or 25px high beside groups)
  follows the tabs, then a button that lists them all once they do not fit.
  A folded group still shows its active tab. A privacy window says so in a badge at the right end. In Chromeless a
  line at the foot of the board says it, and the foot of the drawer says it first.
- **Window buttons (Windows):** the window has no title bar, so minimize, maximize and close stand at the right end of
  the strip. Each is 46px wide (36px in a window under 520px) and as tall as the strip, with square corners and a 16px
  icon drawn with a 1px line. At rest: Text, or Dim while another window is in front. Hover: Hover; pressed: Active.
  Close turns `#c42b1c` with a white icon in every theme, as in Windows, and `#a5281b` while pressed. At least 40px of
  the strip (24px in a narrow window) stay free to move the window. A double click there maximizes it, a middle click
  opens a tab.
- **Toolbar:** 42px high on Toolbar, directly under the strip, with a 1px Edge beneath. Back, forward and reload at
  the left; the address field in the middle, up to 760px wide and never under 120px; downloads (once there has been
  one), the sidebar toggle and the menu at the right. The two sides take equal room so the field stays centred.
  While another page is on its way, or a page still loads its parts, reload becomes stop. Stop keeps the page that is
  there. Escape in the page does the same while another page is on its way, and so does Escape on a new tab.
- **Bookmarks toolbar:** optional (Ctrl+Shift+B), 30px high on Toolbar, at 82px from the top. One row of chips;
  those that do not fit wait in a menu behind a button at its right end.
- **Sidebar:** optional, on the left under the rows, as tall as the rest of the window. 280px at first; the user
  drags its right edge (a 6px handle) between 200px and half the window, and it keeps that width. From 300px its
  panel switch shows all three names. Under 520px of window it covers the page, and picking a tab or a page puts
  it away. In a privacy window it starts closed, and it opens for that window alone.
- **Page:** inset by 82px at the top (112px with the bookmarks toolbar) and by the sidebar's width at the left.
- **Popups:** hang 81px from the top, overlapping the toolbar's bottom edge by a pixel. Suggestions are as wide as
  the address field, at least 480px, centred on it and never wider than the window; at most 520px tall and never
  taller than the window less 100px. The menu is 300px wide, its right edge on the menu button's (6px from the window's), and while it is open that
  button, which shows the mark, is drawn on Ground with a Strong Edge and no bottom edge, joined to the menu like a tab. A page's dialog is 440px
  wide, centred over the page. The address field, the menu and the tabs still work while it waits, and it comes back
  as it was when they close. A permission request never holds back a later dialog and never takes the keyboard by
  itself, so that no key meant for something else allows it. A tab that waits for an answer in the background shows a
  question mark for its icon. A context menu or a `<select>` list opens where the page asked. None leaves the
  window.
- **Home page:** covers the page area. One column up to 760px wide, 24px at the sides: the mark at 40px with the
  name, the search box 28px below, shortcut tiles 32px below that, then recent activity. Tiles are four across
  from 640px of room, three from 440px, otherwise two. Activity is two columns from 720px.
- **Settings:** covers the page area. A 200px section list and a body up to 680px, 40px apart, 984px at most,
  32px padding. Under 840px of room the list becomes a wrapping row above the body.
- **Error pages** (a failed load, an untrusted certificate, a crashed page): engine resources in
  `components/default-resources/resources/`, so they carry Daylight and Slate as copies and follow the page scheme.
  One column up to 560px: the mark at 40px, a 20px/600 heading that names the site, one sentence in Dim, the single
  Accent Fill button that helps (Try again, Go back, Reload), and the engine's reason under "Technical details".
  When the site can't be reached, the page keeps checking (3 s backing off to a minute, for 15 minutes) and loads the
  page when the site answers, saying so in one Faint line. A local file that is missing is not a network fault: the page
  says "Armature can’t open this file", and the star does not bookmark it.
- **After an unclean exit:** the home page opens with one Raised banner on a Strong Edge above the mark: the undo
  icon in Attention, "Armature closed unexpectedly", the tab count, Restore (Accent Fill) and Dismiss.
- **Settings › About:** the mark, what Armature is, and that the window itself is a web page drawn by the engine.

### Chromeless

Every surface is laid out from the top-left corner and takes its own size; the shell is then asked for one
rectangle of exactly that size.

- **Settings:** the Command Bar and a dialog sit 16px from the top, centred, as on the board.
- **Site tag:** 26px high, in the top-left corner, with an edge on its right and bottom only. It shows for three
  seconds when the site changes.
- **Corner mark:** a 40px square in the same corner, holding the mark at 20px.
- **Command Bar:** 640px wide (never wider than the window), centred, hung from the top edge with no top edge of
  its own. At most 520px tall, and never taller than the window less 80px (160px at least). It stacks an entry
  strip (44px), results (30px rows, scrolling), and a foot of key hints (30px).
- **Drawer:** the same bar against the left edge, as tall as the window, 280px wide at first. The user drags its
  right edge (a 6px handle) between 220px and two thirds of the window, and it keeps that width. Its entry strip
  wraps to two rows: the mark, back, forward, reload and the pin, then the site crumb and the field. A press on
  the mark or on the pin keeps the drawer open beside the page, and a second press frees it. Where the page has no
  room beside it, there is no pin, and the mark closes the drawer. What it
  always offers (New tab, History, Bookmarks, Downloads, Settings, All commands) stays fixed above the foot. Below 620px of
  height only New tab, Settings and All commands do. A search row says "Search the web for", as it has no second column.
- **Title bar (Windows):** comes and goes with the drawer that Alt opens, and only with it. A 32px strip on Frame with
  a 1px Edge beneath, from the drawer to the right edge: the title of the tab in 12px Text, then the window buttons.
  It lies over the page, so nothing moves down. A press on it moves the window and leaves the drawer open.
- **Board:** covers the window. 24px at the sides and 84px above and below, 12px between tiles. Four columns when
  there is 1200px of room, three from 860px, two from 560px, otherwise one; a pinned drawer's width is taken out of
  the room first. Tiles are sized in columns and in units of 44px (a tile of `h` units is `44h - 12` px tall). The
  field sits 16px from the top, centred. The mark sits at the top left and "Arrange tiles" at the top right, both
  20px in and 36px high. The tray runs along the bottom edge while arranging.

Spacing has few steps: 2px between tools and tabs, 6px for the inset of a list and of the strip, 8px between the
toolbar's parts, 10px inside a row, 12px between board tiles, 16px in the foot, 24px at a page's sides. Rows are
30px everywhere, which is also the height of one row of the route map.

## Elevation & Depth

Over a page there is no shadow and no transparency, in either layout. Depth there is tonal (Frame, Toolbar, Ground,
then Hover and Active), and a surface is separated from the page by its edge: 1px of Strong Edge around a Classic
popup, 1px of Edge under the toolbar, beside the sidebar and around a Chromeless surface. Shadows exist only on
pages the interface owns, and all take their colour from `shadow`.

### Shadow Vocabulary

- **Home search box** (`box-shadow: 0 6px 20px var(--shadow)`): the one lifted thing on the Classic home page.
- **Open bar on the board** (`box-shadow: 0 14px 36px var(--shadow)`): the board's field once it has opened its
  results over the tiles, and a page's dialog shown over the board.
- **Drawer on the board** (`box-shadow: 14px 0 36px var(--shadow)`): the drawer when it stands over the board.
- **Lifted tile** (`box-shadow: 0 16px 36px var(--shadow)`): a tile picked up in arranging mode, with a 2px Accent
  outline.

A 1px ring drawn with `box-shadow` (`0 0 0 1px`) is an edge, not a shadow: Strong Edge around the selected tab, Accent
around a focused address field or filter.

### Named Rules

**The Opaque Rectangle Rule.** Over a page a surface is an opaque rectangle: square outer corners, no shadow, no
transparency, no dimming of the page behind it. This is what the shell can draw, not a taste. Controls inside the
rectangle may round their own corners. In Classic a popup takes Strong Edge, because on a light theme Edge alone
does not separate it from a light page.

**The Owned Page Exception.** Rounded surfaces and shadows exist only where the interface is the page: the home
page, Settings and the board. A shadow never marks hover or rank; it marks something floating.

## Shapes

Square (0) for the outer edge of anything drawn over a page, for the sidebar and for the drawer. 12px for the home
search box. 10px for the board's tiles and field and for the 40px home glyph. 8px for the Classic frame's parts:
tabs, toolbar and strip buttons, the address field, home tiles, theme cards, the segmented control. 6px for
controls: rows, tools, chips, the crumb, filters, sidebar and Settings items, buttons. 5px for a button nested in a
6px or 8px control (close, remove, a segment, a menu item). 4px for key caps and the letter icon. A switch is a
34px by 20px pill.

Edges are 1px and solid. A dashed 1px edge means "provisional": a tile while it is being arranged, and a tile in
the tray that is not built yet. Focus is a 2px Accent outline drawn inside the element (offset -2px), so it is
never clipped by a surface's rectangle; a theme card, a segment and a filled button (Accent Fill or Danger Fill)
draw it 2px outside in Text, because Accent does not show against them.

Icons are line drawings on a 16px grid: 1.5px strokes, round caps and joins, no fill, coloured by the text around
them. They are drawn at 16px in rows, tabs and tools and at 12px in the tag, the crumb, close buttons and tray
choices. A filled icon means "on" (the bookmark star). The Armature mark is the one heavier drawing, at 18px to
20px, and 40px on the home page.

The route map is the system's own geometry: a 2.5px round-capped stroke in the group's colour, a 12px rounded
square as its plate, a ring of 4px radius per tab and a larger white-filled ring (5px radius, 3px stroke) for the
current tab. A tab opened from another steps 16px to the right along a diagonal that crosses half a row. In the
strip the same colour draws the bracket that holds the group.

## Components

Controls are plain and close-set: no borders on buttons, state shown by a tonal step, never by movement.

### Buttons

- **Toolbar button:** a 32px square with a 16px icon, 8px corners, no ground at rest, icon in Dim. Hover: Hover
  and Text. Pressed: Active and Text. Disabled: Disabled, no ground. In the strip it is 30px; inside the address
  field 26px with 6px corners. The downloads button carries a 7px Accent dot while a transfer runs, and turns to an
  Attention mark when one fails.
- **Tool (Chromeless):** the same button at 28px with 6px corners, in the bar's entry strip.
- **Row buttons (close, remove):** 22px, 5px corners, a 12px icon in Faint. Hover: Ground behind (Active on a
  tab), Text.
- **Dialog buttons:** 28px, 6px corners, 14px side padding, Active; hover Hover. The confirming one is Accent Fill
  with On Accent. An armed Delete is Danger Fill with On Danger.
- **Settings button:** 30px, 6px corners, Raised with a 1px Strong Edge. Hover: Hover. Pressed: Active.
- **Arrange tiles (Chromeless):** 36px high, icon and label in Dim; hover and pressed take Active. The label shows
  only from 960px of window.

### Chips

- **Tab-group bracket:** in the strip a group is a square bracket that lies on its side, so that nothing about it has
  the shape of a tab. It is one 2px border in the group's route colour with square corners: a line over the group's
  tabs, with ends that point 13px down beside them. Draw it as one border, never as parts, because parts round to
  different widths at 125% scale. The name stands in the line at its left end, 12px semibold in Text on Frame, at most
  160px wide, after an 11px arrow in Dim: down while the tabs show, right while they are folded. Folded, the number of
  tabs that do not show stands under the name in Dim ("3 tabs", or "2 more" beside the active tab). Hover underlines the
  name or the number. Focus is the usual outline, round the whole group. A press on the line, the name or the number
  folds the group or shows it. A right click there, or the menu key, folds, renames, ungroups or closes it. The line is
  only 14px high, so the menu, the number and the group's row in the sidebar give the same action a larger place.
  Brackets stand first in the strip. Tabs that nobody grouped come after them and have none.
- **Bookmarks toolbar chip:** 24px, 6px corners, 12px type in Dim on Toolbar, at most 170px wide: a site icon and
  a title that fades over 10px. Hover: Hover and Text.
- **Crumb:** the current view or site inside a field. 26px (24px in the address field), Active, 6px corners.
- **Key cap:** 11px in Dim inside a 1px Strong Edge, 4px corners.
- **Tray choice (Chromeless):** 28px, 12px type, 6px corners. On the board: Raised with an Accent tick. Can be
  added: a solid 1px Edge, Dim text, a plus. Not built yet: a dashed Strong Edge, Faint text, not a control.

### Cards / Containers

- **Menu:** a Classic popup, 300px wide, Ground, 4px padding, a 1px Strong Edge, square. Built from rows, with 1px
  Edge rules between groups. It scrolls when taller than the window less 100px.
- **Page menus and dialogs:** a context menu or `<select>` list is 200px to 360px wide (480px for a list), with
  28px items at 5px corners that take Active when hovered or selected; the chosen option is in 600. A dialog is
  440px wide with 16px padding. A page's question never takes a key press meant for something else: while the bar or
  a menu is open it waits, and while another field of the interface has the keyboard it opens without taking it. A
  press or a shortcut in the interface closes a page's menu, list or picker.
- **Field menu:** Cut, Copy, Paste and Select all on a right-click in one of the interface's own fields. Built as a
  page menu, 140px or wider, and the field keeps the keyboard.
- **Theme card:** Raised, a 1px Strong Edge, 8px corners, 5px padding, in a grid four across, or two across under
  630px of room, so a band of four never breaks three and one. It holds
  a 96px drawing of the frame in that theme's own colours and a 13px name in 600. Hover: Strong Edge. Chosen: a
  2px Accent border and an 18px Accent Fill badge with a tick. The Automatic card is wide and shows Daylight and
  Slate split down the middle. A layout card is the same card with a 116px by 76px diagram.
- **Tile (Chromeless board):** Raised, 10px corners, no border, no shadow. A 34px head with the tile's name (Label
  Strong, Dim) and an optional note pushed right; then a scrolling body of rows inset 6px. Rows in a tile hover to
  Active. An empty tile says so in one 12px Faint sentence. While arranging, every tile takes a dashed Strong Edge
  outline, a grip, a remove button and a sizing corner; a lifted tile takes the Lifted tile shadow.
- **Tray (Chromeless):** a Field strip along the bottom edge with a 1px Edge on top.

### Inputs / Fields

- **Address field:** 32px, Field, a 1px Strong Edge, 8px corners, 14px text. Site information at its start and the
  bookmark star at its end, as 26px buttons, each shown only when it applies. Focus: the border turns Accent and
  gains a 1px Accent ring. While a page is on its way and
  the shell does not know yet how it was reached, the site button shows the page icon and no lock. A sign-in written into an
  address is never shown. Text that was typed and not sent stays with its tab when another tab is shown or the
  person looks elsewhere; Escape or a new page drops it. While it stands there the search icon takes the place of the site's lock
  and the star is away, since both speak of the page. A long host is cut at its start, so its end, which says whose site it is,
  stays in view. While the page is zoomed, its level stands before the star as a pill that zooms back. A site whose
  certificate was refused and then accepted by hand gets the information icon in Attention, never the lock.
- **Find (both layouts):** typed in the address field or the bar, with the count and two arrow buttons at the
  field's end, so nothing covers the page. Only a search with no match opens a list. It
  says why, and a row there searches the web. Enter does not choose
  that row by itself, because Enter in Find must not leave the page.
- **Suggestions dropdown:** the Command Bar's results under the address field, with no entry strip of its own.
  Ground, a 1px Strong Edge on all sides, square, no shadow. Rows, section labels and the foot of key hints are
  the same as everywhere.
- **Sidebar filter:** 30px, Field, a 1px Strong Edge, 6px corners, a search icon in Faint, a clear button once
  filled. Focus as the address field.
- **Home search box:** 46px, Field, a 1px Strong Edge, 12px corners, 15px prompt in Faint, the Home search box
  shadow. It is a button: it hands focus to the address field. Hover: the border goes Dim. Pressed: Accent.
- **Switch:** a 34px by 20px pill, Field with a 1px Strong Edge and a 12px Dim knob. On: Accent Fill, the knob in
  On Accent at the right. Disabled: no ground, an Edge border, a Disabled knob. The whole setting row (44px at
  least, 6px corners) is the control and takes Hover.
- **Segmented control:** Field with a 1px Strong Edge, 8px corners, 2px padding; segments 24px high with 5px
  corners. Hover: Hover. Chosen: Active with Text on Active.
- **Radio:** a 14px ring, 1.5px in Dim; chosen, a 4px Accent ring. Drawn, because the engine's own barely shows.
- **Chromeless fields:** in the bar, no box at all, 15px text on the bar's ground with an Esc key cap at the far
  end. In the drawer, 30px, Field, a 1px Strong Edge, 6px corners, 13px text. On the board the bar is the box: 10px
  corners and a 1px Edge. Focus turns the edge Accent.
- **The prompt:** a label drawn over the field in Faint, never a native placeholder, which this engine paints as if
  selected.

### Navigation

- **Tab:** 32px high, 200px wide down to 40px, 8px corners, 8px between a 16px site icon (or the spinner), a title
  that fades, and a close button. At rest: Frame ground, Dim text, no close button. Hover: Hover, Text, the close
  button appears. Selected: Toolbar ground, Text, a 1px Strong Edge ring, the close button stays.
- **Row:** the unit of every list in both layouts. 30px high, 6px corners, 10px padding and 10px between parts: an
  icon or site icon, a title that takes the room and fades, then Faint trailing text (a host, a count, a shortcut)
  and any row buttons, which show on hover, selection and focus; Right and Left reach them from the row. Hover:
  Hover. Selected in a list: Active with a 1px Strong Edge ring inside. Current: Active. In both, trailing text lifts to Text on Active.
  Dragged: half opacity. Drop target: a 2px Accent outline.
- **Sidebar header switch:** a 40px head with a 1px Edge beneath, holding three panel buttons (Tabs, Bookmarks,
  History): 28px, 6px corners, icon in Dim. Only the chosen one shows its name until the sidebar is 300px wide.
  Hover: Hover and Text. Chosen: Active, Text, 600. Under it the filter, then a scrolling list of rows, then a
  foot of fixed rows above a 1px Edge. The Tabs panel draws the route map; hosts and shortcuts are left out.
- **Home tile:** a column of a 40px glyph and a centred 13px title, 8px corners, no ground at rest. Hover: Hover.
  Pressed: Active. The glyph is the site's icon at 24px on Raised with a 1px Edge, or a letter in On Tint on one
  of the six tints, with 10px corners.
- **Settings nav:** a 200px column that stays in place while the body scrolls. Items 32px, 6px corners, icon and
  label in Dim. Hover: Hover and Text. Current: Active, Text on Active, 600.
- **Section label:** 12px Faint, sentence case, above a group of rows. It also names that group for a screen reader.
- **Foot:** one 30px line of key hints in 12px Faint, above a 1px Edge.
- **Site icon:** the site's own icon at 16px when the shell supplies one, otherwise a 16px tint with the first
  letter of the site's name in On Tint.

### Tab groups and lines (signature)

In Classic a group exists only when the user makes one: with "New tab group", with "Move to a new group", or by a drop on
"New tab group" in the sidebar, which shows that row only while a group exists. All other tabs are plain: last in the
strip and in the sidebar, with no bracket, head row, stroke or colour. In the sidebar a plain tab steps in under the tab it
was opened from. Ctrl+T and the "New tab" command open a tab at the end of the current tab's group, or a plain one when that
tab is plain. The new-tab button always opens a plain tab, at the end of the strip where the button is. A tab that a link
opens joins the group of its page. "Remove from group" and
"Ungroup these tabs" make tabs plain again. A new group asks for its name at once, and a click or a key that leads elsewhere keeps the
typed name. Only Escape drops it. To close a group that holds every tab first opens a new tab, so that the window and the offer to open the
tabs again stay. In Chromeless every tab is on a line.

A group of tabs is drawn as a route. Classic's labels call it a tab group and Chromeless's call it a line; the
drawing is the same. Its head row carries the plate, the group's name in Title weight, a count, a fold control and
a close button. Each tab below is a row whose first element is a slice of the map: the stroke passing through, the
tab's station, and a diagonal when the tab was opened from the one above. The map is drawn a row at a time, so it
scrolls, folds and reorders with the list. Dragging a tab onto a group's name moves it there. In Chromeless the
tabs opened from it go with it; in Classic only that tab goes. In the strip a tab dropped beside another takes that place, marked by a 2px Accent bar, and
the tabs opened from it stay where they are. The tab's
menu and Ctrl+Shift+Page Up or Page Down do the same from the keyboard, and so do Ctrl+Shift+Left or Right on the tab. A new group asks for its
name at once. The map appears in the Classic sidebar's Tabs panel and in the Chromeless drawer; in the Classic strip it
is reduced to the chip and the bar under each tab.

### Notices

What happened without being asked for, or could be a slip, is said in a small menu that takes no focus and goes away
by itself: a finished download, a removed bookmark, tabs of an earlier run. It hangs from the toolbar rows at the
right and offers the way back, and F6 goes to it. In Chromeless the tag says it, or the last line of the bar while
someone types there, because a notice never takes the keyboard. A screen reader reads it in both layouts.
A failed download also stays marked on the downloads button until the downloads are opened. Trouble with the saved
data (damaged, not writable, used by another copy) is a notice too, and in Chromeless the first line of the bar.

### Interruptions

- **Tabs behind:** a middle click, a Ctrl+click and a tab that a page opens by itself stay behind the page. That holds
  for a bookmark or a history row too. Ctrl+Enter opens a tab in front.
- **Tabs that a page opens:** one without a press and three after a press. A notice says that the rest were stopped.
- **A page in fullscreen:** it gives the screen back when another tab comes to the front or when the page asks
  something, so a question is never hidden. Escape and F11 end it at once. For its first 4s a notice at the top names
  the site and says that Escape leaves.
- **Menus of rows:** a right click, the menu key or Shift+F10 on a tab, group, bookmark or history row opens its menu. In
  Chromeless the bar lists the same actions.
- **Width of tabs:** tabs keep their width after a press on a close button, until the pointer leaves the strip.
- **Last tab, last window:** every way to close them asks first while a download is under way. All windows share one
  list of downloads, so a window closes without a question while another one stays open. The question comes in the
  window with the keyboard, and it ends a page's fullscreen.
- **Last tab:** it closes its window as the close button does, so "Reopen closed window" brings the tab back.
- **What is current is in view:** a list of tabs that opens, or whose current tab changes, shows the current one.
- **After a tab closes:** the tab that was in front before it comes back, or else its neighbour on the right. After a
  restart no tab counts as one that was in front before.
- **F6 goes round everywhere:** on the home page and in Settings it moves between the address field and the page's own controls.
- **Drafts:** words that were typed on a new tab and not sent come back with the tab, and more letters go after them.
- **Closed tabs outlive a restart:** the last 60 can be opened again, until the history is cleared. With nothing left,
  Ctrl+Shift+T says so.
- **A known site comes first:** three or more letters that start the name of a bookmarked or visited site choose that
  site, and the search is the second row. A bookmark wins. A visited site counts only by its own name, so
  `paypal.com.other.example` never answers for "paypal". When two sites fit, Enter searches. A number alone stays a search.
- **A tab from the page's menu opens behind,** as one from the middle button does.
- **Another tab puts the bar away:** a key that changes the tab closes the bar and the drawer. A pinned drawer stays
  and gives up the keyboard.
- **A download that a crash stops** is in the list as failed, and its partial file is deleted at the next start.
- **Local connections ask:** a site from the internet asks before it reaches an app on this computer or a device in its
  network. The question names the site and the address, and has three answers: Block, Always allow, Allow this time.
  Block comes first for the keyboard. The answer holds until the page leaves. Settings, Privacy lists the sites that are
  always allowed. No switch allows every site. A privacy window has no "Always allow".
- **The site tag never covers a question** of the page, also when both come with the first page.
- **The site tag shows a lock only for a proven site.** It says "(not loaded)", "(not encrypted)" or "(identity not
  confirmed)" in every other case, comes back when that changes, and turns until the page has said what it is.
- **The drawer tells of downloads:** its Downloads row says how many are under way, or that one failed. A notice that
  opens by itself shows no keys that need the keyboard, only the one that reaches it.
- **Words typed beside the site card** go to the address field, which keeps the page's address while the card is open.
- **What leaves the history:** a page goes when its last visit is older than the range in Settings (1 week, 1 month,
  3 months or 1 year; 3 months at first). A new visit keeps it. A shorter range removes nothing at once: old pages go
  at the next start or once a day, so a wrong click loses nothing.
- **What enters the history:** a page that can be read for 1s, also when it never ends its load. An address that a page adds
  by itself takes the place of its last one, and never of a page that the person opened.
- **Sent addresses stay:** after Enter the field keeps the new address, with a neutral mark until the shell confirms it.
- **Questions after fullscreen:** a question that ends a page's fullscreen takes the keyboard, as any other does.
- **Keys and buttons agree:** Alt+Left and Alt+Right do nothing while their button is off.
- **The menu key works in text fields** of the interface too, and opens their edit menu.
- **The star and the address agree:** the star waits until the page of the shown address has loaded.
- **Privacy windows open clean:** their home page lists no history, downloads or closed tabs of other windows. The menu
  still leads to them.
- **The last address wins:** an address or a link that comes while another page is on its way takes its place at once.
- **Whose address it is:** the field shows an address on its way only when the person asked for it. One that a page
  asked for shows when it answers, so no page can stand under another site's address. A new tab may carry it as its name.
- **Pickers need a press:** a page opens a colour or file picker only after a press in that page, one at a time, and
  never while the keyboard is in the interface.
- **Links for other apps:** a pressed mail, telephone or meeting link asks first, and names the app and the person or
  place. Every other kind leaves the page as it is, and a notice says so.
- **Files that a page saves:** one without a press and ten after a press, also when the page opens a file that cannot
  be shown. A notice says that the rest were stopped.
- **What a press is:** a mouse press, a touch, a screen reader's press, Enter or Space in the page.
- **Questions that a stray key could answer:** a Bluetooth, passkey or other-app question starts on Cancel, and no
  device is chosen in advance.
- **Stopped messages:** a notice says that the page cannot show messages until it loads again.
- **Failed downloads:** the row gives the reason in plain words, and its tip keeps the words of the error. Retry uses the
  same row again. Each row that has ended can leave the list, and its file stays.
- **A download that a page starts:** its notice leaves after 6s in both layouts.
- **Removal is not the first stop:** in Bookmarks, the row that removes the bookmark of this page stands under the list.
- **Rows with buttons:** a row's accessible name leaves out its buttons, and its description lists them.
- **Held keys:** a held Ctrl+W, T, N or Shift+P acts once, and so do Delete on a tab and Enter on a row.
- **Start:** the page and the interface appear together. Until then the window shows the ground of the theme.
- **Automatic theme:** it follows the system, also when the system changes while the window is open.
- **Many pages of history:** the removal of a whole site asks first, and "Keep them" comes first.
- **What the strip would show:** Chromeless says in the site tag that a tab opened behind, or that one waits for an answer.
- **Addresses on their way:** a restart or a reopened window goes on to an address that had not answered yet.
- **The sidebar over a narrow window** opens and closes for that window alone.
  It never covers a page by itself: a window that gets narrow hides it until there is room again.
- **Find in a narrow window:** it closes the sidebar, because the matches lie under it.
- **Saved names:** a finished download carries the name of the file on the disk, also when a number was added.
- **Files:** while a file downloads, the page with its link stays in view and Back does not skip it.
- **Held keys:** Enter and Space that are held down never answer a page dialog.
- **Where Find starts:** at the selection in view, or else at the top of the view. It never sends the reader back to the
  start of the page.
- **Old search words:** Find offers them on another site, but searches only after Enter, because a page can read them.
- **Allow waits:** Allow does nothing in the first 0.7s, so a press meant for something else never allows a request.
- **Typing does not answer:** a question of the page takes no Enter or Space in its first half second, or within a
  second of a letter that was typed at it.
- **Long lists:** draw at most 60 bookmarks at a time. A list of more than 60 tabs starts with the 40 around the current
  one, and grows at both ends. The sidebar adds more while it is scrolled, and the bar has a
  "Show more" row. A list never waits for a scroll that it is too short for.
- **Route colours on a chosen or hovered row:** the marks move towards Text until they reach 3:1 on Active and Hover.
- **A question that waits:** when the bar or a menu holds back a question of the page in front, its tab shows the question
  mark too, in the strip and in every list of tabs. In Chromeless the foot of the drawer also says it.
- **Pinned drawer in a narrow window:** with less than 200px left for the page, the drawer goes over the page and closes
  as an unpinned one does. It is pinned again when the window has room.
- **Search in the tabs (Ctrl+Shift+A):** the open tabs come before the web, in both layouts. A tab with exactly that title
  comes first, and a tab that only its address names comes last.
- **Keyboard after a change:** when a row is removed, renamed or its menu closes, the keyboard goes back to that row or
  to the one that took its place.
- **The keyboard stays with its item:** when a list changes under the keyboard, the focus stays on the same tab, page or
  file, and not on the same place.
- **A bookmark that went:** the list of bookmarks offers the last five again under "Removed", in both layouts, until
  Armature closes. The notice in Classic offers only what went just now.
- **A file that is dropped on a page** opens in a new tab, so that a form on the page is not lost. On a new tab it opens there.
- **Shortcuts on other keyboards:** with Russian, Greek or French keys the place of the key on the keyboard counts.
- **A page that does not answer:** 8s after a key, a press or a reload without an answer, the tab asks "Wait" or "Stop page",
  and starts on Wait. The question goes when the page answers. A stopped page shows the page for a crash, with words of
  its own. A page that closes gets 10s for its last scripts, and then its process ends.
- **A form is sent again only when the person says so:** the reload of a page that is the direct answer to a form asks "Send the
  form again?", and starts on Cancel. Cancel leaves the page as it is. Back, and the page itself, never send a form again.
- **The end of a privacy session:** when the last privacy window closes, Armature forgets its cookies, storage, cache,
  sign-ins and accepted certificates at once.
- **Cookies and site data** have a button of their own in Settings, Privacy. It asks for two presses, and says afterwards
  what open pages can keep. "Clear history" says that the person stays signed in.
- **Zoom belongs to the site:** each tab of the site has it, and it stays after a restart. "Clear history" forgets it. A
  privacy window keeps its own until it closes. Files and pages of the browser keep the zoom of their tab.
- **A group that is folded with the mouse** keeps its place under the pointer until the pointer leaves the strip.
- **Enter on the address of the page that is shown:** it loads the page again and adds no step to the history.
- **A menu that does not fit:** a double line at its lower edge says that more rows are below.
- **F6 with a notice open:** the key goes to the notice first, and then to the page.
- **Back to a page that must load again:** it shows as a load, with its address and Stop. The page that is left stays
  silent until the other one is there.
  A question that it asks meanwhile gets the answer Cancel, also when the person then stops the load.
  A step the other way takes it back, and a second step the same way skips the page that has not come.
- **F5 while another page is on its way:** an address that was typed is asked for again. In any other case the page that is
  shown loads again, and the other one is dropped.
- **Long way in a list:** Page Up and Page Down go ten rows. Home and End go to the ends while nothing is typed.
- **Delete on a row:** it removes a page from the history and a bookmark, as it closes a tab. The list stays
  open for the next one.
- **Sidebar over the page (narrow window):** it closes when a page or a new tab opens.
- **The bar in a narrow window:** a row keeps its title and its close button, and leaves out its site and its hints.
- **Tabs that come back:** after a restart only the tab in front loads its page. Each other tab keeps its title and icon,
  and loads when it is selected. Until a first page answers, its area shows Ground. Stop keeps the address, and Reload
  tries it again. A new tab whose first page is stopped is a New tab again, and the address waits in its field.
- **A group that comes back:** a reopened tab puts its closed group back where it stood.
- **Color picker:** the field takes a code of three or six digits. For another text it says "Use #rrggbb" and stays open.
- **Only the page in view speaks:** a page that was left, or that another page replaced, can show no message, list or
  picker.
- **Repeated messages:** from a page's second message on, its dialog offers "Stop messages from this page", until the
  page is loaded again. A stop holds for its site only, so the next site in the tab can speak.
- **Close with a download under way:** the bar asks once. The first choice, and Escape, keep the window open.
- **Buttons that change places:** when Cancel becomes "Show in folder", the new button waits 1.5s.
- **Edges of popups:** place them on whole CSS pixels, and cut them out of the interface with the engine's own rounding,
  or a thin edge is lost on a scaled screen.
- **One frame, one change:** a popup shows only when its content is drawn and at its size. Nothing blinks empty.

### Tips

The engine shows no `title` tips, so the interface draws its own in Classic and on its own pages: 12px on Ground
with a Strong Edge, square, 4px from the control, 0.6s after the pointer rests or 0.4s after the keyboard arrives.

### Spinner

The @ mark in one of eight movements. Each load gets one at random, never the same one twice in a row, and every place
that shows the load shows the same movement at the same moment. The colors come from the theme: Text, Accent and
Strong Edge.

- **Light:** a glowing dot travels along the still mark.
- **Coin:** the mark turns around its vertical axis.
- **Comet:** the dot draws the mark and leaves it visible. The full mark rests for a moment and fades out.
- **Burst:** the mark breaks into pieces that fade out, slowly fade in at a distance and join.
- **Gyro:** the a turns on two axes inside the loop and flashes when it faces the light.
- **Motor:** the whole mark turns in eight steps.
- **Coil:** the mark straightens into a wire and winds up again.
- **Current:** pulses of light run along the mark. The Windows installer shows this one on the tile of the app icon.

It replaces a tab's or row's icon at 16px while that tab loads (12px in the site tag). In Classic the @ of the
menu button moves too, at 18px, for the page that is shown and after 0.15s, so a fast page does not make it blink. At these sizes Comet stands in
for Burst, whose pieces are too small to see. A tab that has no page to show yet gets the mark at 160px, in the middle
of the Ground, after 0.4s, so a fast page never shows it. One timer draws all spinners about 16 times each second and
stops when nothing loads. With reduced motion the mark stands still in Accent. No movement flashes more than three
times each second.

## Do's and Don'ts

### Do:

- **Do** keep Classic to its rows: a 40px strip, a 42px toolbar, an optional 30px bookmarks toolbar. In Chromeless,
  draw nothing at rest and show one surface at a time.
- **Do** keep the outer edge of anything drawn over a page square, flat and opaque, with a 1px edge: Strong Edge
  on a Classic popup.
- **Do** take every colour from a token, give a new role a value in all twelve themes, and run the AA gate.
- **Do** build every list from the 30px row and let state be a tonal step: Hover, then Active.
- **Do** set a row's, tab's or chip's background through its one variable so the title's fade matches it.
- **Do** draw icons inline as 16px line drawings with 1.5px round strokes, coloured by the text around them.
- **Do** keep Accent for focus, progress and "on", and draw focus as a 2px outline inside the element.
- **Do** give every function a pointer path and a keyboard path.
- **Do** say "tab group" in Classic and "line" in Chromeless, in sentence case.
- **Do** use the system font, and tabular figures for counts, sizes and shortcuts.
- **Do** keep a control hidden until it matters: downloads after the first transfer, the star on a page that can
  be bookmarked.

### Don't:

- **Don't** write a hex, an `rgb()` or a named colour in a component. A theme changes colour only; it never
  changes a size, a radius or a behaviour.
- **Don't** give Attention to a tab group, a tint or anything that is not asking for attention.
- **Don't** round the outer corners of a surface over a page, shadow it, make it translucent, or dim the page
  behind it.
- **Don't** use a shadow anywhere but the home page, Settings and the board, and never for hover.
- **Don't** animate or ease anything but the spinner. Surfaces appear and leave in one step.
- **Don't** rely on `text-overflow: ellipsis` or a native `placeholder`; this engine draws neither correctly.
- **Don't** load a font, an image or an icon set from outside the file. The policy allows inline style and script
  only; images arrive only as `data:` URLs from the shell.
- **Don't** add a third standing row to Classic, a floating island, or anything standing in Chromeless.
- **Don't** add a second weight step or uppercase, letterspaced labels.
