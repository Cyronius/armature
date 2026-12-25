# Armature: accessibility

How Armature tells screen readers about pages and about its own interface, and what is still missing. Other areas are
listed in [the index](README.md).

## How it works

- The system asks for the accessibility tree of a window through AccessKit (UI Automation on Windows, AT-SPI on Linux,
  NSAccessibility on macOS). Nothing is built before that, so a person without such a tool pays nothing. The pref
  `accessibility_enabled` is on by default.
- Layout builds one tree for each document (`components/layout/accessibility/`):
  - `accessibility_tree.rs` keeps the nodes and sends only those that changed.
  - `accessibility_node.rs` holds one node: its role, name, states, value and bounds.
  - `semantics.rs` maps elements and ARIA attributes to roles and states.
  - `name.rs` computes names and descriptions (accname).
- Script marks the elements whose attributes or states changed, for example `aria-expanded` or a checked box. A name
  that comes from another element (`aria-labelledby`, `<label>`) follows the text of that element.
- `WebView` adds a scroll view on top, and the shell places it in the tree of its window
  (`ports/servoshell/desktop/gui.rs`). The interface (`chrome.html`) is a page too, so it uses the same path. Tabs
  behind the page in front, and a page that the interface covers, are hidden from the tree.
- Each window switches its own tree on. The focus is in the interface or in the page, wherever the keyboard is.
- A layout query from a script can change the layout before the next frame. Layout remembers that, and updates the
  bounds and the hidden states with the next frame.
- Actions from the tool (press, focus, scroll into view) go to the document through
  `Servo::forward_accessibility_action`.

## Embedders

`WebView::set_accessibility_active`, `WebViewDelegate::notify_accessibility_tree_update` and
`Servo::forward_accessibility_action` are the whole API. Place the returned tree before you send updates, and do not
send updates of a view that is gone: AccessKit panics on a tree without a place.

## What has not been done

- A frame has a node with a name, but not the content of its document.
- Text has no positions for single characters, so a tool reads a text field as a whole. The cursor and the selection
  are sent for the first line only.
- A tool cannot type a value, move a slider, or open a list directly. It presses the control, then uses the keyboard.
- Text nodes and `display: contents` elements have no bounds of their own.
- Generated content (`::before`, `::after`) is not in names.
- `aria-owns` has no effect, and a `<title>` inside an SVG shape does not name it.
- A role that changes to `none` changes the parts of that list or table only when they change too.

## Limits of AccessKit

- Windows does not hear whether a button or a list is open: the adapter does not support that state. It also refuses to
  press such a node, so the shell leaves the state out on Windows.
- The search for the next element stops at a hidden node that follows an empty one. Layout marks empty nodes as hidden
  to avoid that.
- A root node that changes loses its place in the window, unless the update has the tree too. Layout sends both.
