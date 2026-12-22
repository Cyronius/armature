# Classic desktop comparisons

From the repository root, run `python etc/classic/workflows.py` after a release build. The test
renders the bundled frontend inside the engine with synthetic shell messages and checks tab
search, overflow, selection, drafts, Find, sidebar focus and recovery. It uses temporary profile
data. Run `python etc/classic/recovery.py` for closed-tab field policy and URL checks. Run `python etc/classic/find.py` for literal search, case, Unicode offsets, whole words and wraparound. Run actual window tests separately for input routing and compositor behavior.

## Open the graphical report

```sh
python etc/classic/report.py docs/armature/classic-review --portable docs/armature/classic-review/compare.html
xdg-open docs/armature/classic-review/index.html
```

Use **Visible problems** to browse captures with disrupted content, failed loads or
access gates. These are visual judgments, independent of whether a driver call
succeeded. Append `#sites/round20/visual` to the file URL to start there. Append
`#ux/112` for zoom reset, `#ux/117` for opened links, `#ux/123` for Find, `#ux/126`
for the Python tutorial or `#ux/129` for the 25-tab picker. Round 12 adds
`#ux/133` for reopening Find, `#ux/134` for the tab-only search,
`#ux/136` for closing one tab and `#ux/142` for keyboard focus at 200%.
Round 15 adds `#ux/181` for a blocked claim, `#ux/188` for an edited draft,
`#ux/195` for a cleared page selection and `#ux/200` for detached layout.
Round 16 adds `#ux/202` for duplicate paste, `#ux/206` for the context menu,
`#ux/210` for repeated clicks at the end of a crowded strip, `#ux/213` for
a window switch and `#ux/215` for a confirmation delivered to AT-SPI.
Round 17 adds `#ux/217` through `#ux/219` for expandable Linux accessibility
trees above the pictures. Use F for the Firefox reference. Try `#ux/223` for
Back after undo, `#ux/224` for zoom, `#ux/226` for Find and `#ux/228` for bookmarks.
Round 18 starts at `#ux/229` with form widths. Continue to `#ux/230` for keyboard
focus, `#ux/236` for multiple tabs, `#ux/241` for pinning and `#ux/243` for bookmarks.
Round 19 starts at `#ux/246` for Ctrl+Home and Tab. Try `#ux/247` to reopen
a window, `#ux/249` to compare identical URLs, `#ux/251` to dismiss the tab
menu over Find, `#ux/254` to cancel a bookmark, `#ux/255` to narrow the
sidebar, `#ux/258` to group tabs and `#ux/259` to read the Undo title.
Round 20 starts at `#ux/261` with the pointer on the fourth tab. Step to
`#ux/262` to see where a second click lands. Try `#ux/264` for bulk close,
`#ux/267` for link colors after undo, `#ux/270` for address focus,
`#ux/273` for bookmark search and `#ux/275` for zoom during Find.
Round 21 starts at `#ux/280` for the background tab menu. Compare order
after closing a parent at `#ux/285`, deep tabs at `#ux/289`, borders at
`#ux/291`, a pending bookmark at `#ux/293` and Find at `#ux/297`.
Choose `round20-has` for the selector trial and `round21` for the desktop default.
Round 22 starts at `#ux/301`. Compare Tab after Back at `#ux/302`, a draft
after closing three tabs at `#ux/305`, reordered links at `#ux/309` and
25 surveys at `#ux/313`. Try `#ux/316` for Undo, `#ux/321` and `#ux/322`
for two clicks on Match case, and `#ux/324` for an unconfirmed bookmark.
Round 23 starts at `#ux/328` with the recovered purchase note. Use
`#ux/332` for captured clicks, `#ux/334` for Escape after a match,
`#ux/339` for Tab at high zoom, `#ux/343` for saving a long filename,
`#ux/344` for editing in the sidebar and `#ux/347` for crowded titles.
Round 24 starts at `#ux/351` with typing after a label click. Try
`#ux/353` for a distant radio option, `#ux/355` for checkbox sizes,
`#ux/359` for scrolling after selecting two tabs, `#ux/362` for Find,
`#ux/365` for a bookmark confirmation, `#ux/368` for matching a month,
`#ux/369` for a crowded strip, `#ux/374` for a local address and
`#ux/378` for shortcut discovery. Compare [two ways of defining a
container](columns.html) at `#ux/380` with and without the experimental
container query preference. Round 25 makes this the desktop default.
Open `#ux/381` to see the shift checklist, `#ux/385` for an expense claim,
`#ux/389` for Find and `#ux/395` to compare the bookmark list while filtering.
Use `#web/12/round24-post-armature/round25-armature` to compare GitLab across releases.
Round 26 starts with Shift+click and Ctrl+L at `#ux/409`. Try `#ux/410`
for editing while closing another tab, `#ux/412` for a match inside a
textarea and `#ux/416` for searching similar titles. Open `#links` for the
sets of repeated focus measurements. The initial comparison uses the
latest matched pair of original and updated Classic visits.
Round 27 starts with the [lost dispatch codes](../../docs/armature/classic-review/index.html#ux/424).
Use `#ux/426` to inspect Find contrast, `#ux/429` for selected text in a page,
`#ux/434` for keyboard focus after undo, `#ux/436` for Ctrl+D in Help
and `#ux/441` for a bookmark removed just before a long search.
Round 28 starts at `#ux/446` with typing over a selected value. Try
`#ux/453` for a missing receipt, `#ux/454` for identical tab titles,
`#ux/455` for copying an address, `#ux/457` for Find, `#ux/460` for
bookmark actions and `#ux/463` for returning to a draft from a reopened tab.
See `#ux/464` for a delivery checklist, `#ux/466` for a long file path,
`#ux/468` for keyboard focus on Reset zoom and `#ux/472` for the last of 24 tabs.
The tracked examples at `#ux/405` and `#ux/406` show project icons and columns.
Use the right menu at `#ux/407` and `#ux/408` to see the second visits
to Bluesky and Trello. The initial images stay selected by default.
Choose `round15-has` to inspect the separate CSS selector experiment.
Open `#timing` to compare Ctrl+Tab medians, 95th percentiles and maxima.
Open `#response` to compare the separate visits without screenshot requests.
Open `#links` to compare the cost of moving focus between two links.
For Round 14, open `#ux/161` for Find in logs, `#ux/166` for Linux paragraph
reading, `#ux/170` for tab search, `#ux/174` for bookmark names, `#ux/176`
for a reopened form or `#ux/177` for control alignment. The captions under
the Linux workflows report observations from an AT-SPI client.
Press **F** to swap the left image between Firefox and the Classic reference
when both exist. Round menus list the visits for the current example,
including failed visits.

To repeat the grid comparison, open `etc/classic/relational-grid.html` in
Firefox and in Classic. Toggle Hall twice. Expect five, four and five distinct
positions. Repeat with `--pref=layout_css_has_selector_enabled=false`
to reproduce the earlier overlap. Keep the two trials separate.

The generated index works offline beside the captures. The optional `compare.html` includes the
images and can be opened alone. Both files are generated locally. Website screenshots and logs
remain local. The branch includes workflow evidence and the site measurement ledger. Under **Browser workflows**, switch either
pane between the initial Classic build, later rounds and Firefox. **Websites** uses matching
numbered entries. Use the arrow keys for cases, + and − to zoom, 1 for native pixels, 0 to fit
and / to filter. Scroll either side to pan the pair. A failed capture retains its original error.

**Review** shows scores and links to specific workflow changes. Choose a round under
**Review details** for each reviewer's findings and the ten heuristic grades. A direct
link like `index.html#review/6` opens that round. **Site results** lists every
site for each complete cohort. Choose Firefox or the original Classic as the reference, then
filter to issues or sort by the latest load or focus time. Click the site name to inspect that
pair. A dash in the scroll column can mean there was no room to scroll. The issue filter counts
explicit failures and missing captures. It cannot judge whether a page looks usable.

## Collect the website cohort

To check the project icons independently, serve this directory locally with
`python -m http.server 18919 --bind 127.0.0.1 --directory etc/classic`.
Open `http://127.0.0.1:18919/icons.html` in Firefox and Classic. Check the
two rendered shapes and the bounds count in each column. The server log
should show an additional request for `icons.svg`. The two columns exercise
both `href` and `xlink:href` on SVG `use` elements.

Linux, Python 3.11+, Pillow with WebP, Firefox and geckodriver are required. The first reference
run used Firefox 162.0.1 and geckodriver 0.36.0. Reserve the network and chosen loopback port on
shared hosts. Run a small slice first, then omit `--sites` to finish the cohort. Use a different
round name for every trial. The collector preserves existing entries, including failures.

```sh
python etc/classic/compare.py /tmp/classic baseline --sites 6 7 8 11 16
python etc/classic/compare.py /tmp/classic baseline
python etc/classic/compare.py /tmp/classic candidate --binary target/release/servoshell
python etc/classic/report.py /tmp/classic
xdg-open /tmp/classic/index.html
```

Add `--sections` on a fresh run to follow a real same-page section link and go back after the
normal measurements. The probe selects the first simple ASCII anchor with a matching element
below the viewport. It records the initial, destination and returned Y offsets. The target
must cause a scroll and Back must restore the original URL and position within two pixels.
Manual restoration, an existing fragment, an unexpected history change or no suitable link
are listed separately. The probe uses fragment navigation without executing click handlers.

Use `--driver PATH` and `--port NUMBER` for non-default installations. Only use `--baseline`
to match the desktop preferences of the historical release before masking was enabled.
Use `--pre-animations` for rounds 1–4. The desktop defaults include Web Animations from
round 5, `:has()` from round 21 and container queries from round 25.
Add `--pre-has` for standard rounds 5–20 and `--pre-container` for rounds 21–24.
Use `--has-selector` to label an earlier experiment with that feature enabled. Keep experimental and standard runs in separate directories. For a separate delayed capture add `--settle 6` and
choose a fresh run name. The extra six seconds precede the probes and screenshot.
The viewer marks the delay. Keep the original visit for timing comparisons.
The default switches follow `WEB_CHROME_PREFS` in `ports/servoshell/prefs.rs`. Headless WebDriver
measures the content area. Classic controls are covered by the separate desktop review.

The numbered TSV rows are stable. Each trial alternates engine order, launches a fresh temporary
profile with software rendering, requests a 1280 × 800 CSS pixel viewport, polls document
readiness at 120 ms intervals for up to 10 seconds after navigation returns, then waits 650 ms.
WebDriver commands have independent deadlines. Each JSON entry records the observed viewport,
time from navigation request until observed completion in ms if available, process-tree RSS
in MiB, first visible focusable target and response in ms, scroll by 400 px and return within
2 px. RSS counts shared pages more than once. Focus latency includes WebDriver transport and
target discovery. It can include time queued behind a screenshot request that exceeded
the client deadline. The viewer shows the original round trip plus **Page probe** for
the task timed inside the document and **focus()** for just the focus call. See
`focus-timing.tsv` for both clocks alongside capture duration and failure information.
All three measures end before confirming that pixels reached the screen.

To isolate the cost of a queued screenshot, compare two fresh visits.
Set `RUST_BACKTRACE=1` to record a stack if the browser panics.

```sh
python etc/classic/compare.py /tmp/classic-replay captured --sites 19 --sections --memory-limit-mib 4096
python etc/classic/compare.py /tmp/classic-replay direct --sites 19 --sections --memory-limit-mib 4096 --skip-capture
```

Compare `response` and `pageMs` in each `19-armature.json`. A direct
visit has no image. Keep it separate from the historical comparisons.
The [Round 22 replays](../../docs/armature/classic-review/round22-replays.tsv)
include the original visits, two captures per build on site 19, one
direct visit per build and the final recheck of sites 9, 19 and 26.

For a bounded repeat, add `--memory-limit-mib 4096` on both builds. The runner samples
the driver process tree every 250 ms, records the largest sample and stops that
attempt when a sample exceeds the limit. The process can exceed the threshold
between samples. A stopped visit stays in the ledger. Keep it separate from a driver
timeout and avoid retrying an unbounded desktop visit after a memory stop.

For an isolated preload comparison, run
`python etc/classic/media.py /path/to/previous/servoshell target/release/servoshell`
on Linux with ffmpeg and libvpx installed. This generates one 12-second, 640 × 360
WebM test pattern, loads it without pressing Play and waits six seconds per process.
The first-frame column times the observed loadeddata event from process creation.
Peak memory here is the browser process's Linux high-water mark. It is distinct
from the sampled driver process tree on live sites.

To investigate queuing, repeat selected sites in a fresh run directory with
`--skip-capture`. The viewer excludes such diagnostic directories from its image selectors.
Keep those timings separate. Regular comparisons always request images. PNGs are original captures. WebP files
are viewer previews. Browser logs and temporary profiles do not belong in the repository.

Treat a focusable anti-bot gate, empty app or consent prompt as a failed site journey. Inspect
the pictures before drawing conclusions. Focus and scroll are comparable probes across all
50 sites. They cannot establish successful playback, shopping, editing or sign-in. Keep all
attempts, including errors, and repeat questionable runs under quiet conditions before
attributing a timing difference to an engine change.

### Separate page interaction from screenshot delays

Repeat the same site list with `--skip-capture` in new directories. Keep
the original visual runs. A driver can still be processing a screenshot
after the client stops waiting, so the next command can include several
seconds of queue time. This diagnostic omits that request. It also
starts the probe sooner, which can affect dynamic pages. The two
procedures answer different questions.

```sh
python etc/classic/compare.py /tmp/visits interaction-initial --binary "$initial" --baseline --skip-capture --sections --memory-limit-mib 4096
python etc/classic/compare.py /tmp/visits interaction-current --binary target/release/servoshell --skip-capture --sections --memory-limit-mib 4096
python etc/classic/interaction.py docs/armature/classic-review/interaction.tsv \
    "Initial=/tmp/visits/interaction-initial" "Current=/tmp/visits/interaction-current"
python etc/classic/report.py docs/armature/classic-review
```

Set `initial` to the initial Classic release executable. Use the same
Firefox and geckodriver for both runs. The exporter checks each site
and retains failures. Add further `label=directory` arguments in
chronological order to include more runs. The viewer defaults to the
earliest and latest Classic visits. Each median uses only sites with
both values. Focus counts include the full cohort. A short page can
lack a scroll opportunity, and a verification page can still have a
focusable button. Inspect the visual comparisons as well.

### Move focus between links

Use two completed visual run directories and the matching executables.
The collector checks the file hashes, reuses each run's preference list
and rotates the order of the three browsers. Use a separate destination
for each experiment. The export requires all 150 visits, including failures.

```sh
python etc/classic/transitions.py /tmp/moves /tmp/classic/transitions.tsv \
    --before Original "$initial" /tmp/classic/baseline \
    --after Current target/release/servoshell /tmp/classic/candidate
python etc/classic/report.py /tmp/classic
```

The probe visits each page without capturing a screenshot and looks for
two visible links with unobstructed centers among the first 200 links.
It alternates focus 14 times without following the links. Each sample
includes a synchronous read of the element's width. All 14 changes must
succeed. The per-site mean omits two warmups. Compare the median of those
means on sites with identical link fingerprints (host, path and text).
The TSV retains the times, unsuccessful visits and the separate first
focus command. The probe ends before painting and excludes physical
keyboard and display latency. Dynamic content, interstitials, shared
machine load and timer resolution can all affect the comparison.

## Repeat the desktop review

On Linux with Sway, Xwayland, libXtst, grim and a US keyboard layout, collect both sequences
in private temporary profiles. Inspect the frames rather than inferring success from process
exit. Each session has its own display. These runs use software rendering.

```sh
python etc/classic/desktop.py firefox /tmp/classic-windows
python etc/classic/desktop.py target/release/servoshell /tmp/classic-windows
```

Check successive “river” matches after Escape, the zoom reset, hovered destination, background
middle-click, switch, close, reopen and overflow controls. Load `etc/classic/animation-order.html`
in a headed build for the separate 192-event regression. Expect a PASS line in the page.

With `xprop` installed, append `--verify` to either desktop command for a shorter,
self-checking sequence. It verifies a typed field before and after Ctrl+R, wraps Find
to a link with nested text, checks that Escape leaves the user on the same page, then
checks Enter and Back. After following the link, it zooms in, finds section 54,
tabs to a link and resets the zoom. It verifies the focused link's visibility,
then uses Ctrl+Enter to open a background tab. The page checks that a canceled
script click was untrusted and the keyboard click was trusted and retained Ctrl.
Both selector matching and computed styles must stay unvisited. Inspect `opened.png`
for a purple link at the focused section. The local fixture reports the draft
and check results in its title. The
harness reads the X11 window title, records each frame and exits nonzero on mismatch.

For failed website screenshots run
`python etc/classic/capture.py /tmp/classic/candidate --binary target/release/servoshell`.
This captures the page area of a Classic window after eight seconds without waiting for driver screenshot
readiness. It checks the executable hash and passes the driver's preference list to the window.

Add `--timeline 29 49` to collect separate desktop frames at 3, 8, 15, 25 and
40 seconds from launch. These are additional visits. They do not replace any
driver records or feed the measurement tables. Rebuild the viewer and choose
**Compare loading** on a recorded page. **Next frame** advances the right
side, keeping the left image fixed. For the Round 12 experimental IKEA run,
open `#web/29/round12-after-8s/round12-after-25s`.
Keep the original JSON and error. The viewer labels this separate visit. Copy the
numbered run folders beside `workflows.json` to browse everything together. Regenerating
the report there also refreshes `metrics.tsv` when website runs are present. Keep the raw
screenshots, page excerpts, profiles and logs local.

For the console test, run the command below three times with each release on
Linux. Check that the long object string is still printed before comparing
the final elapsed time in milliseconds. Leave the debugger disconnected.

```sh
LIBGL_ALWAYS_SOFTWARE=1 ./target/release/servoshell --headless -x "file://$PWD/etc/classic/console-preview.html" | tail -c 96
```

### Return to an editor after a tab operation

```sh
for mode in handoff pan; do
    python etc/classic/desktop.py firefox "/tmp/firefox-$mode" --"$mode"
    python etc/classic/desktop.py target/release/servoshell "/tmp/classic-$mode" --"$mode"
done
```

Both use [the same shift handoff](handoff.html) with a prefilled editor.
In `--handoff`, check three rows, use Ctrl+End to append a note,
close the tab and reopen it with Ctrl+Shift+T. Classic also tests
its Reopen button, immediate typing and selecting back to a field
boundary. In `--pan`, open twelve background reports, click the
tab strip arrow, continue typing and press Alt+1. Check the page
title and inspect the strip in the first and last screenshots.
The label, row wording and original value are deliberately significant
to recovery. Keep checks for sensitive labels and ambiguous rows in
`recovery.py` alongside these positive cases.

### Check keyboard focus, control sizes and tab selection

Run each mode with Classic and Firefox in separate profiles. The fixtures
use local documents. Inspect the images in addition to checking the log.

```sh
for mode in choices labels radios marks
do
    python etc/classic/desktop.py target/release/servoshell "/tmp/classic-$mode" "--$mode"
    python etc/classic/desktop.py firefox "/tmp/firefox-$mode" "--$mode"
done
```

* [Shipping choices](choices.html) reports checkbox and radio dimensions.
  Click the right edge of the 22 px checkbox, press Space, then select
  Office. The other radio in that column must clear. Compare the final
  column with custom borders separately.
* [Receipt](receipt.html) starts with a separate label for Customer name.
  Click the words, type elm, click Paper copy and press Space. The page
  title reports focus, text, checked controls and the active fragment.
  Check that the disabled option and canceled click stay unchecked and
  the nested link reaches its destination.
* [Delivery](delivery.html) starts on the text of Bike courier. Press
  Down to choose the parcel service without scrolling. Press Down again
  to reach pickup below the price list. Use Down then Up to wrap both
  ways. The title records the selected control, checked state, visibility
  and scroll offset.
* [Business cards](prices.html) opens two quotes in background tabs.
  Switch to Oak, scroll one screen, search for Mint and press Esc.
  Shift-click Elm. Page Down should scroll Oak and Ctrl+W should close
  both quotes. Inspect the scroll offset and focus flag in the tab title.

### Returning to the first control and reopening a window

Append `--boundary` to either desktop command. This copies [the register](register.html)
into the isolated profile directory under two filenames. The title reports only
synthetic test state. Find Garden, open the ninth link, return, then use
Ctrl+Home and Tab. Check the focus ring in `next.png`. Shift+click the first
link, type a note, close the last tab of that window and reopen it with
Ctrl+Shift+N. Check `draft.png` against `reopened.png`. The harness now
requires Classic to transfer keyboard focus itself on all three transitions.
This X display has no window manager. Firefox gets help returning focus to
the surviving window after close. Both browsers must preserve the note, and
Classic must restore its caret.

### Editing with another tab open

Append `--fields` to the desktop command for either browser. Open the
budget behind the quote, type e, close the budget with the middle mouse
button and type q. Repeat with the close button. The test reads the
synthetic input value from the window title. Next it searches for
“shared” in a textarea and “audio” in a single-line field. Check the
screenshots before and after Escape, reopening Find and clearing the
query. For Classic it also counts highlight pixels inside each editor.
Finally drag across the text of both fields. The window title shows which
field has a selection. The first drag starts on the text itself because
Firefox placed the input lower on this fixture than Classic.
Repeat the script-side interaction with
`./mach test-wpt --release _mozilla/input-events/mouse-text-selection-input-text.html`.

### Resuming work and following a stationary pointer

Run the desktop checks on the 1000 × 740 display.

```sh
for check in resume motion purchase capture; do
  python etc/classic/desktop.py ./target/release/servoshell "/tmp/classic-$check" "--$check"
  python etc/classic/desktop.py firefox "/tmp/firefox-$check" "--$check"
done
```

In [Delivery method](capture.html) click the Compare button in the
upper row, the lower row and then the upper one again. The upper row
should receive pointerup, mouseup and click. The lower one cancels
pointerdown. Only pointerup and click should follow. The last press
should behave like the first.

In the [purchase request](purchase.html) append `elm 270`, open
both quotes in background tabs and put the caret before the last digit.
Undo Ctrl+W and then a middle-click close. Reload and type `a` in Classic.
Expect `Office printer elm 27a0`. Compare the validation line, focus ring
and event list after each step. The asterisk marks an untrusted event.
Firefox restores the value without restoring the original caret.

In [Requisitions](requisitions.html), follow the third link by keyboard
and go Back. Tab should reach Reviewed. Select three background tabs,
close the selection and type `n` into the surviving draft. Expect `asnd`
and the original three tabs in order on Ctrl+Shift+T. Use `--boundary`
separately to check that Ctrl+Home still resets sequential navigation.

On the [dispatch board](stationary-pointer.html), hold the pointer above
North depot and press F2. The highlighted link changes to South depot.
F4 reverses the change. Check that each operation fires the mouse and
pointer boundary events once each with no extra movement events. The
two browsers interleave mouse and pointer events differently.

### Tab order and border paint

Run the next two checks on the 1000 × 740 desktop with Pillow installed.

```sh
for check in order edges; do
  python etc/classic/desktop.py ./target/release/servoshell "/tmp/classic-$check" "--$check"
  python etc/classic/desktop.py firefox "/tmp/firefox-$check" "--$check"
done
```

Order reopens the parent of a surviving tab, adds three siblings, closes
the parent twice with an undo between closes, then follows a chain twelve
levels deep. Edges opens `zoom-borders.html` and counts enclosed interiors
in the first three rows. Expect 36 at 150% and 36 at 170% on both browsers.
The count checks for missing edges. Inspect the images for corner shape,
weight and the shaded rows separately.

To measure selector work on a changing list, run

```sh
./target/release/servoshell --headless -x --pref=layout_css_has_selector_enabled=true \
  "file://$PWD/etc/classic/selector-classes.html"
```

The last line must say PASS. Each row reports list size, change, lower
median and p95 in ms for 24 toggles with a layout read after two warmups.
The [recorded trials](../../docs/armature/classic-review/selector-classes.tsv)
alternate build order. A transient class leaves the matching class in place.
Changing the active class affects sibling matches. Selected affects one
entry. The test also changes class order under an exact attribute selector.

### Tab targets, link colors and keyboard focus

Run the following commands from the repository root. The link check uses
Pillow to read Classic's actual pixels. Inspect Firefox's colors separately.

```sh
for check in selection links ownership; do
  python etc/classic/desktop.py ./target/release/servoshell "/tmp/classic-$check" "--$check"
  python etc/classic/desktop.py firefox "/tmp/firefox-$check" "--$check"
done
```

* **Selection** starts with four tabs. Shift+click the fourth title,
  then click exactly the same pixel. It must activate the fourth tab.
  Reset to one tab before opening 23 from it. Select the first three
  and close them. Check that the fourth is active and inspect Undo.
* **Links** opens three links in [a station list](followed-links.html)
  in the background, closes the source, reopens it and reloads. Check
  that only unchanged, followed anchors retain the click cue. The last
  three links were never clicked. The two resolving exactly to the current
  URL should be purple. The one ending in an empty fragment should be blue.
  The title checks the page's view of selectors and styles throughout,
  including for those three links.
* **Ownership** types in [a form](ownership.html), moves the caret left
  and presses Ctrl+L. Read the four flags in the title for document focus,
  `:focus`, `:focus-visible` and `:focus-within`. Classic must resume at
  the same caret after Escape.

### Cost of moving focus

Run [focus-layout.html](focus-layout.html) with each release from the repository root.

```sh
LIBGL_ALWAYS_SOFTWARE=1 target/release/servoshell --headless -x \
  --pref=layout_css_has_selector_enabled=false "file://$PWD/etc/classic/focus-layout.html"
```

Compare with the preference set to true. Alternate builds across three launches
apiece. The fixture measures moving focus between two header links above 0,
500 and 2,000 order rows. It also times an unrelated class toggle and a
geometry read without a change. The tab-separated console rows report size,
operation, median call, following geometry read, total median and worst total
in milliseconds across 24 samples after two warmups. Require DONE and no FAIL.
Keep the individual [run summaries](../../docs/armature/classic-review/focus-layout.tsv).

## Local style measurements

Use the two previous release binaries on the same Linux desktop with software
rendering. For each binary run this command three times, alternating versions.

```sh
LIBGL_ALWAYS_SOFTWARE=1 ./target/release/servoshell --headless -x \
  --pref layout_css_has_selector_enabled=true \
  "file://$PWD/etc/classic/selector-mutations.html"
```

The fixture changes a single badge next to 0, 500 and 2,000 unrelated rows.
It checks styling on the item, its title and the following summary after every
insertion and removal, then forces layout. Each line gives the check result,
row count, lower median and 23rd fastest update of 24 in milliseconds after
two warmups. A run with the preference disabled prints `off` and is useful
only as a performance reference. It cannot pass the styling checks.

Append `?list` to the file URL to test a card that sets its own color.
Its title inherits that color. The summary should stay unchanged.
The large sibling contains equally styled cards, each of which also
uses a relative selector. Repeat the original fixture as a control to
cover a selector that can change the next sibling.

## Recover choices in a delivery checklist

```sh
python etc/classic/desktop.py target/release/servoshell /tmp/receiving --receiving
python etc/classic/desktop.py firefox /tmp/receiving-ff --receiving
python etc/classic/recovery.py target/release/servoshell
```

Check both items, middle-click the gate reference and return with Ctrl+Tab.
Select South gate, close the tab and reopen it with Ctrl+Shift+T. The desktop
test checks the window title for the four control states in document order.
The expected result is 1101. An earlier Classic release returned 1000.

Closed-tab recovery is temporary, local and limited to regular windows. In
the top document the selected option needs a named group, stable order,
distinct choices and the same defaults. Changing another option, opting out
of autocomplete, hiding or disabling an option, or making a new selection
can prevent restoration of the group. Test changed siblings and duplicate
options as well as the successful case. The script must never submit a
form or fire a change event.

## Replace an invoice field and recover a missing receipt

Run the same task with a keyboard in both browsers.

```sh
python etc/classic/desktop.py ./target/release/servoshell /tmp/classic-invoice --invoice
python etc/classic/desktop.py firefox /tmp/firefox-invoice --invoice
```

Open the [June invoice](invoice.html). Tab past View receipt to Send to,
Order number, Notes and Account. The first two values should be selected.
Notes keeps a caret. Account selects just the digits after the prefix.
The page records the range visible to its focus handler in the title.
Shift+Tab three times and type `r`. The company should now read `r`.
Return to View receipt with Shift+Tab and press Enter. The file is
intentionally missing. In Classic press Enter on Go back. In Firefox
use Alt+Left. Check the returned value and focus in the final screenshot.

For the tab comparison, give two local files the same title and different
filenames. Ctrl+Enter on a focused link opens the second in the background.
Use Ctrl+L, Ctrl+C, Ctrl+Tab twice and check the first address selection.
The matching test in `workflows.js` also changes the background URL to
ensure an old address cannot return over a new destination.

## Recover a note, resume reading and check selected text

Run these on a 1000 × 740 software desktop with Pillow installed.
Each command creates its own disposable profile and screenshot directory.

```sh
for check in dispatch reading contrast; do
  python etc/classic/desktop.py ./target/release/servoshell "/tmp/classic-$check" "--$check"
  python etc/classic/desktop.py firefox "/tmp/firefox-$check" "--$check"
done
CLASSIC_THEME=slate python etc/classic/desktop.py ./target/release/servoshell /tmp/classic-slate --contrast
```

* In [Shift handoff](shift-note.html), append `e44 w38` to the prefilled
  note. Close and immediately reopen the tab. Check the codes and caret.
  The paragraph is the only prompt. Run `python etc/classic/recovery.py`
  for changed prompts, sensitive instructions, another field, a different
  initial value and a newer edit.
* In [Office handbook](handbook.html), find Payroll, press Escape then
  Tab, close and reopen. The orange ring should surround See exceptions.
  Press Tab for Contact payroll and Ctrl+F for the last query. Firefox
  returned to Overview in the recorded run. The test records that divergence.
* In [Workshop access](access.html), Tab three times. Each selection
  requests dark text on a yellow background. The screenshot check looks
  for both colors. Search for `liftx`, Escape and reopen Find. The controls
  use the Daylight or Slate theme colors even on an unsuccessful search.
* To check the bookmark timer, press Ctrl+D, Enter, Ctrl+D, End and Enter.
  Check that Undo removal replaces the previous save confirmation. Open
  Find for 13 seconds. Press Escape and click Undo removal. Check the
  restored title in the bookmark sidebar.

## Rebuild a dense list of links

Run the following command with each release, alternating the order across
three fresh processes per build. Each of seven samples replaces 1,200 links
and reads the container height. This includes parsing, style and synchronous
layout. It does not time network requests or displaying a frame.

```sh
LIBGL_ALWAYS_SOFTWARE=1 target/release/servoshell --headless -x "file://$PWD/etc/classic/link-list.html"
```

For the separate paint check, open the fixture in a window and follow the
third link. Move the pointer away. Both words of the followed link should
be purple while its neighbors stay blue.

### Page boundaries and tab selection

```sh
python etc/classic/desktop.py ./target/release/servoshell /tmp/classic-strip --strip
python etc/classic/desktop.py firefox /tmp/firefox-strip --strip
LIBGL_ALWAYS_SOFTWARE=1 target/release/servoshell --headless -x "file://$PWD/etc/classic/typography.html"
```

The dispatch exercise reads the active element and focus indication from
the window title. Tab and Shift+Tab must cross both ends of the page.
Typing x in Room cancels the next Tab. Backspace releases it. Reserve
creates a frame with its own button. The second half opens three links
and tests selection, close, undo and the original order by tab number.
Firefox can return both tabs in a different order. Retain the title
mismatch and inspect the `undo` screenshot. The final pinning steps use
Classic's menu order. Check `dense` and `queue` at native resolution.

Open `typography.html` in both browsers and compare the writing area
and last digit in each row. The headless checks also change `size`,
`cols` and the font after layout and inspect the full scroll width.

### Visible tab switch timing

Run `python etc/classic/desktop.py ./target/release/servoshell /tmp/classic-time --timing`
or substitute `firefox`. Each run opens two local documents of 500 paragraphs,
performs four warm-up switches, then measures 100 Ctrl+Tab switches. The clock
starts before XTest injects the shortcut and stops when the other document’s
header color appears at (610, 135) in the X11 window. The loop sleeps 2 ms
between samples. Each interval includes event delivery, drawing and polling.
Display scanout and page readiness are outside this measurement.

The printed directory contains both reference screenshots and `switch.tsv`.
Negative trial numbers are warm-ups. A wrong starting color or a two-second
timeout fails the run. Keep the diagnostic image and partial measurements.
Report median and nearest-rank p95 alongside machine load and browser builds.

### Editing and clipboard

Run `python etc/classic/desktop.py ./target/release/servoshell /tmp/classic-history --history`
to exercise recovery one entry back. The fixture types a short note and a temporary
code, opens a log in the background, follows a broken link and closes the error tab.
Ctrl+Shift+T then Alt+Left should restore the note and leave the code blank.
Use `firefox` in place of the binary for the same task. A failed title assertion
leaves the evidence in the session directory.

Run `python etc/classic/desktop.py ./target/release/servoshell /tmp/classic-edit --editing`
with the desktop prerequisites above. Substitute `firefox` for the executable to compare.
The temporary page reports the textarea value and selection through the window title.
Check every step from double paste through undo, redo, a canceled undo, retry,
cut and restoration of the selection, grouped typing, a branched edit and a
script reset. The page uses F2, F8 and F4 to stage cancellation, selection
and a script update. The screenshots show the input event log as well.

For event types, multiline UTF-16 offsets, readonly behavior and input type changes
run `./mach test-wpt --release _mozilla/input-events/text-control-history.html`.
For a pointer check paste twice into a note, right-click the editor, choose Undo,
open the menu again and choose Redo. Check both the current value and the
enabled commands. Each live control keeps at most 100 undo and redo operations
and 1 MiB of inserted and removed text across both stacks.

### Keyboard focus through Linux accessibility

Use a desktop Linux build, the Sway/XWayland tools required by `desktop.py`,
the system Python with PyGObject and Atspi 2.0, `dbus-run-session`, `gdbus`
and the AT-SPI registry daemon. The helper uses the Arch Linux service
paths. Run one browser at a time from the repository root.

```sh
python etc/classic/accessibility.py firefox /tmp/ff-focus
python etc/classic/accessibility.py ./target/release/servoshell /tmp/classic-focus
```

The test enables `org.a11y.Status.IsEnabled` on a private bus with a temporary
configuration. It types `lockx`, corrects it to `lock`, follows Staff lockers,
reads the tag number from a paragraph through AT-SPI Text, goes Back, submits
the empty field, types the number and moves to Record. The label is separate
from its input. Classic should announce the destination and return titles,
then the required field error. The test measures focus, text insertion and status
events. Classic should announce “No matches” then “1 of 1”. Firefox can send
its own wording through a text change. The test requests the Record action via
AT-SPI and checks that the window title changes to `Recorded 25`. An accepted
action alone is insufficient. It also opens and closes a tab.
The first Tab should announce Entrance before Find opens. The harness moves X
focus away and back while the document link is focused. The browser must survive
the switch and the plain `output` must announce “Key tag accepted” on submission.
The helper walks the tree separately from the event listener. In Classic it
checks the named page, tab list, toolbar, address field, menu and Find controls.
`details.tsv` and `find.tsv` record the traversed roles and names.
The screenshots are stored in the displayed session directory. The focus
assertions exercise both the toolbar and the page. This checks the platform
events available to assistive technology. Spoken output, virtual cursor
navigation and actions other than a click need separate testing.
