# Armature: how the conformance numbers were measured

## 22 December 2026 keyboard entry and navigation approval

Tab and Shift+Tab into a populated text, URL, search, telephone or
password input now select the full value before dispatching focus events.
A focus listener can set a more specific range. The new behavior leaves pointer focus, script
focus, window reactivation and textareas alone.
The [desktop invoice test](../../etc/classic/README.md#replace-an-invoice-field-and-recover-a-missing-receipt)
compares those keyboard selections with Firefox 162.0.2 and checks the
result of replacing the company name.

Navigation approval now identifies requests targeting the active
top-level document. Classic can queue a snapshot on the same channel
before approval. The old approach first asked for one after the load
started, which could be too late on local pages. A prepared snapshot
expires after five seconds unless the pending load uses the same
destination, outgoing page, history position and tab. Undo still
requires a matching previous entry and the regular-window policy.
The embedding test denies both an iframe navigation and a main
navigation and checks their target flags.

Compare the Round 27 release `a005cfddf878` with `03f2b6dc392b`
using `./mach test-wpt --release --processes 3 --log-raw <log> <paths>`
and the Linux software renderer. Use the
[320 focus and input IDs](#22-december-2026-stationary-hover-and-history-focus),
the [selection directories](#22-december-2026-selection-in-text-controls)
and the same 363 navigation and rendering IDs used in Round 27.
Each ID has equal weight using its subtest fraction or file verdict.
[Firefox 161.0][timing-firefox-report] covers all public IDs in the table.

| Group | IDs | Before | After | Firefox |
|---|---:|---:|---:|---:|
| `focus` | 43 | 98.84% | 97.67% | 90.70% |
| `html/interaction/focus` | 208 | 80.94% | 80.94% | 55.19% |
| `_mozilla/input-events` | 41 | 95.12% | 95.12% | — |
| `selection` | 192 | 80.91% | 80.91% | 94.18% |
| `html/semantics/forms/textfieldselection` | 20 | 100.00% | 100.00% | 98.99% |

Of 1,320 focus outcomes only the different-site case of
`focus/iframe-activeelement-after-focusing-out-iframes.html` changed,
from pass to fail. Keep that result in the table. During development
both cases of this file passed. A subtest of
`focus/focus-event-after-switching-iframes.sub.html` failed then,
as it also did once in three repeats of the old release. Three isolated
runs with the updated selection code passed that file. The input padding
click check varied during development. The copy and paste reference
failed on all six isolated attempts. These results do not warrant
expectation changes. All 35,427 selection records were unchanged.
The 363-file regression group also matched all 4,552 outcomes, including
a pre-existing crash, timeouts and the failing scrollTo-zoom reftest.
No full-suite total changed.

## 22 December 2026 selected text and current-document links

The display list now uses the foreground of the selection pseudo-element
as well as its background. Paint selected and unselected pixels separately
so a transparent foreground cannot reveal a second copy of the letters.
Use the existing visited color restrictions on both colors.
At href assignment and adoption, compare the resolved anchor URL with
its own document URL, including any fragment. A match does not require
a lookup of other visits. The link cue is for painting. Script-visible
style, :link, :visited and geometry stay independent of the cue.

Use `./mach test-wpt --release --processes 3 --log-raw <log> <paths>`
on the Linux software renderer. Compare the pushed Round 26 release
`2b5ee367984b` with `76203dfca0e0` after both engine changes. IDs include
variants. Each has weight one, scoring the fraction of subtests passed
or the file verdict when there are no subtests.
[Firefox 161.0][timing-firefox-report] had every ID below.

| Scope | IDs | Before | After | Firefox |
|---|---:|---:|---:|---:|
| `css/css-pseudo` | 354 | 53.63% | 54.48% | 68.60% |
| [Visited selectors](#21-december-2026-classic-link-paint-and-zoom) | 9 | 88.89% | 100.00% | 88.89% |
| `html/semantics/text-level-semantics/the-a-element` | 8 | 87.50% | 87.50% | 100.00% |
| `html/semantics/links/links-created-by-a-and-area-elements` | 16 | 97.19% | 97.19% | 100.00% |
| `html/semantics/links/following-hyperlinks` | 2 | 100.00% | 100.00% | 100.00% |

Three changes in 1,215 pseudo-element outcomes were passes in
`selection-input-011.html`, `selection-textarea-011.html` and
`selection-contenteditable-011.html`. The unexpected failure in
`backdrop-animate-002.html` occurred on both builds. With
`css/selectors/has-visited.html` added to the other four groups, one
of 258 records changed. `is-where-visited.html` now passes.
That file accounts for the sole change in the overlapping 363-file
navigation group (4,552 outcomes). The existing unexpected failure in
`css/cssom-view/scrollTo-zoom.html` remains.

**Development regression.** After just the text change, on
`e5bb89d5445d`, two previously passing reftests
(`selection-link-001.html` and `selection-link-002.html`) failed.
Both tests compare an anchor pointing at the document itself and a
link to a fragment. Previously the foreground color was ignored on
both sides of the comparison, even in the reference. The current URL
check and visited paint path fixed both without modifying the tests.

On `a005cfddf878` after further Classic bookmark changes, repeat the
five pseudo-element files above plus `css/selectors/is-where-visited.html`
and `css/selectors/visited-inheritance.html` three times. All 21 passed.
`./mach update-wpt` on just that raw log removed four FAIL files.
Running the seven again after recording gave seven expected passes.
No upstream executable was available locally.

The [same two selection directories and input group](#22-december-2026-selection-in-text-controls)
matched all 35,427 selection records and 1,319 of 1,320 focus records.
The HTML focus result remains 80.94% on 208 IDs against Firefox's 55.19%.
One of the two intermittent iframe subtests passed in the 43-file focus
group, moving it from 97.67% to 98.84% against Firefox's 90.70%.
The identical Round 26 rebuild had passed both. This is test variability.
The whole-suite figure still refers to the last full run.

The [desktop checks](../../etc/classic/README.md#recover-a-note-resume-reading-and-check-selected-text)
measure actual colors, partial selections, keyboard focus and reading
position. They use Firefox 162.0.2. CSS shadows, text decorations and
selection geometry in vertical and bidirectional text need separate work.

## 22 December 2026 selection in text controls

The change lets the browser show a Find result while the toolbar has
focus. It uses the value's text run in the control's shadow tree.
The public DOM selection and the control's own selection remain distinct.

Run `./mach test-wpt --release --processes 3 selection html/semantics/forms/textfieldselection`.
On the Linux software renderer, the pre-change release `789045bf2442`
and the release with the updated engine `2b5ee367984b` produced
identical results for all 35,427 records across 212 IDs. Each ID
contributes its share of passing subtests, or the overall file result
if there are none. The [Firefox 161.0 report][timing-firefox-report]
contains all 212 IDs. Desktop checks use Firefox 162.0.2.

| Selection | IDs | Before | After | Firefox |
|---|---:|---:|---:|---:|
| `selection` | 192 | 80.91% | 80.91% | 94.18% |
| `html/semantics/forms/textfieldselection` | 20 | 100.00% | 100.00% | 98.99% |

The Selection API row now includes the directory, expanding the earlier
four-file sample. In the two selection directories, the 278 failing subtests, one subtest timeout, three
unrun subtests, three file timeouts and one file error occurred on both
builds. Keep the existing expectations. In particular,
`selection/stringifier_editable_element.tentative.html` still times out.

Check browser paint separately with [the desktop field workflow](../../etc/classic/README.md#editing-with-another-tab-open).
The browser must highlight both a textarea and an input, remove the
highlight on Escape, restore it on reopening Find and clear it with an
empty query. A script-only selection check cannot distinguish these states.

The [focus and input set](#22-december-2026-stationary-hover-and-history-focus)
uses the same 320 IDs as before. The 43 root focus IDs measured
97.67% against 90.70% on Firefox. The change from the earlier 98.84% is the intermittent iframe test described [in the pointer capture notes](#22-december-2026-mouse-release-and-pointer-capture). The 208 HTML focus IDs measured
80.94% against 55.19%. The 363-file group covers focus styles,
navigation and keyboard behavior. All 1,320 focus and 4,552 browser outcomes matched the pushed Round 25. Whole-suite totals still use the last
full measurement.

**Development regression.** On the first implementation
(`ea1da995871b`) a drag in
`_mozilla/input-events/mouse-text-selection-input-text.html` crashed
during layout. Two isolated repeats on `febe7142c1f5` both reproduced
it. The script thread tried to read the editor to find a paint target
while updating the selection for a mouse move. The new release retains
the target outside the editor. Four repetitions of that file with
`mouse-text-selection-textarea-001.html` and
`mouse-text-selection-textarea-002.html` under the same directory
passed all 24 subtests and 12 file checks. No expectations changed.

## 22 December 2026 container shorthand and project columns

Use the same Linux host, software rendering and three WPT workers. Release
SHA-256 prefixes are `f785f0f30df1` before the parser change and
`efd7db674c5a` after it, at Stylo revision `57830fa374a`. Each file
contributes the fraction of its subtests that pass, or its file status
when it has no subtests. The [Firefox 161.0 report][timing-firefox-report]
has results for all 320 IDs. The UI comparison uses Firefox 162.0.2.

| Selection | IDs | Before | After | Firefox |
|---|---:|---:|---:|---:|
| CSS Conditional container queries | 320 | 72.39% | 73.74% | 76.65% |

```sh
area=css/css-conditional/container-queries
./mach test-wpt --release --processes 3 --log-raw containers.log "$area"
./mach test-wpt --release --processes 2 --repeat 4 --log-raw shorthand.log \
  "$area"/comma-separated-skip-invalid.html \
  "$area"/container-computed.html \
  "$area"/container-for-shadow-dom.html \
  "$area"/container-parsing.html \
  "$area"/container-selection.html \
  "$area"/multiple-size-containers-comma-separated-queries.html \
  "$area"/scroll-state/multiple-scroll-state-containers-comma-separated-queries.html
```

Of 1,784 file and subtest outcomes, 57 went from FAIL to PASS and
none went backwards. The three timeouts remained. All 116 outcomes
in the seven-file subset agreed across all four repetitions on each
release. The new parser yielded 108 PASS, seven OK and one FAIL
per repeat. `./mach update-wpt shorthand.log` removed 57 resolved
expectations and retained the remaining failure. The two fixed-position
passes already present before this work were outside that update.
The main CSS and whole-suite totals remain tied to the last full run.

WPT already opts in to container queries. To check the browser default
separately, open [the columns fixture](../../etc/classic/columns.html)
in a new Classic window at 1000 × 740. With both declarations the
expected tracks are 584 and 290 px, with a 16 px gap. Check the
explicit opt-out with `--pref=layout_css_container_queries_enabled=false`.

## 22 December 2026 checkbox sizing and radio navigation

Compare release binaries `c96303a395bc` and `f785f0f30df1` (SHA-256
prefixes) with Linux software rendering. Run `./mach test-wpt --release
--processes 3 --log-raw` with each selection below. Scores average the
fraction of passing subtests per ID, falling back to the file status
when no subtests ran. Firefox uses the same IDs from the [Firefox 161.0
report][timing-firefox-report]. Where coverage differs, the last two
columns compare only the shared IDs. Interactive checks used Firefox
162.0.2. The overlapping selections leave the full-suite total unchanged.

| Selection | IDs | Round 23 | Round 24 | Shared IDs | Round 24 shared | Firefox |
|---|---:|---:|---:|---:|---:|---:|
| Checkbox and radio paths | 127 | 91.34% | 95.28% | 124 | 96.77% | 100.00% |
| ↳ CSS | 100 | 95.00% | 98.00% | 100 | 98.00% | 100.00% |
| ↳ Flexbox and grid | 6 | 50.00% | 100.00% | 6 | 100.00% | 100.00% |
| ↳ HTML | 27 | 77.78% | 85.19% | 24 | 91.67% | 100.00% |
| [Checkbox subset](#21-december-2026-checkbox-appearance-and-relational-restyles) | 10 | 70.00% | 80.00% | 10 | 80.00% | 100.00% |
| `html/rendering/widgets` | 89 | 70.38% | 71.53% | 85 | 72.84% | 94.02% |
| ↳ [Form control baselines](#22-december-2026-text-geometry-and-controls) | 3 | 94.70% | 95.45% | 3 | 95.45% | 95.45% |
| ↳ Button layout | 21 | 76.87% | 76.87% | 21 | 76.87% | 96.56% |
| `html/semantics/forms/the-input-element` | 187 | 96.32% | 96.85% | 184 | 96.80% | 92.01% |
| `html/semantics/forms/the-label-element` | 16 | 100.00% | 100.00% | 16 | 100.00% | 94.32% |
| `html/semantics/forms/the-button-element` | 25 | 93.14% | 93.14% | 25 | 93.14% | 94.55% |

Generate the checkbox and radio selection from the repository root.

```sh
git ls-files tests/wpt/tests | sed 's@^tests/wpt/tests/@@' |
  grep -E '^(css/(css-ui|css-grid|css-flexbox|css-sizing|css-align)|html/(rendering/widgets|semantics/forms/the-input-element))/' |
  grep -E '(checkbox|radio)' | grep -vE '(ref|manual|resources/)' | grep -E '\.(html|xht)$'
```

WPT scheduled 127 of the 128 paths. `input-radio-with-width-attribute.html`
has no scheduled test. The three checkbox switch cases have no Firefox
reference. The RTL case passed and the others failed on both builds.
The original shared scores were 92.74% for the combined selection,
83.33% for its HTML rows, 71.63% for all widgets and 96.26% for all
inputs. Of 197 results in the checkbox and radio run, five changed
from failure to pass. The widgets and inputs run also gained five of
2,963 results. Two gains overlap. All 322 results in the label and
button run stayed unchanged, including the expectation mismatch in
`controls-inside-link-activation.tentative.html`.

Repeat these six IDs four times with two workers on each build.

```sh
./mach test-wpt --release --processes 2 --repeat 4 --log-raw choices.log \
  css/css-flexbox/stretch-flex-item-checkbox-input.html \
  css/css-flexbox/stretch-flex-item-radio-input.html \
  css/css-grid/stretch-grid-item-radio-input.html \
  html/rendering/widgets/input-checkbox-zero-size.html \
  html/rendering/widgets/baseline-alignment-and-overflow.tentative.html \
  html/semantics/forms/the-input-element/radio-focused-and-scrolled-into-view.html
```

All 139 outcomes agreed across repetitions on each build. Passing
results including OK rose from 113 to 121. The baseline test gained
three checkbox subtests. The radio scroll test previously finished
with scrollTop zero despite an older timeout expectation. Run
`./mach update-wpt` on the verified results for those six IDs.
All six ran as expected after the update. No upstream build was available.

The default desktop configuration still draws marks in some custom
controls. The WPT configuration enables experimental appearance and
accent color preferences. Check the [desktop fixtures](../../etc/classic/README.md#check-keyboard-focus-control-sizes-and-tab-selection)
as well as the scores. Clicking label text and then typing failed on
the previous release despite full marks in the HTML label selection.

The [broader regression selections](classic-usability.md) gained one
zero-sized checkbox result across 363 files and 4,552 outcomes. All
1,320 outcomes in the 320-file focus and navigation run matched
Round 23. Both comparisons use the same two release binaries.

## 22 December 2026 mouse release and pointer capture

Compare release binaries `97c3f1d39c19` and `c96303a395bc` (SHA-256
prefixes), Linux software rendering, `./mach test-wpt --release
--processes 2 --log-raw`. Average the passing proportion of each ID's
subtests, falling back to file status for IDs without subtests. The
Firefox 161.0 [comparison report][timing-firefox-report] covers the
same IDs. Firefox 162.0.2 supplied the interactive comparisons. These
runs overlap and leave the last full-suite total unchanged.

| Selection | IDs | Round 22 | Round 23 | Firefox |
|---|---:|---:|---:|---:|
| Pointer events | 113 | 63.66% | 64.86% | 83.49% |
| ↳ Previous boundary, hover and capture selection | 78 | 70.62% | 71.71% | 84.42% |
| ↳ Stationary pointer | 6 | 83.33% | 83.33% | 100.00% |
| ↳ Click during parent capture | 5 | 78.35% | 92.06% | 94.92% |
| ↳ Mouse variants of parent capture | 2 | 65.71% | 100.00% | 100.00% |
| CSS hover selectors | 4 | 100.00% | 100.00% | 75.00% |
| Combined | 117 | 64.91% | 66.06% | 83.20% |

Generate the 82 paths from `tests/wpt/tests` in Bash.

```bash
printf '%s\n' pointerevents/*{boundary,hover,capture,no_pointer_movement,click,mouse,compat}*.html \
  pointerevents/compat/*.html css/selectors/*hover*.html | grep -Ev 'manual|ref' | sort -u
```

Across 117 test results and 385 subtests, 11 failures became passes,
with no other changes. For both releases repeat
`pointerevents/pointerevent_{click_during_capture,click_during_parent_capture,suppress_compat_events_on_click,suppress_compat_events_on_drag_mouse}.html`
with `--repeat 4`. The nine IDs and 88 subtests agreed on all four runs.
Passes rose from 62 to 73 of 88. Mouse release and click now reach the
capture target on both the main page and an iframe. Six touch failures
remain in parent capture. Existing expectation mismatches on touch and
on disconnected capture were left alone. Run `./mach update-wpt` on
the five improved IDs and remove empty sections. No upstream build
was available.

In the [320-file selection](#22-december-2026-stationary-hover-and-history-focus)
one of 1,320 outcomes changed. Root `focus` rose from 97.67% to
98.84% (43 IDs, Firefox 90.70%). In four additional runs of
`focus/iframe-activeelement-after-focusing-out-iframes.html`, the
different-site iframe subtest passed zero times on the old binary
and once on the new one. Treat the first-run change as variable.
Expectations stay unchanged. The 208 HTML focus IDs remained at
80.94% (Firefox 55.19%). The 363-file selection produced the same
4,552 outcomes including the prior `scrollTo-zoom.html` mismatch.
Both selections ran with three workers on the new build. The
363-file run reported leaked semaphores after completing.

## 22 December 2026 stationary hover and history focus

Compare Linux release SHA-256 prefixes `f9bcc3f4c2d4` and `97c3f1d39c19`
with software rendering. Use `./mach test-wpt --release --processes 2 --log-raw`.
Average each test ID's passing fraction, using the test status for files
without subtests. Firefox uses the exact IDs from the [Firefox 161.0
report][timing-firefox-report]. The interactive sessions separately used
Firefox 162.0.2. These selections overlap and do not change whole-suite
totals.

| Selection | Files | Round 21 | Round 22 | Firefox |
|---|---:|---:|---:|---:|
| Pointer boundary, hover and capture | 78 | 61.43% | 70.62% | 84.42% |
| ↳ No pointer movement | 6 | 22.22% | 83.33% | 100.00% |
| Hover selectors | 4 | 25.00% | 100.00% | 75.00% |
| Combined hover and pointer run | 82 | 59.66% | 72.05% | 83.96% |
| `html/browsers/browsing-the-web/back-forward-cache/focus.html` | 1 | 0.00% | 100.00% | 0.00% |
| `focus`, first run | 43 | 97.09% | 97.67% | 90.70% |
| `html/interaction/focus` | 208 | 80.94% | 80.94% | 55.19% |
| ↳ [keyboard subset](#22-december-2026-documents-and-keyboard-interaction) | 11 | 90.91% | 90.91% | 100.00% |
| `html/browsers/browsing-the-web/scroll-to-fragid` | 25 | 77.33% | 77.33% | 88.00% |
| Keyboard overscroll pair | 2 | 16.67% | 16.67% | 8.33% |
| `css/css-overflow/keyboard-scroll.html` | 1 | 0.00% | 0.00% | 100.00% |
| `_mozilla/input-events` | 41 | 95.12% | 95.12% | — |

For the combined run, select the following paths relative to
`tests/wpt/tests`. Query variants count separately.

```bash
printf '%s\n' pointerevents/*{boundary,hover,capture,no_pointer_movement}*.html \
  css/selectors/*hover*.html | grep -Ev 'manual|ref' | sort -u
```

Of 371 outcomes, 29 failures, a timeout and a previously unreached
subtest now pass. One harness timeout became OK. No pass was lost.
The earlier two builds failed the disconnected capture case. In the
final build lostpointercapture precedes the new boundary events.
Repeat the changed files plus `pointerevent_click_during_parent_capture.html`
and `pointerevent_lostpointercapture_for_disconnected_node.html` with
`--repeat 4`. The 129 outcomes from 18 IDs were stable in all four runs
on each build. Repeat the history focus case separately. Its subtest
passed zero of four then four of four. Update expectations with
`./mach update-wpt` on the changed IDs. The prior build was available
for all comparisons. No upstream binary was available.

For the [320-file selection](#22-december-2026-counter-layout-and-keyboard-scrolling)
use the first Round 21 run from `fa05d46965d6` and the new release.
Of 1,320 outcomes, one subtest changed from fail to pass in
`focus-event-after-switching-iframes.sub.html`. The prior README showed
98.84% for a separate repeat of `focus`. The [earlier repeats](#22-december-2026-borders-and-selector-changes)
show the variation in these two iframe tests. Keep the current run and
leave their expectations alone.

## 22 December 2026 borders and selector changes

Compare Linux releases `2c25615606f2` and `fa05d46965d6` (SHA-256
prefixes). A final Classic tab ordering adjustment produced
`f9bcc3f4c2d4`, used for the repeat focus and desktop checks.
Use `./mach test-wpt --release --processes 2 --log-raw` with the paths
below and software rendering. WPT already enables relational selectors.
Average each file's passing fraction or its single result, comparing
exact test IDs from [Firefox 161.0][timing-firefox-report]. Rows
overlap. The last full-suite run and top-level CSS and HTML rows stand.

| Selection | Files | Round 20 | Round 21 | Firefox |
|---|---:|---:|---:|---:|
| `css/css-backgrounds/border*.html` | 82 | 76.83% | 76.83% | — |
| `css/css-borders/*.html` | 13 | 68.53% | 68.53% | 70.84% |
| Files with `outline` in this set or `css/css-ui/*outline*.html` | 57 | 82.46% | 82.46% | 79.47% |
| [Checkbox subset](#21-december-2026-checkbox-appearance-and-relational-restyles) | 10 | 70.00% | 70.00% | 100.00% |
| `css/selectors/invalidation` | 145 | 86.69% | 86.69% | 96.87% |
| `css/selectors/has-*.html` | 26 | 96.15% | 96.15% | 100.00% |
| `css/selectors/i18n` | 45 | 100.00% | 100.00% | 97.78% |
| `html/interaction/focus` | 208 | 80.94% | 80.94% | 55.19% |
| `focus`, repeat | 43 | 97.67% | 98.84% | 90.70% |

The Firefox report lists all 82 background filenames in `css/css-borders`
instead. Their relocated average is 98.78%. The exact paths are missing.
The first four rows cover 161 files with 339 identical outcomes. See
[the desktop check](../../etc/classic/README.md#tab-order-and-border-paint)
for differences at 150% and 170%. The 363-file run retained all 4,552
outcomes, including the existing unexpected `scrollTo-zoom.html` failure.

The [320-file run](#22-december-2026-counter-layout-and-keyboard-scrolling)
matched 1,317 of 1,320 outcomes. Initial root focus was 100% vs 97.09%.
Eight more runs of the two differing files on each binary gave 32/32
passing subtests on each for `focus-event-after-switching-iframes.sub.html`.
For `iframe-activeelement-after-focusing-out-iframes.html`, same-site
passed 4 then 2 times and different-site passed 2 then 4 times out of
eight. Each build passed six out of sixteen. No expectation changes.
An upstream executable was unavailable.

## 22 December 2026 focus styles and link recovery

Compare release binaries `4852282e4a99` (Round 19) and `2c25615606f2`
(Round 20), identified by SHA-256 prefixes. Use two software WebDriver
processes on Linux and `./mach test-wpt --release --log-raw` with the
paths below. Each file contributes its fraction of passing subtests or
its single result where there are no subtests. All rows have
[Firefox 161.0][timing-firefox-report] results for the same IDs. Subsets
overlap. The 30 November full suite and broad CSS and HTML rows stay fixed.

| Path or selection | Files | Round 19 | Round 20 | Firefox |
|---|---:|---:|---:|---:|
| `css/selectors/*focus*.html` | 79 | 85.37% | 86.64% | 96.20% |
| ↳ `focus-visible-00[1-8].html` | 8 | 73.96% | 73.96% | 87.50% |
| `focus` | 43 | 98.84% | 98.84% | 90.70% |
| `html/interaction/focus` | 208 | 80.94% | 80.94% | 55.19% |
| ↳ [keyboard subset](#22-december-2026-documents-and-keyboard-interaction) | 11 | 90.91% | 90.91% | 100.00% |
| `html/semantics/text-level-semantics/the-a-element` | 8 | 87.50% | 87.50% | 100.00% |
| `html/semantics/links/links-created-by-a-and-area-elements` | 16 | 97.19% | 97.19% | 100.00% |
| `html/semantics/links/following-hyperlinks` | 2 | 100.00% | 100.00% | 100.00% |
| [Visited selectors](#21-december-2026-classic-link-paint-and-zoom) | 9 | 88.89% | 88.89% | 88.89% |
| Same set plus `has-visited.html` | 10 | 90.00% | 90.00% | 90.00% |

The selector run changed one of 299 outcomes. Applying focus to shadow
hosts before their inner element keeps the inner `:focus-within` state.
`focus-within-shadow-001.html` drew the reference rectangle four times
in four direct repeats, after zero of four on the earlier build. Removed
its FAIL expectation and verified it with the 122-file selector and root
focus run. The pre-existing unexpected pass in `focus-within-focus-move.html`
reproduced on both binaries. No separate upstream executable was available.
The link run retained all 258 outcomes. For real clicks, colors and
script-visible results see [the desktop check](../../etc/classic/README.md#tab-targets-link-colors-and-keyboard-focus).

The [320-file keyboard run](#22-december-2026-counter-layout-and-keyboard-scrolling)
matched 1,319 of 1,320 earlier outcomes. The first root focus result was
100.00%. On the final repeat it was 98.84%. Both subtests in
`iframe-activeelement-after-focusing-out-iframes.html` have varied.
Across four extra repeats, same-site passed once before and four times
after. Different-site passed twice before and once after. Keep the
expectations unchanged. The independent 363-file regression selection
matched all 4,552 results from Round 19, including the unexpected
`css/cssom-view/scrollTo-zoom.html` failure.

## 22 December 2026 counter layout and keyboard scrolling

Compare Linux release binaries `b6a987591d66` (Round 18) and
`71b77c807720` (Round 19). A final Classic menu and wheel change
produced `4852282e4a99`. These are SHA-256 prefixes. Use two software
WebDriver processes with both binary arguments pointing to the same
release. Each row uses the mean of per-file passing subtest fractions
or one result per file without subtests. The [Firefox 161.0
reference][timing-firefox-report] covers every standard ID in this table.
The full-suite total and broad CSS and HTML rows still describe 30 November.

| Directory or selection | Files | Round 18 | Round 19 | Firefox |
|---|---:|---:|---:|---:|
| `css/css-lists` | 225 | 76.41% | 76.41% | 99.02% |
| `css/css-counter-styles` | 259 | 85.56% | 85.56% | 95.60% |
| `css/css-content` | 80 | 84.17% | 84.17% | 85.42% |
| `css/CSS2/generated-content` | 226 | 99.56% | 99.56% | 97.35% |
| `css/CSS2/lists` | 156 | 98.08% | 98.08% | 100.00% |
| `focus` | 43 | 98.84% | 98.84% | 90.70% |
| `html/interaction/focus` | 208 | 80.94% | 80.94% | 55.19% |
| ↳ [keyboard subset](#22-december-2026-documents-and-keyboard-interaction) | 11 | 90.91% | 90.91% | 100.00% |
| `html/browsers/browsing-the-web/scroll-to-fragid` | 25 | 77.33% | 77.33% | 88.00% |
| Keyboard overscroll pair | 2 | 16.67% | 16.67% | 8.33% |
| `css/css-overflow/keyboard-scroll.html` | 1 | 0.00% | 0.00% | 100.00% |
| `_mozilla/input-events` | 41 | 95.12% | 95.12% | — |

The first five directories include all 946 files from explicit paths,
including `css-counter-styles` which the suite configuration skips.
All 2,325 file and subtest results matched, including existing failures.
No expectations changed. Each reflow can now skip the document-order
counter walk unless a worker needs a marker, counter or quote. See
[local focus timings](../../etc/classic/README.md#cost-of-moving-focus).

For the 320-file keyboard run, include both `overscroll-behavior-keyboard-scroll.html`
and `overscroll-behavior-keyboard-scroll-child-frame.html` under
`css/css-overscroll-behavior`. The keyboard subset above is part of HTML focus.
The first Round 19 run matched 1,319 of 1,320 outcomes. The root focus
score was 98.26%. In `focus/focus-event-after-switching-iframes.sub.html`
the log sometimes lacked the first frame's blur after switching from a
same-site frame to another site. Ten isolated Round 18 runs passed.
One of five isolated Round 19 runs missed the blur. The identical assertion
also failed in the archived Round 15 run. The test switches frames by
script and click without using Ctrl+Home. The complete final
320-file rerun matched all 1,320 Round 18 outcomes including the
pre-existing keyboard overscroll failures.
The separate 363-file regression run matched all 4,552 file and subtest
results from Round 18. The existing scrollTo-zoom failure remains.

## 22 December 2026 forms, focus and text overflow

Linux release binaries, SHA-256 prefixes `8768278fe8ce` for Round 17 and
`234a632b1afe` for Round 18. Use the same release for WPT and WebDriver
with software rendering, two processes and isolated targets. The last
Classic-only change moves the keyboard indicator to the active tab
during pointer selection. The resulting release is `b6a987591d66`.
Compare the [Firefox 161.0 report][timing-firefox-report] by exact ID.
Each test contributes its passing subtest fraction or one result for a
test without subtests. The whole-suite total remains tied to its full run.

| Scope | IDs | Round 17 | Round 18 | Firefox |
|---|---:|---:|---:|---:|
| `html/semantics/forms/the-input-element` | 187 | 95.25% | 96.32% | 92.01% (184) |
| `html/semantics/forms/the-textarea-element` | 28 | 98.21% | 98.21% | 99.55% |
| `html/rendering/widgets` | 89 | 70.38% | 70.38% | 94.02% (85) |
| ↳ `button-layout` | 21 | 76.87% | 76.87% | 96.56% |
| `html/interaction/focus` | 208 | 80.94% | 80.94% | 55.19% |
| ↳ [keyboard subset](#22-december-2026-documents-and-keyboard-interaction) | 11 | 90.91% | 90.91% | 100.00% |
| `css/css-overflow/text-overflow*.html` | 95 | 38.95% | 41.05% | 83.16% |
| `focus` | 43 | 99.42% (Round 15) | 98.84% | 90.70% |

The nested rows overlap the preceding directory. On the 184 shared
input IDs both releases scored 96.26%. On the 85 shared widget IDs
both scored 71.63%. Firefox has no entries in the report for the two
newly passing editable-link cases. The focus directory includes tentative
focusgroup tests. Its score does not describe traversal into browser
controls. Exercise that through [the desktop test](../../etc/classic/README.md#page-boundaries-and-tab-selection).

* In the 304-file forms and widgets run, `anchor-active-contenteditable.html`
  changed from ERROR to OK and `anchor-contenteditable-navigate.html` from
  CRASH to OK. The trusted click now leaves the insertion point in the
  editor. Both new subtests passed. The existing radio scroll mismatch
  and range timeout remain. Check [actual font widths](classic-review/index.html#ux/229)
  separately at default preferences.
* Pass the `text-overflow*.html` glob relative to the tests root along
  with `html/interaction/focus`. Of 1,141 file and subtest results across
  303 files, the self-painting subtest and editable caret reference
  changed from FAIL to PASS. The separate paint fragments leave the
  original scroll extent and selection intact. WPT already enabled
  ellipsis before this change. Three pre-existing unexpected focus passes
  and the unexpected failure of `anchor-element-focus-ring.html` remain.
* Repeat the preceding 42 accessibility files with
  `--pref accessibility_enabled=true`. All 724 public outcomes matched.
  With the Round 17 fixture counts, nine of ten local files passed.
  The heading mutation still delivers three nodes for one expected.
  The 363-file regression run matched all 4,552 outcomes including the
  existing zoom scroll mismatch and eight focus-visible cases.

Repeat the four changed files alongside the top-level `focus` directory
on both Round 18 releases. The second run includes the eight
`css/selectors/focus-visible-00[1-8].html` files. All 105 shared results
matched between the two runs. The additional 49 focus-visible results
matched Round 17. After removing the four obsolete expectation files,
all four tests ran as expected on the final build.

The top-level focus score fell by 0.58 points from its last recorded
result. The iframe-switch event test gained one of four subtests, but
the same-site activeElement check lost one of two. Isolated Round 17
replay passed all four switch cases and failed both activeElement cases.
Both Round 18 runs passed the different-site case and failed the
same-site case. A [previous investigation](#focus-rerun-history)
found timing-sensitive registration of the popup's focus listener.
Leave the expectations and test harness unchanged. This remains a
reliability gap.

## 22 December 2026 accessible navigation

Compare Round 16 (`02f2abca34f3`) and Round 17 (`8768278fe8ce`). These
are SHA-256 prefixes of Linux release binaries used for both WPT and its
WebDriver endpoint. Use one worker, software rendering and
`--pref accessibility_enabled=true`. Repeat the [32 role and name probes](#22-december-2026-flex-ratios-and-accessibility)
and the ten local `_mozilla/accessibility-tree` files. Use the same per-ID
weighting and [Firefox 161.0 results][timing-firefox-report]. The interactive
comparisons used Firefox 162.0.2.

| Scope | IDs | Round 16 | Round 17 | Firefox |
|---|---:|---:|---:|---:|
| ARIA roles | 24 | 55.60% | 55.60% | 88.43% |
| HTML role mapping | 3 | 53.65% | 53.65% | 75.66% |
| Accessible names | 5 | 0.00% | 0.00% | 95.11% |

All 724 public file and subtest results matched. WebDriver's computed
label command remains unsupported. A separate [Linux comparison](classic-review/index.html#ux/217)
measures actual accessibility traversal. A page with three pairs of
buttons separated by hidden controls exposed one visible button in
Round 16, all six in Round 17 and all six in Firefox.

**Local instrumentation.** Keep every DOM, tree and visible bounds count.
All ten fixtures originally counted descendants of hidden nodes among the
nodes delivered to the platform. After pruning these descendants, nine
previously passing cases failed the first payload-size check. The last
file also stopped there before reaching its old failing assertion.
The hidden head and final script are retained as leaves. The two external
scripts and whitespace inside the head plus the final script's text
account for five omitted nodes. A style element, its text and the extra
whitespace account for three more in the layout-root fixtures.
Update only the initial payload counts. Keep the subsequent mutation
assertions unchanged, including the failure in
`accessibility-update-children-of-heading-change.html`, which still
receives three changed nodes where it expects one.

After `./mach update-manifest`, the ten local files again passed nine
of ten. A new integration test checks the actual visible names, focus,
title change and reappearance of a hidden branch. Run the 41 local
`_mozilla/input-events` files alongside those ten. All 71 editing
subtests passed. The existing copy-paste reference mismatch remained.
With two workers the 363-file regression set repeated all 4,552 results
from Round 16. The existing unexpected zoom scroll failure persisted.
No WPT expectations or full-run aggregates changed.

## 22 December 2026 editing and live feedback

Compare the Round 15 and 16 Linux release builds (SHA-256 prefixes
`85ec521f7e2e` and `02f2abca34f3`). Use software rendering and select the
same binary for WPT and WebDriver. Run one job at a time. The full editing
directory used three workers. Weight each ID equally and average its
passing subtest fraction, using the final file result if there are no
subtests. All public IDs below matched the [Firefox 161.0 report][timing-firefox-report].
The independent desktop checks used Firefox 162.0.2.

| Scope | IDs | Round 15 | Round 16 | Firefox |
|---|---:|---:|---:|---:|
| `editing` | 860 | 51.41% | 51.41% | 89.96% |
| `input-events` | 35 | 36.62% | 36.62% | 69.27% |
| `html/semantics/forms/the-textarea-element` | 28 | 98.21% | 98.21% | 99.55% |
| `html/semantics/forms/the-output-element` | 4 | 100.00% | 100.00% | 100.00% |
| ARIA roles | 24 | 55.60% | 55.60% | 88.43% |
| HTML role mapping | 3 | 53.10% | 53.65% | 75.66% |
| Accessible names | 5 | 0.00% | 0.00% | 95.11% |

**Editing correction.** The README's 99.42% for Editing did not reproduce.
The [historical comparison](#historical-servo-comparison) reported 51.4%.
The new run had 100,951 passing subtests, 15,282 failures, five not run
and one timeout. Across files there were 701 OK, 148 PASS, six ERROR,
four TIMEOUT and one FAIL. Large files contribute many assertions but
have the same weight as a file with a single failure. The two runs returned identical
statuses for all 117,099 file and subtest outcomes.
Keep the last full-suite total and original fork comparison unchanged.

The smaller 71-file run added `editing/run/undo-redo.html`,
`editing/run/undo-redo-after-mutation.html` and the crashtests
`update-dom-during-undoing-in-textarea.html` and
`inserthorizontalrule-in-textarea-in-editor-and-undo-on-error-events.html`
to the three form and input directories above. All 3,505 outcomes
matched. The four editing IDs alone scored 37.68% against Firefox's
100%. Count them only once in the Editing row.

Repeat the [role, name and local checks](#22-december-2026-flex-ratios-and-accessibility).
One of 744 statuses changed. The `el-output` case in `html-aam/roles.html`
passed and passed again on an independent repeat. Remove the obsolete
failure from its existing metadata. Keep these explicit probes separate
from the default suite. The WebDriver computed-label limitation remains.
The ten local accessibility cases still scored 90%.

Run `_mozilla/input-events` separately. The new
`text-control-history.html` checks changed from zero to three passes.
The other 109 results were unchanged. The existing
`input-events-text-input-copy-paste.html` reference mismatch persisted.
For each side of the comparison the captured pixels were identical across
builds. The two sides differed in 836 pixels in rows 15–27. The pasted
text was present. See the [control sizes](classic-review/index.html#ux/216).
No expectation was added. All 4,552 outcomes in the 363-file regression
selection also matched, including the unexpected
`css/cssom-view/scrollTo-zoom.html` failure.

## 22 December 2026 documents and keyboard interaction

Round 15 compared the original Classic executable (`b33dd26be210`), Round 14
(`c6324eaaab7d`) and the new release (`85ec521f7e2e`). These are SHA-256 prefixes.
Use the same binary for both the WPT browser and WebDriver, software rendering,
two processes and one job at a time. Average the pass fraction of each file's
subtests with equal weight per test ID, counting a file without subtests by
its terminal status. Firefox scores come from the [161.0 summary][timing-firefox-report].
The desktop comparisons used Firefox 162.0.2.

| Scope | IDs | Round 14 | Round 15 | Firefox |
|---|---:|---:|---:|---:|
| `domparsing` | 94 | 48.25% | 49.31% | 78.69% (58 IDs) |
| Same DOM Parsing IDs as Firefox | 58 | 71.45% | 73.17% | 78.69% |
| `quirks` | 51 | 85.65% | 85.65% | 81.63% |
| `html/semantics/forms/constraints` | 31 | 93.55% | 93.55% | 87.25% |
| `html/semantics/forms/the-label-element` | 16 | 100.00% | 100.00% | 94.32% |
| Form element validity files | 2 | 100.00% | 100.00% | 100.00% |
| `focus` | 43 | 98.84% | 99.42% | 90.70% |
| Sequential navigation and keyboard focus | 11 | 90.91% | 90.91% | 100.00% |

**Correction to the DOM Parsing row.** The 93.62% previously printed in
the README did not reproduce. On this checkout the original browser,
Round 14 and the first Round 15 candidate all returned the same 3,319
file and subtest statuses. They included 829 passing subtests, 2,388
failures and eight not run. The remaining 94 statuses were for files.
The parser blocking script test ended in ERROR. The pre-existing crash
in `DOMParser-parseFromString-url-base-about.window.html` occurred when
reading the base URI of a detached document created from a srcdoc frame.
Both subtests now pass, including on an isolated repeat. This is the
only changed terminal result. Remove the obsolete CRASH expectation.
Other mismatches in the positional HTML and streaming tests were present
in the original binary. Retain the previous full-suite totals.

**Reproduction.** The two form files match
`html/semantics/forms/the-form-element/*valid*.html`. Below
`html/interaction/focus`, run `sequential-focus-navigation-and-the-tabindex-attribute`
plus `sequential-focus-navigation-after-disabled.html`, `focus-keyboard-js.html`
and both variants of `tab-table-caption.html`. Do not attribute the difference in
the Focus row to a fix. One focus-event subtest went from pass to fail,
and one activeElement subtest went from fail to pass. On four isolated
repeats per binary all 16 focus-event assertions passed in each browser
build. For the same-site and cross-site activeElement checks, the old
build passed two of four each and the new build passed two and three
respectively. No expectation change was made for these varying results.
The existing crash in the constraints infinite backtracking test and
the other 1,138 form outcomes were unchanged.
The separate [accessibility selection](#22-december-2026-flex-ratios-and-accessibility)
covers roles and names, including the unavailable WebDriver computed-label
command. Use [the Linux desktop check](../../etc/classic/README.md#keyboard-focus-through-linux-accessibility)
to test an actual entry name and platform events.

**Local regression tests.** The old release placed a relatively positioned
child 553 CSS pixels too low after parsing a document without a doctype.
A second test left the bottom of a keyboard-focused button at y=238 in
a scrollport ending at y=208. Run `_mozilla/css/detached-parser-layout.html`
and `_mozilla/css/tab-reveals-clipped-control.html`. These tests are separate
from the public WPT scores. Both new tests passed. Firefox also passed the
detached parser test on a local HTTP server.

## 22 December 2026 text geometry and controls

Compare release builds `108ec2091eb0` and `c6324eaaab7d` on Linux using software
rendering. These are SHA-256 prefixes. Supply each binary to both WPT and
WebDriver. Average the subtest pass fraction per file, using the file result
when there are no subtests. The [Firefox 161.0 report][timing-firefox-report]
contains all 210 public IDs below, including query variants. The interactive
comparisons used Firefox 162.0.2.

| Scope | Files | Before | After | Firefox |
|---|---:|---:|---:|---:|
| CSSOM View ranges and client rectangles | 31 | 65.05% | 65.05% | 92.47% |
| Form control baselines | 3 | 71.97% | 94.70% | 95.45% |
| `html/rendering/widgets/button-layout` | 21 | 72.10% | 76.87% | 96.56% |
| `css/css-inline/baseline-source` | 18 | 71.84% | 71.84% | 98.99% |
| `css/css-inline/baseline-shift` | 10 | 50.00% | 50.00% | 100.00% |
| `css/css-inline/alignment-baseline` | 65 | 47.69% | 47.69% | 92.31% |
| `css/css-flexbox/*baseline*.html` | 62 | 65.65% | 65.65% | 100.00% |

Under `css/cssom-view`, take the sorted union of `*[rR]ange*.html` and
`*[cC]lient[Rr]ect*.html` without paths containing `ref` or `support`.
Six subtests on soft hyphens gained passes. The SVG tspan Element check
in `cssom-getBoundingClientRect-003.html` went from pass to fail. It saw
a left edge of 80 instead of 108. In six isolated repeats per binary the
Element check passed six times before and four times after. Its Range check
failed all twelve times. Retain the original run in the table and the existing
SVG expectations. The intermittent Element result cancels the gain in
the file-weighted score. The exact cause remains open.

Under `html/rendering/widgets`, select `baseline-alignment-and-overflow.tentative.html`,
`input-date-baseline.html`, `input-date-baseline-min-height.html` and
`input-date-baseline-print.html` beside the button directory. WPT scheduled
three individual files. Run these and the three CSS Inline directories
with two workers. The 117 files gained 90 control subtests and one scrollable
button reference test, with no losses. The flexbox glob omits reference
files. Its 133 outcomes stayed the same. Repeat the three improved files
before and after updating their expectations. All three ran as expected
afterward, including one already passing collapsed soft-hyphen case.

The new local tests `_mozilla/css/text-range-within-block.html` and
`_mozilla/css/inline-control-baselines.html` changed from 0/4 and 1/5 to
4/4 and 5/5. Firefox passed all nine. A new platform label makes the initial
serialized node count in the partial subtree move test 30 instead of 29.
Traversal, bounds and later mutation counts stayed unchanged. This count
adjustment is separate from the behavioral gains.

The [previous accessibility selection](#22-december-2026-flex-ratios-and-accessibility)
with accessibility enabled repeated all 744 outcomes including the heading
mutation failure. All 4,552 outcomes across the 363 regression files also
repeated. The unexpected `scrollTo-zoom.html` image hash again started
with `ea70877259d9`. These focused runs leave the full-suite total unchanged.

## 22 December 2026 flex ratios and accessibility

Compare release builds `da10687821a7` and `108ec2091eb0` (SHA-256 prefixes)
on Linux with software rendering. Both WPT binaries, including the WebDriver
binary, used the corresponding build. For each file average the pass fraction
of its subtests or use the file result for a test with no subtests. Every
public ID matched the [Firefox 161.0 report][timing-firefox-report]. The
installed Firefox used for interactive checks was 162.0.2.

| Scope | Files | Before | After | Firefox |
|---|---:|---:|---:|---:|
| `css/css-flexbox/*aspect-ratio*.html` | 58 | 93.10% | 94.83% | 96.55% |
| `css/css-sizing/aspect-ratio/*flex*.html` | 58 | 72.41% | 75.86% | 98.28% |
| `wai-aria/role` | 24 | 37.55% | 55.60% | 88.43% |
| `html-aam` role mapping | 3 | 45.32% | 53.10% | 75.66% |
| Accessible names | 5 | 0.00% | 0.00% | 95.11% |

The flex globs omit paths containing `ref` or `support`. Three of 149
outcomes improved, with no losses. After removing their expectations,
`flex-aspect-ratio-content-box-padding-001.html`, `flex-aspect-ratio-003.html`
and `flex-aspect-ratio-020.html` passed again along with the new
`_mozilla/css/flex-column-aspect-ratio-contribution.html`. The local test
improved from 3/7 to 7/7. Firefox passed 7/7 on desktop.

The accessibility run used `--pref accessibility_enabled=true` and one WPT
worker. Use `html-aam/roles.html`, `roles-generic.html` and
`roles-minimum.tentative.html` for role mapping. Names cover
`accname/basic.html` and four HTML files in
`html-aam/accname-computation-by-element/` named `button`,
`input-button-submit-reset`, `inputs-with-placeholders` and
`other-form-elements`. Also run the ten local `_mozilla/accessibility-tree`
tests. Across 42 files the passing subtest count rose from 174 to 272 of
702. ARIA roles gained 84 and HTML role mapping gained 14. No passes
were lost. The local average stayed at 90%. Updating a heading's children
still fails. The name endpoint in WebDriver remains incomplete even where
AT-SPI reports the name to desktop clients. Keep the explicit probes
outside normal coverage separate from the full-suite score.

All 4,552 file and subtest results in the 363-file Round 12 regression
selection repeated unchanged. Only `css/cssom-view/scrollTo-zoom.html`
was unexpected. Its image hash remained `ea70877259d9679354e5006f2b4cd976c22be665`.

## 21 December 2026 language and relational selectors

Round 12 repeated the 318 files from the previous round and added all
45 test IDs in `css/selectors/i18n/`. Linux software rendering, two WPT
workers, release SHA-256 prefix `da10687821a7`, 116.8 seconds. The 363
files include one local test. Each public file contributes the proportion
of its passing subtests, or the file status for tests without subtests.
Firefox uses the same IDs from the [Firefox 161.0 report][timing-firefox-report].

* Language selectors scored 100.00% in Armature and 97.78% in Firefox.
  The latter failed `lang-pseudo-class-across-shadow-boundaries.html`.
* All 145 files in `css/selectors/invalidation/` scored 86.69%, up from
  86.00%. Firefox scored 96.87%. The document element language reftest
  failed twice on the previous release and passed twice here. Removed
  its stale failure expectation using a single-file log. The 26 public
  `css/selectors/has-*.html` cases retained 96.15% against 100.00%.
* The local `_mozilla/css/has-new-sibling.html` now also exercises
  reparenting, filtered sibling positions and inherited HTML and XML
  language changes. The language check failed against the old release.
  All four subtests pass. Local cases have no effect on either score.

The first candidate `fbf3f7705da8` regressed
`css/selectors/invalidation/lang-pseudo-class-in-has.html`. A smaller
test removed a neighboring insertion that had masked missing descendant
restyles. The final build passes both language reftests. The two public
tests and the expanded local test all met expectations on a separate
repeat after updating metadata. Across 4,552 file and subtest outcomes
compared with the previous release and its extra controls, two failures
became passes and there were no other status changes. WEB-17 still fails
with the same image hash as Round 11. The full-suite total is unchanged.

## 21 December 2026 Classic link paint and zoom

Round 11 used two WPT workers on Linux with software rendering. The release
with SHA-256 prefix `5c89ad9d3f8e` repeated Round 10's 291 files. Three
additional cohorts follow. The names below end in `.html`. Each file has
equal weight and contributes its passing subtest fraction or file status.
The comparison uses exactly the same IDs from the
[Firefox 161.0 report][timing-firefox-report].

* `css/selectors/` includes `caret-color-visited-inheritance`, `is-where-visited`,
  `text-emphasis-visited-inheritance`, `text-fill-color-visited-inheritance`,
  `text-stroke-color-visited-inheritance`, `visited-in-visited-compound`,
  `visited-inheritance`, `visited-nested` and `visited-part-crash`. Both
  engines pass eight of nine (88.89%). Both fail `is-where-visited`.
  The match-mode split follows GeckoElement::match_non_ts_pseudo_class
  in Stylo. Only a user-opened HTML anchor can gain a mark in its own
  document. The paired cascade is used for painting text and decoration
  colors. The headed tests separately exercise activation, style privacy,
  resetting href and the difference between keyboard and script clicks.
* `css/cssom-view/` includes `getBoundingClientRect-zoom`, `getClientRects-zoom`,
  `resize-event-on-initial-layout-001`, `resize-event-on-initial-layout-002`,
  `scroll-offsets-fractional-zoom`, `scroll-zoom` and `scrollTo-zoom`.
  Armature scores 85.71% and Firefox 100%. The CSS property is experimental
  in this build. The browser zoom check is a separate desktop task.
* `dom/events/` includes `Event-dispatch-click`, `Event-dispatch-redispatch`,
  `Event-dispatch-single-activation-behavior`, `element-click`,
  `preventDefault-during-activation-behavior`, `Event-isTrusted.any` and
  `Event-isTrusted.any.worker`. `uievents/keyboard/` includes
  `keyboardevent-composed`, `keydown-input-events`, `modifier-keys-combinations`
  and `modifier-keys`. Armature scores 97.18% and Firefox 99.38%. The
  separate keyboard-click-event cohort still scores 25.00% in Armature.

The main run completed 316 files in 85.8 s. Both expanded isTrusted IDs
ran separately in 2.3 s on each release. All 4,460 recorded file and subtest
statuses matched the combined controls. The first Round 11 run compared
the existing 291 plus nine visited tests with Round 10. All seven zoom
tests and all eleven input tests were also checked against that earlier
release. The other conformance rows and the last full-suite total stand.

There was one unexpected failure, `css/cssom-view/scrollTo-zoom.html`.
Round 10 and both Round 11 builds rendered the same failing image with
hash `ea70877259d9679354e5006f2b4cd976c22be665`. In a local diagnostic
copy the box and child reported equal top positions after scrolling.
At 0.9 and 1.5 CSS zoom, paint leaves one red row across 90 and 150
pixels respectively. The two other boxes are clean. This is WEB-17.
No upstream reference executable was available locally. No expectation
changes or attribution to upstream.

## 21 December 2026 checkbox appearance and relational restyles

Linux with software rendering and two workers. The matched ten checkbox files
include the following tests (all names end in `.html`).

* `css/css-ui/` includes `accent-color-checkbox-checked-001`, `appearance-checkbox-001`
  and `webkit-appearance-checkbox-001`.
* `html/rendering/widgets/` includes `input-checkbox-appearance-none-dynamic-crash`,
  `input-checkbox-disabled-checked`, `input-checkbox-no-centering` and `input-checkbox-zero-size`.
* `html/semantics/forms/the-input-element/` includes `checkbox`, `checkbox-click-events`
  and `input-type-checkbox`.

Each file contributes its fraction of passing subtests or its own result.
Round 9 (`ad99b21d09f`) and the Round 10 release (binary SHA-256 prefix
`03118033d98d`) scored 70.00%. The [Firefox 161.0 report][timing-firefox-report]
scored 100.00% on the same IDs. All 17 scripted subtests passed in both.
The three remaining Armature failures cover accent color, centering and
zero dimensions. The headed test separately verifies that the mark itself
is readable without the checkmark font glyph.

The release repeated all 281 files from Round 9 with the ten new files.
All 291 matched expectations in 106.1 s. All 4,158 file and subtest
statuses were identical to the combined reference runs. Stylo relative
selectors are enabled by WPT. The 145 invalidation files still score
86.00%, and the 26 relational selector files score 96.15%. The local
neighbor-insertion test also passed. No expectation changes. The previous
full-suite score stands. The README now orders the console and keyboard
activation columns correctly, Firefox first. Their numbers did not change.

## 21 December 2026 console and keyboard activation

On Linux with software rendering and two workers, the Round 8 release
(`22b30c21d6c`) and Round 9 release (binary SHA-256 prefix `2f899ca0e3ba`)
returned the same scores. Each file contributes its fraction of passing
subtests, or its own result for files without subtests. Comparison against
the [Firefox 161.0 report][timing-firefox-report] uses the same 20 IDs.

* All 19 files in `console/` scored 62.41% in Armature and 73.68% in Firefox.
  Only previews for a disconnected debugger changed. Ordinary console output
  is still produced.
* `uievents/interface/keyboard-click-event.html` scored 25.00% in Armature
  and 100.00% in Firefox. Armature recorded one pass, one timeout and two
  subtests that did not run. The headed Space-after-middle-click test
  separately exercises the link and scroll behavior.

The release repeated all 261 Round 8 files, including media readiness,
focus-visible, selection and keyboard scrolling. All 281 matched expectations
in 114.5 s, including the existing abort-document-load crash. Media readiness
remains 100.00% on eight files. No expectations or whole-suite total changed.
The [Round 9 desktop tests](classic-usability.md#round-9--keep-control-during-search-and-media-playback)
also check actual frame presentation, which a readiness event alone cannot prove.

## 21 December 2026 Escape and dialog cancellation

Linux software rendering, two WPT workers. The five files under
`close-watcher/esc-key/` and the five matching
`html/semantics/interactive-elements/the-dialog-element/dialog-cancel*.html`
test Escape, cancellation and default handling. Explicit paths include
close-watcher despite its exclusion from default runs. No metadata changes.
Each file contributes its fraction of passing subtests or its own result
when there are no subtests.

Round 7 (`e9e15822da3`), the final Round 8 release (binary SHA-256 prefix
`ddda3ebf7ed5`) and the [Firefox 161.0 report][timing-firefox-report]
all scored 100.00% on the same ten IDs. The release also repeated the
251 Round 7 regression files. All 261 matched expectations in 84.7 s.
That includes an existing crash in abort-document-load. The other area
scores and last full-suite total are unchanged. Headed tests separately
checked selection dismissal with real browser Find and a modal dialog.

## 21 December 2026 selector invalidation and Find

Linux software rendering, two WPT workers. Each test file contributes its fraction
of passing subtests or its own result when there are no subtests. The
[Firefox 161.0 report][timing-firefox-report] contained all 149 public IDs.
This run leaves the whole-suite total unchanged.

* All 145 files in `css/selectors/invalidation/` scored 84.18% on `b0be0fc5809`
  and 86.00% on release binary `327120f736b1` (SHA-256 prefix). Firefox scored
  96.87%. WPT enables relative selectors. On the same 2,987 subtests, passes rose
  from 2,598 to 2,858. There were 128 remaining failures and one timeout.
  The initial traversal change lost eight cases involving complex selectors,
  reproduced on repeat. The revised sibling invalidation removed the losses.
  No outcome worsened across 3,132 matching file and subtest records. The final
  two candidate runs agreed. Removed 264 obsolete failure expectations in ten
  files. Four already passed on two baseline runs (media and dialog state).
* The local regression `_mozilla/css/has-new-sibling.html` checks insertion
  and replacement after a class mutation in another subtree. It passed. This
  local case has no Firefox counterpart and contributes to neither score.
* In `selection/`, `anchor-removal.html`, `removeAllRanges.html` and
  `setBaseAndExtent.html` passed. Both checks in
  `selection-focused-element-becomes-nonfocusable.html` failed. These four
  files scored 75.00% against Firefox's 100.00%. Separate desktop checks cover
  activation of a link found with the toolbar and focus after Escape.
* The other 101 files repeat the previous batch. Their scores were unchanged.
  The previously expected crash in `abort-document-load.html` remains.
  The first 251-file release run took 86.8 seconds and reported only the 264
  unexpected passes. The repeat after updating expectations took 79.1 seconds,
  with 251 expected results. The runner emitted a semaphore cleanup warning on exit.

## 21 December 2026 relational selectors and keyboard navigation

On Linux with software rendering and two workers, compared the same IDs in the
[Firefox 161.0 report][timing-firefox-report]. Each file has equal weight. This
focused run leaves the whole-suite figure unchanged.

* The 26 `css/selectors/has-*.html` cases scored 96.15% against 100% in Firefox.
  Both `a8b6fb7ecbe` and the Round 6 release failed only `has-display-none-checked.html`.
  WPT already sets the experimental preference. The separate desktop trial on GitLab
  exposed an improvement. Regressions on IKEA and YouTube kept this preference off.
* `css/css-overflow/keyboard-scroll.html` timed out with two subtests unrun.
  `html/browsers/browsing-the-web/scroll-to-fragid/focus-changes-after-scroll-to-fragment.html`
  passed. The two files scored 50.00% against 100% in Firefox. The Ctrl+Home and
  Ctrl+End checks used a separate running desktop at the top and bottom of a 100-section page.
* These 28 IDs and the 73 from the previous run all matched expectations on the
  first build (81.8 seconds) and the experiment with the visible Stop hint
  (SHA-256 prefix `978242473451`, 59.5 seconds). The regular release
  `b73a07cc89a0` repeated all 101 with zero surprises in 63.3 seconds. The runner printed a semaphore
  cleanup warning after the summaries. All previous area scores remained unchanged.

The 26 selector filenames, omitting the directory and .html suffix, were
`has-argument-with-explicit-scope`, `has-basic`, `has-display-none-checked`,
`has-focus-display-change`, `has-matches-to-uninserted-elements`, `has-nth-of-crash`,
`has-relative-argument`, `has-sibling-chrome-crash`, `has-specificity`, `has-style-sharing-001`,
`has-style-sharing-002`, `has-style-sharing-003`, `has-style-sharing-004`,
`has-style-sharing-005`, `has-style-sharing-006`, `has-style-sharing-007`,
`has-style-sharing-pseudo-001`, `has-style-sharing-pseudo-002`, `has-style-sharing-pseudo-003`,
`has-style-sharing-pseudo-004`, `has-style-sharing-pseudo-005`, `has-style-sharing-pseudo-006`,
`has-style-sharing-pseudo-007`, `has-style-sharing-pseudo-008`, `has-visited`,
`has-where-computed`.

## 21 December 2026 control selection and keyboard focus

Linux release with software rendering, two WPT workers. Compared `06398350dfa`
(21 test IDs in 23.3 s) with the first Round 5 candidate (73 in 71.2 s). Both had
the same outcomes on all 21 shared IDs. Scores are the mean of per-file pass
fractions. A reftest or crash test contributes one result. Compared the identical
IDs in the [Firefox 161.0 report][timing-firefox-report]. The full-suite total stays fixed.

* Eight placeholder cases passed in both engines. Under `css/css-pseudo/` these
  were `placeholder-input-dynamic-crash`, `placeholder-excluded-properties`,
  `placeholder-inherit` and `placeholder-vertical-align`. Under `html/semantics/forms/`
  these were `multiline-placeholder` for both input and textarea, plus
  `placeholder-update` and `placeholder-update-no-value` for input. All use .html.
  The separate desktop check covers visible placeholder paint during a collapsed selection.
* `css/selectors/focus-visible-001.html` through `008` scored 73.96% against 87.50%.
  Tests 003 and 004 timed out partway through. Test 007 failed in both browsers.
* All five `web-animations/interfaces/Animatable/` IDs scored 68.69% against 94.02%.
  In `animate.html`, Armature passed 152/153 subtests. The single-keyframe calc()
  offset passed on both binaries. Removed only that obsolete failure expectation.
  WPT enables experimental features already. The desktop preference change is
  assessed separately through the live website and interactive browser comparisons.

The release with the scroll fallback for reopened entries (SHA-256 prefix
`3f2de8fe8cc8`) reran these 21 IDs plus all 52 IDs from the preceding history run.
All 73 matched expectations in 64.9 s. All equal-file scores stayed the same.
The WPT runner printed a semaphore cleanup warning after the summary.

## 21 December 2026 history and scroll restoration

Linux, release, two workers, software rendering. Compared the previous pushed revision
`9d7ff48ca46` with executable SHA-256 prefix `508b9bead266`. Ran 22 IDs under
`html/browsers/browsing-the-web/history-traversal/` in 9.1 seconds on the prior binary, as
part of the 52-file run in 66.0 seconds on the new binary and separately in 9.5 seconds.
The equal-file mean improved from 63.64% to 77.27% (14 to 17 passing files). The
[Firefox 161.0 report][timing-firefox-report] passed the same 22. No change to the whole-suite total.

* All 11 `event-order/` IDs. The immediate and waiting same-document traversal cases still fail.
* `hash-empty-string.html`, `hashchange-same-fragment-does-not-fire.html`,
  `hashchange_event.html`, `popstate_event.html` and `scroll-restoration-order.html`.
  Scroll restoration order now passes. The separate popstate task test still fails.
* All six `persisted-user-state-restoration/` IDs. Both same-document scrolling probes
  now pass. Both cross-origin cases produced the same assertion failures on the previous
  and current executable. The expected timeout was replaced with the observed failure.
  In particular the horizontal offset remained 500 instead of 0 and the fragment offset
  remained 800 instead of 0. Neither change is credited as an improvement.

The other 30 IDs cover focus, navigation cancellation, media, links, animations, masks and
line breaks as listed below. Raw logs were recorded before expectation updates.

## 21 December 2026 focus, Stop and media

Linux release `f59e72399044` (executable SHA-256 prefix), two WPT workers, software rendering.
All 30 IDs matched expectations in 44.6 seconds. The eight media files listed below passed
32/32 subtests in both Armature and [Firefox 161.0][timing-firefox-report]. This covers
readiness and dispatch, including without autoplay. It does not measure sustained playback.
The 16 animation, link, break and mask results were unchanged. No expectations or whole-suite
totals changed.

* `html/interaction/focus/` includes `focus-selection.html` (0/2),
  `sequential-focus-navigation-after-disabled.html` (0/1),
  `sequential-focus-navigation-starting-point.tentative.html` (4/20) and
  `sequential-focus-navigation-and-the-tabindex-attribute/focus-tabindex-order.html` (1/1).
  The equal-file mean is 30.00%. Firefox passed all 24 subtests.
* `html/browsers/browsing-the-web/navigating-across-documents/` includes
  `abort-document-load.html` (expected CRASH, browser unresponsive) and
  `form-submit-and-window-stop.html` (1/1). Firefox scored 0/1 and 1/1. Both means are 50.00%.

Those tests exercise content. Separate Classic desktop checks in the [report](classic-usability.md)
exercise the privileged Stop and Find paths.

## 21 December 2026 media readiness

The final Round 2 release ran the 16 cases below plus eight explicit IDs under
`html/semantics/embedded-content/media-elements/`. Each media file passed two synchronous
subtests. The two async events never arrived (NOTRUN, harness TIMEOUT). The same eight
timeouts occurred with the previous release `9b59093f1e2` on a separate run. The per-ID mean
is 50.00% in Armature, 100.00% in [Firefox 161.0][timing-firefox-report] (4/4 each).
The full targeted run took 60.8 s on two workers. The previous binary reran the eight
files in 35.7 s on three workers. No expectations changed.

* `event_loadeddata.html` and `event_loadeddata_noautoplay.html`
* `event_loadedmetadata.html` and `event_loadedmetadata_noautoplay.html`
* `event_order_durationchange_resize_loadedmetadata.html` and `event_order_loadedmetadata_loadeddata.html`
* `readyState_during_canplay.html` and `readyState_during_loadedmetadata.html`

## 21 December 2026 animation order and link navigation

Release Linux build based on `9b59093f1e2`, software rendering, two workers. Five explicit
animation IDs passed 50/52 subtests. The previously recorded failures were simultaneous start
and end events and the ::marker case. The per-ID fractions in order were 5/5, 4/6, 32/32, 1/1
and 8/8. Firefox 161.0 reported 4/5, 6/6, 30/32, 1/1 and 8/8 on the same IDs. Mean scores
were 93.33% and 94.75% respectively.

* `css/css-animations/{cancel-events-on-remove,event-order.tentative,event-dispatch.tentative}.html`
* `css/css-transitions/transition-cancel-elapsed-time-on-removal.html`
* `web-animations/timing-model/animations/canceling-an-animation.html`

The five link tests live under `html/semantics/links/links-created-by-a-and-area-elements/`.
These are `htmlanchorelement_noopener.html`, `target_blank_implicit_noopener.html`,
`target_blank_implicit_noopener_base.html`, `target_blank_useractivation.html` and
`target_blank_useractivation_multi_globals.html`. The fractions were 4/5, 13/13, 13/13,
3/4 and 2/2, a mean of 91.00%. The image map mouse click timed out as expected. Firefox
passed all 37 subtests (100.00%). The separate desktop tests exercise modifier handling with
the ordinary tab delegate. WebDriver opens separate windows for these navigations.

Reran the preceding six break and mask cases with the same results. All 16 files matched
expectations in 15.8 seconds. The local 192-cancellation case is outside the WPT scores.
Firefox figures use the [161.0 report][timing-firefox-report]. Whole-suite totals are unchanged.

## 20 December 2026 line breaks and image masks

The Linux release build from the working tree based on `66a630e6e20` ran six reftests twice with
two workers and software rendering. The four HTML tests cover both `the-br-element` directories
under `html/rendering/non-replaced-elements` and `html/semantics/text-level-semantics`. Armature
passed three of four (75.00%). The non-inline display test now passes. The remaining failure is
`br-bidi-in-inline-ancestors.html`. Firefox 161.0 passed three of the same four, failing the
non-inline display test. Both browsers passed `mask-image-url-image.html` and
`mask-image-data-url-image.html` under `css/css-masking/mask-image` (100.00%).
The two mask IDs were selected explicitly. WPT already enables masking through the experimental
preferences. The desktop shell now enables it during ordinary browsing. The second run took
3.1 seconds and matched all six expectations after removing the obsolete failure.
[Firefox 161.0 WPT report][timing-firefox-report]

Notes on the table in the [README](../../README.md).

## 19 December 2026 moveBefore children changed steps

A targeted Windows release run of `dom/nodes/moveBefore/Node-moveBefore.html` in headless mode
took about 12 seconds. Before the fix one subtest failed (`moveBefore() returns undefined`) because
`childNodes` kept a stale cached order after a move within the same parent; after the fix the file
passes all its subtests and its expectation file was deleted. The run was scoped to this one file,
so the DOM row score in the README is left at its last full-run value.

## 19 December 2026 inactive-document popovers

A targeted Windows release run of `html/semantics/popovers/popover-hide-inactive-document.html`
in headless mode took about 15 seconds. Four subtests failed, the `hidePopover()` cases for
`popover=auto` and `popover=manual` after the iframe is removed or navigates away: the popover is
already hidden when its document becomes inactive, so the later `hidePopover()` fires no
`beforetoggle` event. They are the four cases noted in the 8 December popover run, reproduced on
the parent build there, and they are now recorded as expected failures. The `togglePopover()`
cases pass. The conformance score is unchanged.

## 18 December 2026 EyeDropper

Armature implements the WICG [EyeDropper API](https://wicg.github.io/eyedropper-api/): the `EyeDropper`
interface and its `open()` method. The abort path matches the Observable promise operators: an
already-aborted `AbortSignal` rejects `open()`'s promise immediately with the signal's reason, and a signal
aborted later rejects it via the registered abort algorithm. There is no eye-tracking hardware, so
`open()`'s color-sampling path cannot resolve and is left pending; only the abort path is observable. The
WICG tentative abort-signal test
[eyedropper/eye-dropper-abort-signal.tentative.https.html](../../tests/wpt/tests/eyedropper/eye-dropper-abort-signal.tentative.https.html)
passes both subtests. It is a tentative test not yet in `tests/wpt/include.ini`, so it is reported as a new
area row and is not part of the 62,223-test 30 November full-run Total.

## 8 December 2026 navigation and resource timing

A time-tracking site's timer uses the page's server timestamp and `performance.timing.responseEnd`
to estimate clock skew. A local HTTP reproduction applied that correction to a two-second
timer. The installed Armature build returned zero for `responseEnd` and produced a duration
of about 499,000 hours. The rebuilt browser returned Unix timestamps for the request and
response and produced exactly 2.000 seconds. A second response with `Timing-Allow-Origin`
also verified the ordering of request start, response start and response end.

Armature now implements the `responseStatus`, `contentType` and `contentEncoding` attributes
of Resource Timing 2, along with the rest of the interface (`deliveryType`, `workerStart`,
`finalResponseHeadersStart`, `firstInterimResponseStart`, the service worker timing
attributes and `renderBlockingStatus`). The status, content type and content encoding are
exposed for same-origin requests and CORS requests, and are zero or empty for cross-origin
no-cors responses, including across redirect chains that contain a cross-origin hop.
`contentType` is minimized following MIME Sniffing.

The targeted run covered `hr-time`, `navigation-timing` and `resource-timing` using
12 headless Linux workers with llvmpipe and the repository's WPT manifest. It reported
246 test IDs in 208.4 seconds. High Resolution Time passed 143 of 146 subtests,
Navigation Timing passed 380 of 448, and Resource Timing passed 627 of 1,175, up from
265 of 1,175 before the Resource Timing 2 work. Scores use the full-run scoring formula
and compare Firefox 161.0 on all 246 matching IDs.
[Firefox 161.0 WPT report][timing-firefox-report]

The font loader still does not settle `document.fonts.ready` when a font response fails,
which times out the font subtests of the response status tests. The tentative
`initiatorUrl` tests, the body sizes, `nextHopProtocol` and the early-hint timestamps
remain unimplemented.

[timing-firefox-report]: https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz

## 8 December 2026 desktop popovers

The Armature desktop browser enables the Popover API by default. A site's browser
warning checks for the `popover` property on HTML elements. A local replay of the
warning script passed with the preference enabled and Armature's default user agent.
The desktop preference test covered the default and the explicit off switch.

The WPT run selected `html/semantics/popovers` on a Linux release build with eight
headless workers and llvmpipe. WPT already enables popovers through its experimental
preferences. Armature passed 3,897 of 3,922 subtests and scored 92.25% across 126
test IDs in 30.4 seconds. Firefox 161.0 scored 92.29% on the same IDs.
[Firefox 161.0 WPT report](https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz)

Four unexpected failures in `popover-hide-inactive-document.html` also reproduced
on the parent build at `470f4e30a68`.

## Web Speech preview

On 6 December 2026, the Linux release build with `webspeech` and
`dom_webspeech_enabled` scored 90.00% across ten targeted `speech-api/`
test files, with 38 of 39 subtests passing. All files completed. The run
used one headless worker, the installed English models, a virtual audio
device, and a network namespace with isolated test ports.

The [tentative pause and resume test](../../tests/wpt/tests/speech-api/SpeechSynthesis-pause-resume.tentative.html)
expects `paused` to change asynchronously during an utterance. Armature
updates it during the call. The offline browser smoke test verified the
playback controls and their events. [Setup, results, and CPU timings](web-speech.md)

## 30 November 2026 full run

The Armature build at `a8ec884e70b` ran the default `tests/wpt/include.ini` selection on x86-64 Linux with
32 workers, headless mode and llvmpipe software rendering. The run used Armature's default SVG preferences.
All 62,223 results were recorded in 2,408.7 seconds. The runner returned status 1 for unexpected results.

```sh
LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe \
  ./mach test-wpt --release --headless --processes 32 --no-manifest-update --no-manifest-download \
  --binary-arg=--pref=network_http_proxy_uri= --binary-arg=--pref=network_https_proxy_uri= \
  --log-raw=results.log
```

The 25 November full run scored 79.65% and was the first with service workers enabled. Both full runs reported
results for the same 62,223 unique test IDs, including URL variants. Each test with recorded subtests contributes its
passing fraction. A test with no subtests scores 1 for PASS or OK and 0 otherwise. The Armature totals
include skipped tests with a score of 0.
The same WebGL test IDs emitted 2.67 million subtest results on 25 November and 17.63 million on 30 November.

The Firefox 161.0 Ubuntu reference uses the same formula over the full test IDs shared with Armature,
excluding skipped Firefox results. This gives 57,419 matched IDs. The Firefox gaps use the unrounded
scores on those IDs for each area. The public report and Armature's
checkout may use different revisions of tests with the same ID. [Firefox 161.0 WPT report](https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz)

## 6 December 2026 web API rerun

The Linux headless API development build passed 5,763 IndexedDB subtests and scored
**95.42%** across 820 test IDs. Earlier builds scored **94.69%** with 5,755 passing
subtests, **91.74%** with 5,698, **88.99%** with 5,495, **79.97%** with 4,353,
and **73.32%** with 4,140.
Firefox 161.0 scored **99.30%** on the same IDs. Armature used llvmpipe and the
repository WPT manifest. The three latest runs used eight workers, the 88.99% run
was serial, and the two earlier runs used 12 workers.
The origin-isolation test timed out in the 94.69% run and passed in both serial
reruns. The score above uses the complete eight-worker run.

The 95.42% release passed all 47 subtests across 31 test IDs covering deletion,
version-change notifications, and connection lifecycle. The open and delete
requests kept FIFO order in windows, dedicated workers, shared workers, and
service workers. A storage test also verified that deleting a persisted database
with no open connection reports its saved version and removes its files and
registry entry.
The shared-worker transaction completion case failed in the full run and passed
all three serial repeats. It failed once in three serial repeats of the previous
build. The table uses the full-run result.

The 94.69% release passed 273 of 285 subtests across 83 test IDs covering
transactions and upgrades. All 24 pending-request abort subtests passed,
including event order and propagation through the transaction and database.
Both empty-transaction subtests in Service Workers passed. The storage unit
tests confirmed that ordinary readwrite abort restores the original records and
key generator after writes in multiple batches, and that uncommitted writes are
invisible to another SQLite connection. All 39 subtests across four Service
Worker lifecycle and fetch test IDs passed on the same build.

Across 49 test IDs covering upgrades, schema rollback, and key generators, the
91.74% release passed 233 of 237 subtests. The four failures covered object-store
names with unpaired UTF-16 surrogates. Closing a connection in `upgradeneeded`
passed in windows, dedicated workers, shared workers, and service workers.
A storage unit test confirmed that abort restores a renamed and deleted store's
record, key generator, and original database version.

Follow-up runs passed all 72 valid-key subtests and 76 of 80 key-path subtests across
windows, dedicated workers, shared workers, and service workers. All 84 key-generator
subtests passed across those four contexts, including delivery of `ConstraintError`
on the request when an inline key generator is exhausted. These runs are outside
the 820-ID score.

Serial Clipboard runs used the same 61 test IDs on Linux with Wayland data control.
The latest release build scored **100.00%** with all 247 subtests passing.
The preceding build scored **94.85%** with 243 passing subtests. The pre-change
build scored **73.72%** with 218 passing subtests. Firefox 161.0 scored
**71.50%** across those IDs.

The Service Worker run passed all three basic registration subtests, including scope
URLs with fragments, and all six `getRegistration()` subtests. Follow-up runs passed
all six `getRegistrations()` subtests, including the controlled frame after unregistering,
all 39 MIME type subtests, and all nine worker-script registration subtests, including
rejection of malformed chunked responses. Same-origin blob iframes inherited their
controllers.

A later Service Worker fetch run passed 111 subtests across 16 test IDs, with 20
failures and one subtest that did not run. Both runs of the same release build
produced these counts. Custom responses, network fallback, three unregister
controller checks, and all 14 async `waitUntil()` subtests passed. All 10 worker
response-stream subtests passed, including explicit cancellation and aborts from
another window. Invalid response chunks reached the reader as `TypeError`.
All 122 general Fetch abort subtests also passed in window and dedicated worker
contexts. Fetches from same-origin blob iframes and workers were intercepted.
Worker-side `navigator.serviceWorker` and some request metadata remained
incomplete. One test failed during registration because its worker called the
missing `skipWaiting()` method.

The byte-backed upload follow-up passed 176 subtests across eight test IDs.
HTML form POST, string and in-memory Blob bodies, and the POST that receives
HTTP 421 all passed. Network fallback preserved the upload after the worker read
or cloned the body. All 17 HTTP loader tests in the selected group passed.
The keepalive follow-up brought the main fetch-event test to 32 of 43 passing
subtests, up from 27 before the upload changes. The focused keepalive run passed
61 subtests across nine test IDs, including all six quota cases and both abort
cases. The combined rerun passed 189 subtests across 15 test IDs, with 11
expected failures.

The streaming upload follow-up passed 423 subtests and recorded 10 expected
failures across 13 test IDs. The main fetch-event test passed 33 of 43
subtests. Six new HTTP/2 regression cases passed in both single-process and
multiprocess modes. They cover independent network fallback, cloning and
forwarding, branch cancellation, incremental response streaming, upload
errors, and BYOB reads through end of stream. File-backed Blob interception and
navigation metadata still need work.

The abort-signal follow-up passed 177 subtests across seven test IDs, with 10
expected failures. The four new cases cover the default AbortError, inheritance
from a Request, serialization of a custom reason at the time of abort, and
fallback to AbortError for an uncloneable reason. They also verify that the
worker receives an explicit null reason. All four passed in both single-process
and multiprocess runs. The previous build timed out waiting for the worker to
observe the first abort.

The window Clients follow-up passed 68 subtests across 13 test IDs. Window
lookup, cross-origin lookup, controlled-window ordering, and MessagePort
delivery passed in single-process and multiprocess runs. Two local regression
cases verified that a window keeps its creation URL and client ID, that a
message goes to its selected window, and that a worker can post an observed
abort back to the initiating client. The upstream intercepted-abort suite
now passes its first 10 cases and times out on case 11. Its log reports an
undefined client in the abort worker. Shared-worker discovery, uncontrolled
window ordering still has test gaps.

The replacement activation follow-up passed 61 subtests across 14 test IDs.
Four regression cases passed in both single-process and multiprocess mode.
They cover activation after the last client closes, a live controller change
after pending events finish, completion of a response stream during waiting,
and preservation of the original worker after a failed installation. The
upstream exact-controller check, waiting-worker messaging, and four
`skipWaiting()` cases also passed. The follow-up with worker-side
`self.registration` passed 31 subtests across 13 test IDs in single-process
mode and 23 subtests across eight test IDs in multiprocess mode. Both runs
verified the original and replacement workers' registration attributes and
checked that `skipWaiting()` on a waiting worker resolves after dispatching
`activate`, while the worker is still `activating`. The
fetch-event-within-worker suite reaches its Cache API check and fails because
`Cache.add()` is unavailable.

The worker unregistration follow-up passed 37 subtests across 13 test IDs in
single-process mode and 24 subtests across nine IDs in multiprocess mode. It
verified `registration.unregister()` during script evaluation, installation,
activation, and message handling. Instances that already control a window
continue controlling it after removal from the registration map. New windows
load without the removed worker, and registering the same scope creates a new
instance. The Clear-Site-Data cases remain open.

The explicit registration update follow-up passed 37 subtests across 16 test
IDs in each browser mode. It exercised updates from pages and workers,
unchanged main-script bytes, replacement scripts, concurrent requests,
conditional HTTP validation, and failed updates that preserve the active
worker. A retiring worker now routes queued MessagePort replies before its
message event releases the worker.

The classic imported-script follow-up passed 94 subtests across 19 test IDs
in both single-process and multiprocess mode. It covered same-origin and
cross-origin imports, redirects, missing scripts, reuse of scripts loaded
during evaluation and installation, and all 25 `updateViaCache` checks.
Both byte-check suites had four module cases that failed during registration.

Automatic Service Worker checks ran after controlled navigations, including
redirects, network fallback, intercepted responses, and failed loads. A stale
registration also revalidated after a subresource fetch under the test's
24-hour override. The slow-navigation regression verified that a replacement
waited until the in-flight document committed and its client closed. The
recovery test verified that a later navigation loaded the expected content
after a failed interception.

The module Service Worker follow-up passed 98 subtests across 15 test IDs in
single-process and multiprocess mode. It covered static imports across
origins, redirects on dependencies, changed and unchanged module graphs,
switching between classic and module workers, and fetch metadata on
automatic checks. Registration rejects top-level await during parsing and
both worker types reject dynamic imports. The focused run also covered
classic Service Workers and dedicated and shared module workers.

WebRTC ran with `dom_webrtc_enabled=true`. All 10 `binaryType` subtests passed,
and the data-channel creation tests ran without the baseline crash. The
`bufferedAmount` suite passed all 30 subtests after the SCTP wire change, including
empty strings, buffers, and blobs. The send suite passed 26 of 27 subtests, including
empty string and ArrayBuffer messages on both negotiated and in-band channels and
three cases using `setLocalDescription()` with no argument. The remaining send case
requires `addTransceiver()`. After the current and pending descriptions were exposed,
the parameterless description tests passed 11 of 13 subtests and the general local
description tests passed two of three. The remaining cases require `addTransceiver()`
or `addTrack()`. The close run timed out waiting for remote events after the peer
connection closed. The creation suite still has failures involving SCTP transport
exposure and media capture.

## 7 December 2026 Service Worker registration storage

The Linux headless release build scored **90.56%** across 23 tests in
single-process and multiprocess mode, matching the build before offline
restoration on every test and subtest. Both modes passed 160 subtests. Five
redirect assertions still failed and two unregister files with Clear-Site-Data
assertions timed out. The Firefox 161.0 Ubuntu report scored **88.85%** on the
same 23 IDs using the scoring formula from the full
table. [Firefox 161.0 WPT report](https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz)

The run used two test processes and the default experimental WPT preferences
against a pinned release binary. It covered the following files under
`service-workers/service-worker/`.

- `registration-basic.https.html`, `registration-iframe.https.html`,
  `registration-updateviacache.https.html`, `registration-script-module.https.html`,
  `registration-scope-module-static-import.https.html`, and `registration-events.https.html`
- `import-scripts-resource-map.https.html`, `update-import-scripts.https.html`,
  `update-registration-with-type.https.html`, and `update-bytecheck.https.html`
- `unregister.https.html`, `unregister-immediately-before-installed.https.html`,
  `unregister-immediately-during-extendable-events.https.html`,
  `unregister-then-register.https.html`, and `unregister-then-register-new-script.https.html`
- `controller-on-load.https.html`, `controller-on-reload.https.html`,
  `fetch-event-redirect.https.html`, `redirected-response.https.html`,
  `update-after-navigation-redirect.https.html`, `partitioned.tentative.https.html`,
  `partitioned-getRegistrations.tentative.https.html`, and `partitioned-claim.tentative.https.html`

A separate browser check installed workers in one process mode, stopped their
source server, and reopened the same profile in both modes. The restored classic
and module workers served the first document and its subresources. A server
redirect from another origin reached an offline controlled document, which could
enumerate its registrations and unregister offline. A separate profile snapshot
verified that an installed waiting worker activated before its first navigation.
Temporary storage could not see the durable profile's registrations. The storage
tests also covered archived response metadata, partition isolation, and durable
deletion.

## 7 December 2026 WebRTC RTP senders

A serial Linux headless WPT run with both WebRTC preferences enabled scored
**55.31%** across 10 test IDs, up from **41.18%** on the pinned release before
the RTP sender changes. Firefox 161.0 scored **98.33%** on those same IDs using
the scoring formula from the full table. [Firefox 161.0 WPT report](https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz)

The run covered `RTCPeerConnection-addTransceiver.https.html` and
`RTCPeerConnection-setLocalDescription-parameterless.https.html` with their
`?interop-2026` and `?rest` variants, `RTCPeerConnection-addTrack.https.html`,
`RTCPeerConnection-removeTrack.https.html`, `RTCRtpSender-replaceTrack.https.html`,
`RTCRtpTransceiver-direction.html`, `RTCDataChannel-send.html`, and
`RTCDataChannel-bufferedAmount.html`. All four interop transceiver validation
subtests and all three direction subtests passed. The eight media and
transceiver IDs gained 13 passing subtests. Some upstream media tests ended
early when cleanup called `MediaStreamTrack.stop()`. Both data channel files
timed out on the final build, limiting the run to 59 passing subtests. An
earlier run passed 81 subtests and scored **62.64%**. Its multiprocess run
scored **53.98%**, with timeouts in both data channel files.

Separate browser checks in single-process and multiprocess mode negotiated
trackless audio and video, associated the outgoing audio with its stream ID,
and received decoded audio on a second peer. The Armature regression passed
both subtests in each process mode. It detected 440 Hz, then 880 Hz after track
replacement, then 440 Hz after clearing and reattaching the original track,
all on the same negotiated media section. A shared source also appeared on
three distinct sending sections across two peer connections. The decoder
output supplies the media type, which avoids a crash when the incoming RTP pad is
announced before its caps are fixed. The audio reader tolerates partial
buffers and gaps between tracks. Six Web Audio tests covering media stream
sources, destinations, and routing produced identical results before and
after the audio reader change.

## 7 December 2026 WebRTC receivers and track events

The release scored **59.39%** across 10 receiver and track-event test IDs in both
single-process and multiprocess mode, up from **20.60%** on the pinned RTP sender
build. Passing subtests increased from 18 to 44. Firefox 161.0 scored **96.67%**
on the same IDs using the full table's scoring formula. [Firefox 161.0 WPT report](https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz)

The receiver tests used a pinned Linux headless release with
`dom_webrtc_enabled` and `dom_webrtc_transceiver_enabled` set to `true` and
two WPT processes. The selection included `RTCPeerConnection-getTransceivers.html`,
`RTCTrackEvent-constructor.html`, `RTCTrackEvent-fire.html`,
`RTCPeerConnection-ontrack.https.html`, `RTCPeerConnection-remote-track-mute.https.html`,
`RTCPeerConnection-setRemoteDescription-tracks.https.html`, and the two variants
each of `RTCPeerConnection-addTransceiver.https.html` and
`RTCPeerConnection-remote-track-properties.https.html`.

The browser regression checked that the remote offer creates a muted receiver
track and fires `track` before media arrives. The same track unmuted when the
decoder connected and continued to play during sender replacement. Tracks
with the same signaled ID shared one remote `MediaStream` and a streamless track
had an empty streams array. Stream membership changes now dispatch track
events on the affected `MediaStream` objects during renegotiation.

All nine MSID and stream reassociation subtests passed. The pinned baseline
crashed in that file when a payload lacked a codec mapping. All seven
`RTCTrackEvent` constructor subtests passed, as did eight of nine `ontrack`
subtests. Other fixtures still encounter media track cleanup and video source
limitations.

## 7 December 2026 canvas video capture and WebRTC

The release scored **94.79%** across nine focused test IDs in both process
modes, up from **21.94%** on the pinned receiver build. Passing subtests rose from
19 to 58. Firefox 161.0 scored **100.00%** on the same IDs using the full table's
scoring formula. [Firefox 161.0 WPT report](https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz)

The Linux headless run used two WPT processes and enabled
`dom_canvas_capture_enabled`, `dom_webrtc_enabled`, and
`dom_webrtc_transceiver_enabled` on both pinned releases. The selection covered
`HTMLCanvasElement-captureStream-settings.tentative.html`,
`HTMLCanvasElement-getImageData-noframe.html`,
`RTCPeerConnection-ontrack.https.html`,
`RTCPeerConnection-setRemoteDescription-tracks.https.html`,
`RTCRtpSender-replaceTrack.https.html`, and both variants of
`RTCPeerConnection-addTransceiver.https.html` and
`RTCPeerConnection-remote-track-properties.https.html`.

The Armature regression verified that a peer can decode actual canvas pixels,
that `requestFrame()` controls capture at rate zero, and that a replacement
canvas sends video on the existing receiver track after the first track stops.
The same regression verified delayed playback of a static frame, rejection
of a tainted canvas, and mute and unmute during an active capture. The canvas
pref remains required.

A live canvas stream with no drawn frames held the document's `load` event
on the intermediate build. With the fix, the document fired `load` and the
video stayed at `HAVE_NOTHING` in both process modes. Reading pixels with
`getImageData()` leaves the canvas capture without a frame.

Both canvas tests and all `ontrack` and remote track property subtests passed.
The upstream video replacement test timed out. Transceiver stopping and
outgoing association with multiple streams still need implementation.

## 12 December 2026 MIME type parsing

A Windows release build ran the three `mimesniff/mime-types` test IDs with `--log-raw` and the repository's
WPT manifest. Both `parsing.any` variants passed 1,896 of 1,898 subtests (99.89%), and
`charset-parameter.window.html` passed 35 of 41 (85.37%). The weighted score across the three IDs was
**95.05%**, up from **73.91%** before the change, against **69.55%** for Firefox 161.0 on the same IDs.
The gain comes from implementing the MIME Sniffing parse and serialize algorithms for the `type` dictionary
member of `Blob` and `File`, which previously only lowercased printable input. The 955 inputs in the local
`mime-types.json` and `generated-mime-types.json` fixtures all serialize to the expected output.

The remaining failures are header-value handling, not MIME parsing: four Request/Response subtests with commas
in `Content-Type` (extracting a MIME type stops at the first comma-separated value), and six control-byte cases
in `charset-parameter` where the HTTP library cannot store the bytes Fetch permits in DOM headers.

## 12 December 2026 WebRTC RTP senders

The pure-Rust `webrtc` backend build at `9242ec4` (ported onto the
backend-owned-transceiver architecture) scored **60.34%** across the same 10
test IDs as the 7 December run, up from **55.31%** (72 of 130 subtests
passing). Firefox 161.0 scored **98.33%** on those IDs in the published
report. The run used two headless WPT processes with llvmpipe and
`dom_canvas_capture_enabled`, `dom_webrtc_enabled` and
`dom_webrtc_transceiver_enabled` set. Enabling the canvas preference lets
the helper's procedurally generated tracks cover more fixtures than the
same run without it (**59.10%**, 70 of 130).

Both parameterless `setLocalDescription()` variants passed every subtest,
as did the interop-2026 transceiver validation file. `RTCDataChannel-send`
passed 23 of 27 subtests. The remaining failures are concentrated in files
whose fixtures need real media capture: this headless environment has no
usable capture devices (`getUserMedia` rejects `NotSupportedError`, and the
GStreamer test source is not autopluggable here), so `addTrack` (1 of 12),
`removeTrack` (0 of 14) and `replaceTrack` (1 of 11) fail at fixture setup
rather than in WebRTC logic. The 7 December run had working capture, so
those files are not comparable across runs. One direction subtest failed
(`expected "inactive" but got "recvonly"`), and the data-channel files
still lose messages when channels are repeatedly created and closed on one
connection (SCTP stream-reset reuse race in `rtc-sctp`).

## 12 December 2026 WebRTC receivers and track events

The same build and settings scored **58.19%** across the same 10 receiver
and track-event test IDs, against **59.39%** on 7 December (37 of 73
subtests passing). Firefox 161.0 scored **96.67%** on those IDs. All
`RTCTrackEvent` constructor, `getTransceivers`, and interop-2026 transceiver
subtests passed, and `ontrack` passed 7 of 9. The files that scored zero
were again capture-blocked at fixture setup (`setRemoteDescription-tracks`
0 of 14, `remote-track-mute` 0 of 6, `RTCTrackEvent-fire` 0 of 9 with one
timeout), so the small net drop from 7 December is an environment
difference, not a receiver-logic regression: the remote-track-properties
files scored 50% and 67% here versus fully passing there, for the same
capture reason. Remote tracks are now created at `setRemoteDescription`
time from the backend's transceiver states and unmuted on first media via
`on_incoming_media`.

## 12 December 2026 canvas video capture and WebRTC

The same build and settings scored **65.67%** across the same 9 canvas and
WebRTC test IDs, against **94.79%** on 7 December (32 of 63 subtests
passing). Firefox 161.0 scored **100.00%** on those IDs. Both canvas tests
passed, as did `ontrack` (7 of 9) and most remote-track-property subtests.
The drop from 7 December is entirely the capture environment described
above: `setRemoteDescription-tracks` (0 of 14) and `replaceTrack` (1 of
11) cannot create their fixture tracks here, whereas they passed with
working capture on 7 December. Nothing in the canvas capture path itself
regressed in this round; the pure-Rust backend only replaces the WebRTC
transport, and canvas `captureStream()` still goes through the existing
GStreamer-backed capture stack.

## Media Source playback

The first Linux release build with Media Source Extensions ran 106 targeted WPT IDs on 6 December
2026 with eight headless browser processes and llvmpipe. The selection covered all 86 `media-source/`
IDs, 16 `FileAPI/url/` IDs, two HTML media-element event tests, and two Servo-specific tests.
The scores use the same weighting and Firefox 161.0 report as the 30 November full run.

| Initial test area | Tests | Armature | Firefox 161.0 |
|---|--:|--:|--:|
| Media Source Extensions | 86 | 10.48% | 79.03% |
| File API object URLs | 16 | 83.97% | 99.53% |
| HTML media-element event smoke tests | 2 | 75.00% | 100.00% |

Firefox had results for every standard test ID listed here. The WPT runner reported 39 Media Source
tests as crashes, including some at the runner's timeout. One captured core faulted in the GStreamer
MSE event task after a warning about joining its own thread. A separate live playback run logged a
`decodebin3` assertion during a stream-collection switch. The Linux integration defers native object
disposal to a separate thread and leaves initial track selection to the playback pipeline.

The split-track regression uses the WPT fragmented MP4 audio and video fixtures. It starts playback
and appends both initialization segments before sending the media fragments. In isolation, the
corrected test passed on the first release build by observing playback time, video dimensions,
and two active source buffers.

After the startup and teardown changes, the release build reran 28 IDs. Both Servo-specific
checks passed, including the split-track playback regression. The File API and HTML event
selections retained their initial scores. The HTML selection was
`event_loadedmetadata_noautoplay.html` and `event_playing.html` under
`html/semantics/embedded-content/media-elements/`.

The eight Media Source follow-up cases scored 0.00%, compared with 90.62% for Firefox on the
same IDs. The WPT runner reported `SourceBuffer-abort.html`, `URL-createObjectURL-revoke.html`,
`mediasource-activesourcebuffers.html`, `mediasource-addsourcebuffer-mode.html`,
`mediasource-endofstream.html`, `mediasource-multiple-attach.html`, and
`mediasource-seek-during-pending-seek.html` as crashes. No new operating-system core dump was
recorded during this follow-up. The remaining case, `mediasource-play.html`, failed during
explicit buffer removal.

In a live Linux check, YouTube played *Me at the zoo* past four seconds. *Big Buck Bunny*
stalled near 2.5 seconds after navigation in the same session. In a fresh session, it played
past five seconds at 854 × 480 and extended its initial 20-second buffer to over 24 seconds.

## Web Audio rerun

On 6 December 2026, the Linux release build at `e4b511993b2` scored **79.76%** across all
355 `webaudio/` test IDs and passed 5,611 of 5,872 reported subtests, with zero crashes.
Firefox 161.0 scored **72.65%** on the same IDs, a gap of 7.12 percentage points. The
four-worker run used a writable `XDG_CACHE_HOME` for GStreamer and alternate WPT server ports.
The README uses this Web Audio result. The whole-suite total comes from 30 November.

The 15-ID focused run and the area rerun passed all 60 render-size smoke assertions and the
oversized decode test. Separate tests covered context and worklet quantum sizes, suspending at a
custom quantum boundary, and rendering at 3 kHz and 768 kHz. The Servo check also verified the exact
output of a feedback loop using 13-frame quanta. All three Servo-specific IDs passed outside the
Web Audio score. The preceding variable-quantum release build at `9948625a6bf` scored **79.41%**
across the same 355 IDs with the older upper limit on offline sample rates.

Earlier on 6 December 2026, the Linux release build at `25d1f82478d` scored **77.36%** across all
355 `webaudio/` test IDs and passed 5,524 of 5,872 reported subtests, with zero crashes. The
four-worker run used a writable `XDG_CACHE_HOME` for GStreamer and alternate WPT server ports.
Firefox 161.0 scored **72.65%** on the same IDs, a gap of 4.71 percentage points. The three
Servo-specific IDs also passed.

The 83-ID focused run and the full area run both passed the processor lifetime, promise checkpoint,
and processor construction port tests. A source now becomes inactive exactly at its scheduled
boundary. Registering and returning a previously constructed processor preserves that object's
original port.

Earlier on 6 December 2026, the Linux release build at `181ca7c3e6a` scored **76.51%** across all
355 `webaudio/` test IDs and passed 5,518 of 5,872 reported subtests, with zero crashes. The
four-worker run used a writable `XDG_CACHE_HOME` for GStreamer and alternate WPT server ports.
Firefox 161.0 scored **72.65%** on the same IDs, a gap of 3.87 percentage points using unrounded scores.

Output selection added 14 passing IDL assertions. All three Servo-specific checks passed,
including sink change ordering, rendering with a silent sink, and cancellation of an outstanding
selection on close. These three IDs are outside the Web Audio score. A local Linux check selected
a named USB output and verified that an unknown device ID rejected the request while leaving
the active output selected. Several upstream sink ID tests use `getUserMedia()` to get device IDs
and still fail with MediaDevices disabled in the default WPT configuration.

Earlier on 6 December 2026, the Linux release build at `6166789bcb4` scored **76.51%** across all
355 `webaudio/` test IDs and passed 5,502 of 5,872 reported subtests. The run used four workers,
a writable `XDG_CACHE_HOME` for GStreamer, and alternate WPT server ports. Firefox 161.0 scored
**72.65%** on the same IDs, a gap of 3.86 percentage points. The interface exposure check and the
local script processing and feedback regression passed.

The AudioBufferSourceNode, ChannelMergerNode, and ConvolverNode active-processing tests passed
in the area run and the eight-ID focused run. The worklet parameter-array and unconnected-output
tests also passed in both runs.

Earlier on 6 December 2026, the Linux release build at `7166e9e9d3f` scored **76.01%** across all
355 `webaudio/` test IDs and passed 5,497 of 5,872 reported subtests. The run used four workers,
a writable `XDG_CACHE_HOME` for GStreamer, and alternate WPT server ports. Firefox 161.0 scored
**72.65%** on the same 355 IDs, a gap of 3.36 percentage points.

The regression for calling `resume()` and `suspend()` immediately after constructing an `AudioContext`
passed in both the 26-ID focused run and the area rerun. The Servo interface check and the regression
for legacy script processing and self-connected delays passed in the area rerun.

Earlier on 6 December 2026, the Linux release build at `151da8cf9aa` scored **75.02%** across all
355 `webaudio/` test IDs and passed 5,484 of 5,872 reported subtests. The run used four workers,
a writable `XDG_CACHE_HOME` for GStreamer, and alternate WPT server ports to avoid local port
collisions. Firefox 161.0 scored **72.65%** on the same IDs. Armature led by 2.37 percentage points.
The interface exposure check and the local script processing and feedback regression also passed.

The AudioWorklet shared-port and processor-port subtests passed, as did the media-element tests for
CORS redirects, opaque responses, and volume changes on a file-backed element. The convolver
processed silent input without a crash. A 52-ID targeted repeat covered these areas and both local
regressions. Active processing tests reported incorrect channel counts after upstream audio
stopped. Some output-selection tests depend on `navigator.mediaDevices`, and the media stream source
constructor test depends on `canvas.captureStream()`.

With the CSS Paint Worklet preference enabled, the CSS Paint IDL check passed. Of the two rendering
checks, `valid-image-before-load.https.html` returned a comparison failure after timing out in the
baseline, and `background-image-multiple.https.html` timed out in both runs.

Earlier on 6 December 2026, the Linux release build at `157b45d781a` scored **65.76%** across all
355 `webaudio/` test IDs and passed 5,251 of 5,752 reported subtests. The run used four workers and a
writable `XDG_CACHE_HOME` for GStreamer. Firefox 161.0 scored **72.65%** on the same 355 IDs, a gap
of 6.88 percentage points.

The delay feedback and legacy script-processor rendering tests passed. The Servo-specific interface
check and the regression for zero-channel processors, graph changes from a script callback, and
self-connected delays also passed. The two Servo-specific IDs are outside the Web Audio score.
The media-element script-processor test received audio, but its recorded samples differed from the
reference. The media-stream volume subtest timed out.

The 5 December release build scored **64.07%** across the same 355 IDs and passed 5,182 of 5,748
reported subtests. Its targeted regression covered stereo compression and look-ahead in offline
and live audio graphs.

## Historical Servo comparison

The README's Servo gains use the published 7 November scores and the 30 November Armature results restricted
to the 7 November selection. We reconstructed that selection from the manifests and `tests/wpt/include.ini`
at `568f69bdeac`. The reconstruction matches the originally published count for every area. All 61,548 IDs
appear in the 30 November run. The later run adds 47 CSS tests, 11 SVG tests, 19 Servo-specific tests and
598 WebNN tests. The gains use the published Servo scores at their original one-decimal precision. Some tests
have changed since the baseline, including clipboard tests whose IDs stayed the same.

The 7 November 2026 baseline measured upstream Servo at the fork point (`90c3f623175`, 30 October 2026)
and Armature at `568f69bdeac` on the same machine. The historical total covers 61,548 tests, with 2,088,378
passing subtests for Armature and 2,024,608 for upstream Servo. The table preserves that comparison and
the subsequent focused updates. Its CSS row carries the 15 November Armature score and the upstream and
subtest figures from the earlier run. Its Clipboard row uses the 24 November Windows Armature score.
The historical Firefox figures use Firefox 160.0.1. [Public Firefox 160.0.1 report](https://storage.googleapis.com/wptd/056c528ccb5844b01628e0cd667520535dee16cc/firefox-160.0.1-linux-22.04-d60efb357b-summary_v2.json.gz)

| Area | Tests | Firefox | Upstream Servo | Armature | Change (points) | Subtests newly passing |
|---|--:|--:|--:|--:|--:|--:|
| CSS | 29,542 | 84.0% | 67.0% | **78.87%** | +11.9 | +23,261 |
| HTML | 10,253 | 81.0% | 66.7% | 68.1% | +1.4 | +18,030 |
| WebGL conformance | 2,939 | 97.3% (2,539/2,939) | 40.5% | **82.2%** | +41.7 | — |
| Referrer Policy | 1,483 | 93.5% | 86.3% | 87.0% | +0.7 | +11 |
| SVG | 1,411 | 89.1% | 24.9% | 46.7% | +21.8 | +3,658 |
| Encoding | 1,345 | 99.3% | 98.3% | 98.3% | +0.0 | +9 |
| Servo-specific tests | 1,229 | 63.4% | 75.6% | 75.6% | -0.0 | +4 |
| Fetch | 957 | 83.4% | 66.6% | 66.8% | +0.2 | +47 |
| Content Security Policy | 918 | 88.0% | 79.5% | 80.0% | +0.5 | +10 |
| Editing | 860 | 90.0% | 49.8% | 51.4% | +1.6 | +8,857 |
| DOM | 845 | 85.8% | 76.3% | 85.9% | +9.6 | +2,107 |
| IndexedDB | 820 | 99.3% | 57.4% | 57.4% | +0.0 | +0 |
| WebSockets | 799 | 86.1% | 68.1% | 68.1% | +0.0 | +0 |
| MathML | 624 | 84.1% | 45.6% | 46.8% | +1.2 | +40 |
| WebAssembly | 615 | 85.4% (537/615) | 65.3% | 68.9% | +3.6 | +449 |
| XMLHttpRequest | 440 | 97.5% | 92.1% | 93.8% | +1.7 | +88 |
| Mixed Content | 388 | 96.1% | 87.6% | 87.4% | -0.1 | -1 |
| Shadow DOM | 366 | 75.5% | 67.3% | 68.2% | +0.9 | +28 |
| Web Audio | 355 | 72.6% | 58.9% | 62.0% | +3.1 | +126 |
| Workers | 336 | 95.4% | 91.8% | 92.1% | +0.3 | +1 |
| Web Crypto | 334 | 66.9% | 97.5% | 99.4% | +1.9 | +2,036 |
| Streams | 317 | 93.4% | 91.6% | 94.1% | +2.4 | +320 |
| Trusted Types | 249 | 99.4% | 86.7% | 89.2% | +2.6 | +85 |
| Web Animations | 204 | 91.1% | 27.6% | 86.7% | +59.1 | +3,479 |
| Custom Elements | 203 | 95.0% | 76.1% | 79.5% | +3.4 | +156 |
| Upgrade Insecure Requests | 197 | 50.7% | 73.6% | 73.1% | -0.5 | -6 |
| DOM Parsing | 94 | 52.9% | 43.5% | 48.8% | +5.2 | +51 |
| Compression Streams | 78 | 94.9% | 70.2% | 73.7% | +3.5 | +63 |
| Clipboard | 61 | 63.7% | 25.8% | **100.0%** | +74.2 | — |
| Focus | 43 | 90.7% | 60.9% | 60.9% | +0.0 | +0 |
| Scroll-driven Animations | 17 | 100.0% | 21.6% | 100.0% | +78.4 | +372 |
| WebNN | 598 | 0.4% | — | **89.9%** | — | +12,772 |
| Everything else | 3,604 | 79.8% | 69.5% | 69.6% | +0.1 | +606 |
| **Total** | **61,548** | **84.5%** (61,124/61,602) | **66.5%** | **69.5%** | **+2.9** | **+63,770** |

- The Armature WebGL score comes from a full `_webgl` run on 11 November 2026 at `5b9c25bdcbb`: 2,415.7
  passing-test equivalents across 2,939 tests. Its upstream score comes from the 7 November run; the two scores
  were not measured as a pair. The subtest difference was not recalculated. The historical Total row uses the
  earlier WebGL result.
- Both builds ran the same tests, including the directories that Armature added to `include.ini` and upstream
  Servo skips (all of `web-animations`, and CSS directories whose properties Armature enables). Tests that set a
  preference only Armature has (Observable, popovers, `ProcessingInstruction` attributes, ARIA reflection) error on
  the upstream build, whose engine lacks those features anyway.
- The Armature run matched the expectations recorded in `tests/wpt/meta` for all but about 450 tests, most of them
  WebGL conformance tests and tests that depend on the fonts of the machine, so the scores should be close to what
  Servo's CI would measure.
- The WebAssembly, XMLHttpRequest, Shadow DOM and Web Audio rows were re-measured on 11 November 2026 at
  `f41ea979ea2`, running only those directories (and WebSockets and MathML). Their upstream columns come from the
  7 November run, so their "newly passing" counts are the earlier counts plus the expectations cleared since, and the
  total row was adjusted from those rows rather than from a new full run. The WebSockets and MathML rows are
  unchanged: no work went into them, and a MathML rerun differs from the recorded expectations in about 140
  subtests that depend on the machine rather than on Armature's changes.
- Apart from the updated WebGL row, the table predates the SVG hit-testing, path DOM, image sizing, non-scaling stroke,
  canvas image, focus, conditional processing, SMIL, image rendering keywords and filtered child selector invalidation
  work, as well as the final HTML reflection fixes; their gains are not included in those historical scores.
- Areas that went down: 7 subgrid reftests that passed only because upstream Servo rejects `subgrid` (Armature parses
  it, but layout does not support it), two `skew()` reftests whose edges differ by one colour step since SVG images
  are sized differently, and three `css-viewport` tests that upstream Servo passes only because it ignores `zoom` in
  both the test and the reference. The other small drops in the table (Upgrade Insecure Requests, Mixed Content and a
  few single tests) come from tests that crash,
  time out or fail intermittently when the whole suite runs.
- The WebNN row was measured on 15 November 2026 by running only `webnn/` (598 tests, counting the `?cpu`, `?gpu`
  and `?npu` variants separately). Upstream Servo has no WebNN and does not run these tests, so it has no upstream
  score, and the row is not included in the Total.

## Targeted HTML and clipboard runs

On 22 November 2026, the 10,601 tests under `html/` went from 67.9% to 79.8% after changes to canvas,
`dir`, body margins, lazy loading, render blocking, preload scanning, form controls, pseudo-classes, history,
templates and editing attributes. On 23 November, changes ported from Gecko for form controls, charset detection,
media and text tracks raised the score to 80.05%. Fixes for modal dialogs, the top layer, and canvas text and patterns
raised it to 81.11%. [HTML changes](html.md)

On 24 November 2026, the Windows release build passed all 61 `clipboard-apis/` test cases and all
247 subtests. The previous Armature build fully passed 13 of 61 test cases and scored 27.4% with
partial credit. The current suite checks CSS preservation and sanitization in HTML and SVG and
delegates `clipboard-write` to the cross-origin frame used to test write cancellation.

## Firefox reference

The historical Firefox 160.0.1 comparison matches full WPT test IDs, including URL variants. It uses the selected test
types (`testharness`, `reftest`, `wdspec` and `crashtest`) from the tracked WPT manifests and filters
them through `tests/wpt/include.ini`. The same ID can refer to different test revisions in the public
run and Armature's checkout.

- The public Ubuntu run supplies results where available. On 24 November 2026, a headless Firefox
  160.0.1 run on Windows 11 selected the 4,800 missing or skipped IDs at `a9a59f478` with 12 workers.
  It recorded 4,322 results in 56 minutes, including 217 timeouts. The WebGL metadata disabled 400
  tests, and 78 WebAssembly tests require a JavaScript shell. Those 478 skips are excluded from scores.
- Most rows use the repository's earliest available snapshot, `91ff4d1d6`. The CSS and WebNN rows use
  `a9a59f478`. The Firefox CSS reference has 29,211 selected IDs and the Servo-specific row has 1,248.
- The Firefox Total covers 61,124 of the 61,602 IDs selected at `91ff4d1d6`, including 4,311 Windows
  results. The original 61,548-test Servo run had 35 fewer CSS tests and 19 fewer Servo-specific tests,
  and the raw list of test IDs is unavailable in the repository. The reconstruction above uses the archived
  test selection at `568f69bdeac`.

## 18 December 2026 targeted rerun

After origin/main was merged and native inline SVG became the default, the release build ran the included
IndexedDB, Fetch, Resource Timing, Navigation Timing, High Resolution Time, Clipboard, SVG, CSS Transforms and
Cookie Store tests on x86-64 Linux, headless, with eight workers. The 87 tests that failed against their
recorded expectations were rerun with four workers. They failed the same way on an origin/main build, so their
expectations were updated. The SVG, Fetch, IndexedDB and Clipboard rows in the README use this run: SVG 89.78%
on 1,422 IDs, Fetch 82.35% on 957, IndexedDB 95.54% on 820 and Clipboard 93.40% on 61. The rows they replace
(97.96%, 98.22%, 99.88% and 91.80%) were edited on 4 December without a recorded run and did not reproduce on
origin/main. CSS Transforms scored 91.54% on 933 IDs and Cookie Store 98.68% on 76. The whole-suite total is
still the 30 November full run.

## SVG rerun history

On 30 November 2026, two headless software-rendered runs each covered 4,658 tests at the same build.
The selection included all 1,422 SVG tests, 3,228 CSS tests from image, filter, masking, transform
and sizing directories, and 8 related HTML, canvas, beacon and resource timing tests.

| Selection | Tests | SVG parser for inline SVG | Native inline SVG |
|---|--:|--:|--:|
| SVG | 1,422 | 89.00% | 89.93% |
| Selected CSS tests | 3,228 | 76.54% | 77.91% |
| Total | 4,658 | 80.39% | 81.61% |

On the 1,401 SVG tests shared with Firefox 161.0, the respective Armature scores were 89.30% and
90.24%. Firefox scored 89.73%. The two recorded crashes in each mode were in CSS tests for video
clipping and multipart images. The native mode is now the default.

The final release build with WebAuthn scored **89.79%** on the same 1,422 SVG tests. All
subtest results contributed the same aggregate score as in the comparison above. Six SVG text
reftests changed outcomes between runs, and the final SVG run recorded zero crashes.

In the native mode, the translate animation reftest paints the animated rectangle at the expected
position, with the authored size of 100 by 100 pixels. Its reference specifies 200 by 200 pixels.
Firefox 161.0 also reports a failure for that test. Two font-dependent reftests and the
`tabindex-focus-flag.svg` test driver case varied across runs.

On 30 November 2026, two headless runs on the unified SVG implementation each covered 1,823 tests,
including 1,422 SVG tests. Among the SVG tests, the default run scored 88.34% and the run with
`layout_servo_svg_enabled` scored 89.18%. On the 1,401 SVG IDs shared with Firefox 161.0, the same runs
scored 88.63% and 89.48%, respectively. Firefox scored 89.73% on those IDs.

On 29 November 2026, `./mach test-wpt --release --processes 8 svg` and the same command with
`--pref layout_servo_svg_enabled` each ran 1,422 tests. The comparison uses the 1,401 IDs present in the
[Firefox 161.0 stable Ubuntu 22.04 report](https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz).
On those IDs the integrated renderer scored 88.482% with the pref off and 89.274% with it on. Firefox scored
89.728%. Before integration, two native runs scored 89.702% and 89.202%, with all differences between those runs
coming from text reftests.

## Focus rerun history

On 30 November 2026, the existing Windows headless release binary scored **58.53%** across the 43 test IDs
in `focus/`. The run after the focus-chain changes scored **95.35%**, with 41 IDs fully passing. The run
after separating WebDriver frame selection from DOM focus scored **97.67%**. The final run scored **98.84%**,
with 42 IDs fully passing and one of two subtests passing in the remaining ID.
These runs use the per-ID weighting described in the README. The Firefox and upstream Servo columns reuse
the historical measurements, and the whole-suite total predates this rerun.

The iframe-switch event test also passed all four subtests on four isolated reruns after the browser
began reporting outstanding input outcomes when a frame closes during a click.

In `iframe-activeelement-after-focusing-out-iframes.html`, the outer popup sometimes processes the child's
readiness message before the outer `load` handler registers its focus listener. Diagnostics showed that
the parent input took focus before that listener was installed. Waiting for both readiness signals made
both subtests pass on two diagnostic reruns. The conformance score uses the original test fixtures.

## CSS rerun history

A CSS-only rerun on 12 November 2026 at `cd542dc6879` selected 29,199 tests and scored **71.3%** (20,829.7
test-equivalents passing, with eight skipped tests counted as nonpassing). This is one Armature run; the upstream
comparison above remains the 7 November measurement.

Work on non-replaced `aspect-ratio` raised the `css-sizing/aspect-ratio` directory from 150.75 to 211.594 passing
test-equivalents out of 295 tests. A CSS rerun on 13 November selected 34,847 tests; restricted to the same 29,199
test IDs as the 12 November run, it scored **71.6%** (20,914.5 test-equivalents passing, up 84.8). The expanded
selection includes directories skipped by `include.ini` and is not used for this comparison.
After the block-flow absolute alignment change, a targeted `css-position` and `css-align` rerun gained two passing
reftests across 687 common tests (499.122 to 501.122 test-equivalents), with no measured regressions in that set.
After that change and the SVG `transform-box: fill-box` fix, another CSS rerun selected the same 34,847 tests. On
the original 29,199 test IDs, it scored **71.8%** (20,965.5 test-equivalents passing, up 51.0 from the preceding
rerun), with no tests regressing. The two fixes account for 49 newly passing reftests; two unrelated reftests also
passed in this run and on a focused repeat, but may vary between runs.

After counter resolution and named counter-style rendering, a four-chunk CSS rerun covered the same 34,847 test
IDs. On the original 29,199 IDs, it scored **72.3%** (21,107.8 test-equivalents passing, up 142.3 from the preceding
rerun). A later four-chunk CSS rerun, after the shadow-tree counter fixes, quote-depth resolution, and emergency
wrapping at grapheme boundaries, covered the same 34,847 test IDs. On the original 29,199 IDs, it scored **72.7%**
(21,213.5 test-equivalents passing, up 105.7). Across the expanded selection, 113 previously failing reftests passed;
the largest groups were `css-text` (54), `css-content` (28), and `CSS2` (17). Three previously passing reftests failed in
the full run but all passed on a focused rerun; their full-run failures appear intermittent.
A subsequent block-container `margin-trim` change made 32 of 106 focused `css-box/margin-trim` tests newly pass, with no
status regressions. That directory is excluded by `include.ini`, so these gains are outside the 29,199-test score.
After principal writing-mode propagation and vertical absolute-position fixes, a four-chunk CSS rerun again covered
34,847 IDs. On the original 29,199 IDs, its raw score was **72.76%** (21,245.9 test-equivalents passing, up 32.3).
Thirty-three previously failing `css-writing-modes` reftests passed. Twelve previously passing tests that crashed or
timed out in the full run passed on an isolated rerun; substituting only those verified results gives **72.80%**
(21,257.9 test-equivalents, up 44.3). Four `css-inline` baseline variants and one vertical relative-position reftest
failed again on a focused rerun. The expanded selection also includes the 32 `margin-trim` gains noted above.
An additional focused run of all 934 `css-overflow` tests after direct-line clamping and ellipsis support gained
22.4 passing test-equivalents, including 21 previously failing `line-clamp` reftests and legacy shorthand parsing
subtests, with no status regressions. These gains are not yet included in the full CSS score above.
A later 324-test `line-clamp` rerun gained one more passing reftest after exporting the baseline of the last retained
line from an inline block. The popover case changed from TIMEOUT to FAIL when experimental WPT runs enabled popovers;
no previously passing test regressed. This gain is also outside the full CSS score above.
A focused run of all 320 `css-conditional/container-queries` tests after enabling `@container` rules and post-layout
query evaluation rose from 111.98 to 208.33 passing test-equivalents, up 96.35. It gained 449 passing subtests and
lost six, while the same three tests timed out in both runs. These gains are also not yet included in the full CSS
score above.
A focused CSS Cascade rerun after enabling `@scope` rose from 114.02 to 135.99 passing test-equivalents across
157 tests, up 21.97. Eight related tests in CSS Nesting, CSSOM, Selectors and CSS Mixins rose from 5.25 to 5.93,
up another 0.68. Across both sets, 206 subtests newly passed and three previously passing subtests failed. These
gains are not yet included in the full CSS score above.
CSS Typed OM transform values made the 244 explicitly selected style property tests rise from 0 to 164.07 passing
test-equivalents on the same test IDs as the expanded CSS baseline. The 12 direct transform suites rose from 0 to 12,
with every subtest passing. The property directory remains excluded by `include.ini`; the 12 direct suites are now
included. These focused gains are outside the full CSS score above. Five property files still error while
constructing unsupported `<position>` values; many other property subtests need `computedStyleMap()`.
Enabling the existing popover API for experimental WPT runs and using the initial containing block as a top-layer
box's static-position rectangle raised a focused 278-test CSS Position and CSS Containment set from 150.54 to
158.54 passing test-equivalents. Four of the eight newly passing tests are in the default CSS selection; the four
content-visibility tests are excluded by `include.ini`. These gains are outside the full CSS score above.
A later 1,737-test writing-mode, static-position and grid-alignment run found 34 FAIL-to-PASS and four
TIMEOUT-to-PASS changes after correcting the bidi order and vertical-rl static position of absolutely positioned
boxes. All 20 newly passing reftests with stale failure expectations passed on a focused repeat, and their
expectations were removed. Two tests that passed in the earlier full CSS run failed in this sweep: the orthogonal
float case fails identically on the unmodified build, while the vertical relative-position case passes on an
isolated repeat. These focused gains are outside the full CSS score above.
A full CSS sweep later on 13 November selected 34,847 tests. Restricted to the original 29,199 IDs, it scored
**73.35%** (21,418.5 test-equivalents passing, raw). Three tests that passed in the preceding full run and failed in
this sweep passed on an isolated repeat. Five other apparent passing-to-failing cases failed again on repeat; the
orthogonal float case and four vertical baseline cases also fail identically with the pre-patch layout build. The
expanded selection is not used for the comparable score; the new sweep includes the default-selected tests from the
focused batches above.
A full CSS sweep after enabling grid lanes again selected 34,847 tests. Restricted to the original 29,199 IDs, it
scored **74.12%** (21,642.2 test-equivalents passing, raw), up 223.7 from the preceding full run. Grid-lanes tests
account for 222.8 of that gain. Nine tests outside the grid-lanes directory had different top-level statuses, with
almost no net weighted change. A focused repeat confirmed two new failures and one new pass in grid-lanes gap
decorations; the other status changes did not reveal a new stable failure.
After correcting vertical logical-to-physical geometry, the same 34,847-test CSS selection scored **74.36%** on the
original 29,199 IDs (21,713.8 test-equivalents passing, raw), a gain of 71.6 over the grid-lanes run. The largest
weighted gain was 65.7 in `css-writing-modes`; `css-align` gained 13.0, while several vertical text and containment
cases regressed. Focused reruns confirmed the changed results used for expectation updates.
Sizing orthogonal in-flow blocks in their own writing mode raised the comparable score to **74.69%** (21,808.4
test-equivalents passing, raw), a gain of 94.6. The largest gain was 84.8 in `css-writing-modes`, including 99
reftests changing from failure to pass. A focused repeat confirmed the new shrink-to-fit, border, padding, resize,
grid, and text failures. The final full sweep also had intermittent crashes in unrelated modules; crash results
were excluded from expectation updates.
Resolving an orthogonal flow block's intrinsic contribution on the parent's inline axis raised the comparable score
to **74.75%** (21,827.1 test-equivalents passing, raw), a further gain of 18.7. Writing modes gained 16.5, including
the shrink-to-fit cases where the earlier sizing path contributed the child's inline size instead of its block size.
The full-run score includes unrelated intermittent results; expectation updates use only the gains confirmed by a
focused repeat.
Resolving `line-clamp: auto` against the used block-size limit raised the comparable score to **74.81%** (21,844.7
test-equivalents passing, raw), a further gain of 17.6. Fifteen previously failing line-clamp reftests passed in a
324-test focused run with no regressions. Other full-run changes were intermittent and were not used for expectation
updates.
Counting only non-phantom lines and rendering custom block ellipsis strings raised the comparable score to
**74.84%** (21,853.6 test-equivalents passing, raw), a further gain of 8.9. Nine line-clamp reftests passed in the
focused and full runs without a focused regression; the small changes elsewhere in the full run were intermittent.
Making room for a block ellipsis at direct-text soft wrap points and trimming trailing whitespace raised the
comparable score to **74.86%** (21,859.7 test-equivalents passing, raw), a further gain of 6.1. Six line-clamp
reftests passed in both the focused and full runs. Two other full-run regressions passed on a focused repeat and were
excluded from expectation updates.
Aligning trailing items in auto-sized column grid lanes raised the comparable score to **74.88%** (21,863.5
test-equivalents passing, raw), a further gain of 3.8. Four grid-lanes reftests passed in the 1,005-test focused run
and the full CSS run, with no grid-lanes status regressions. Unrelated full-run status changes were excluded from
expectation updates; the filter-effects regression passed on a focused repeat.
Parsing `grid-lanes-direction` and honoring its row, column, track-reverse, and fill-reverse values raised the
comparable score to **74.93%** (21,877.6 test-equivalents passing, raw), a further gain of 14.2. The 1,005-test
grid-lanes run gained 19.5 test-equivalents with no regressions in that directory. Seven unrelated full-run losses
returned to passing status on a focused repeat and were excluded from expectation updates.
Mapping vertical Grid tracks and item boxes to their physical axes raised the comparable score to **75.20%**
(21,956.7 test-equivalents passing, raw), a further gain of 79.0. The 2,516-test Grid run gained 74.8
test-equivalents, with 14 reftests newly passing and one Grid Lanes alignment reftest regressing. That remaining
case exposes an intrinsic-size gap for vertical Grid Lanes. Other apparent full-run losses returned to their prior
results on a focused repeat and were excluded from expectation updates.
Using logical block margins in the user-agent stylesheet and synthesizing a central baseline for replaced inline
boxes in vertical text raised the comparable score to **75.42%** (22,020.7 test-equivalents passing, raw), a further
gain of 64.0. The 1,247-test writing-modes run gained 65.0, with 67 reftests newly passing and two text-combine
reftests regressing. Unrelated apparent full-run losses returned to their prior results on a focused repeat and were
excluded from expectation updates.
Keeping a leading out-of-flow block in a clamped block's direct inline formatting context makes four abspos and
fixed-position reftests pass in the 324-test `line-clamp` run, with no regressions there. The next full CSS run
measured **75.44%** (22,029.0 test-equivalents passing, raw). Its 8.3 increase includes 4.3 test-equivalents of
changes in unrelated tests; only the four repeatable line-clamp passes are attributed to this change.
When `line-clamp` specifies both a line count and `auto`, layout now uses the earlier of the line-count and block-size
limits. The 324-test `line-clamp` rerun gained one passing reftest (`line-clamp-041.html`) with no regressions. This
focused gain has not been included in a full CSS rerun.
Experimental `flex-wrap: balance` distributes items across lines by minimizing squared unused space, with
`flex-line-count` setting a minimum. Intrinsic main and cross sizes account for balanced lines, and flex items use
the space available on each line when measuring their content. The 1,419-test `css-flexbox` run gained 41.0 passing
test-equivalents against the last full CSS run, including 35 newly passing reftests, with no status regressions.
Together with the preceding line-clamp gain, the projected comparable CSS score is **75.59%** (22,071.0 of 29,199
test-equivalents); these focused gains have not yet been measured in a full CSS rerun.
Implementing predefined Greek, kana, CJK, Armenian, Georgian, and Hebrew counter styles, plus custom additive
systems and named fallbacks, raised the 259-test `css-counter-styles` run from 98.59 to 148.59 passing
test-equivalents. The 225-test `css-lists` run gained another 4.0; neither directory had a status regression.
Including these 54.0 focused gains, the projected comparable CSS score is **75.77%** (22,125.0 of 29,199
test-equivalents); these gains have not yet been measured in a full CSS rerun.
The required limited-range Japanese, Korean, and Chinese longhand counter styles added 48.0 more passing
test-equivalents in a 484-test `css-counter-styles` and `css-lists` rerun, with no status regressions. The projected
comparable CSS score is **75.94%** (22,173.0 of 29,199 test-equivalents); these focused gains also await a full CSS
rerun.
Applying custom `@counter-style` marker prefixes and suffixes raised the 484-test `css-counter-styles` and `css-lists`
run by another 16.0 passing test-equivalents with no status regressions. A focused 382-test CSS2 Lists and Generated
Content run after the counter-style changes gained 9.0 more test-equivalents against the last full CSS run, also with
no regressions. These disjoint gains project a comparable CSS score of **76.02%** (22,198.0 of 29,199
test-equivalents); a full CSS rerun has not yet measured them.
Custom `@counter-style` negative, range, and pad descriptors, including overrides on `extends` styles, raised the
same 484-test counter-style and list run by 11.0 more test-equivalents with no status regressions. The projected
comparable CSS score is **76.06%** (22,209.0 of 29,199 test-equivalents); a full CSS rerun is still pending.
Grid Lanes now limits automatic placement to the template's lanes, chooses the next lane when heights tie, and
stretches auto-sized items across their row span. Auto-sized row-lane containers include their lane tracks. The
1,005-test `grid-lanes` run gained 25.97 passing test-equivalents against the last full CSS run, with 24 tests and 23
subtests newly passing and no status regressions. A subsequent full `css` run measured **75.73%** (22,121.0 of 29,211
test-equivalents) for the tests selected by the current `include.ini`, and **68.56%** (23,889.5 of 34,847) across all
explicit CSS tests. Earlier focused projections counted gains in `css-counter-styles`, which `include.ini` skips.
Clamping a negative `calc()` weight in additive counter symbols to zero restores the passing
`css-values/negative-calc-to-non-negative-integer.html` reftest. The 484 counter-style and list tests retain their
previous results; a full CSS rerun after this final fix is pending.

On 15 November 2026, on a new machine, a full `css` run selected 29,542 tests through the current `include.ini` and
measured **75.66%** (22,351.3 test-equivalents) before further work. After the changes below, the same selection
measured **77.75%** (22,970.2), a gain of 618.9. The largest contributions were gap decorations (about 270 across
`css-gaps` and Grid Lanes), `corner-shape` and polygon `clip-path` (about 100), visible control characters (61), SVG
pattern sampling (36), `mask-image` (36), gap decoration interpolation (22), SVG image root backgrounds (21) and
`:focus-within` (18). The few tests that changed from passing to failing in the full run are listed with the
remaining work below.

The CSS gains come mostly from Stylo features that Armature enables and from the Web Animations API, which the
interpolation tests throughout `css/` use, and whose `CSSAnimation` and `CSSTransition` objects most of
`css-animations` and `css-transitions` test. These are the CSS modules with the most subtests newly passing:

| CSS module | Tests | Upstream Servo | Armature | Change (points) | Subtests newly passing |
|---|--:|--:|--:|--:|--:|
| `motion` | 46 | 20.6% | 97.4% | +76.8 | +4,844 |
| `css-fonts` | 559 | 66.0% | 71.7% | +5.7 | +1,551 |
| `css-transforms` | 933 | 70.4% | 80.2% | +9.8 | +1,410 |
| `css-shapes` | 70 | 33.1% | 89.3% | +56.1 | +1,357 |
| `css-backgrounds` | 875 | 65.3% | 83.2% | +17.9 | +1,294 |
| `css-sizing` | 760 | 67.7% | 69.3% | +1.6 | +1,205 |
| `filter-effects` | 397 | 51.7% | 56.8% | +5.2 | +1,116 |
| `css-grid` | 2,516 | 49.1% | 49.6% | +0.5 | +887 |
| `css-ui` | 1,077 | 89.6% | 91.7% | +2.1 | +848 |
| `css-borders` | 296 | 21.9% | 23.3% | +1.4 | +770 |
| `css-text` | 1,983 | 72.3% | 73.4% | +1.1 | +750 |
| `selectors` | 833 | 70.0% | 78.9% | +8.9 | +710 |
| `css-text-decor` | 366 | 40.7% | 45.4% | +4.7 | +682 |
| `css-animations` | 209 | 55.7% | 84.7% | +29.0 | +614 |
| `css-multicol` | 171 | 88.7% | 95.8% | +7.0 | +554 |
| `css-lists` | 225 | 55.2% | 59.5% | +4.3 | +511 |
| `css-scroll-snap` | 28 | 25.0% | 92.9% | +67.9 | +350 |

## 13-december-2026-capture-streaming-and-webrtc-close

Targeted reruns on the new backends (default `media-ffmpeg` servoshell build, pure-Rust WebRTC transport),
run with `--pref dom_webrtc_enabled --pref dom_webrtc_transceiver_enabled`:

- `mediacapture-streams` smoke set (`MediaDevices-enumerateDevices`, `MediaDevices-getUserMedia`,
  `MediaDevices-getSupportedConstraints`, `MediaStreamTrack-getSettings`): per-file scores 17/17, 3/4, 2/8
  and 8/18 subtests (61.11% mean per-file fraction). This machine has a working audio input but no camera
  (`/dev/video*` absent), so every video-device subtest fails with a spec-correct `NotFoundError`; all
  audio-path subtests pass except none outstanding. On a machine with a camera the video subtests exercise
  the same code paths (device selection by exact `deviceId`, `getSettings()` width/height/frameRate/
  deviceId/groupId/facingMode/resizeMode, frame delivery to `<video>`).
- `webrtc/RTCDataChannel-close.html`,
  `webrtc/RTCDataChannel-bufferedAmount.html`,
  `webrtc/RTCPeerConnection-restartIce.https.html`,
  `webrtc/RTCPeerConnection-restartIce-onnegotiationneeded.https.html`,
  `webrtc/RTCDataChannel-iceRestart.html`,
  `webrtc/RTCDataChannel-send.html`: data-channel create/close cycling, PC-close sender-side
  error+close sequencing, `bufferedAmountLowThreshold` forwarding and most restartIce subtests pass.
  Remaining failures: partial-restart ufrag adoption in answers (the `rtc` core tracks a single
  credential pair, so a per-section partial restart cannot be adopted section-by-section), receiver-side
  `error` on peer-PC abort (the core emits the same close event for abort and graceful reset), negotiated
  channel close not reaching the remote end (the core does not deliver a reset for negotiated streams),
  the rebundled-mid unordered-send scenario in `RTCDataChannel-send.html`, and ICE-restart step-by-step
  data flow in `RTCDataChannel-iceRestart.html`. These directories are not in `tests/wpt/include.ini`,
  so no expectation files were recorded for them.
- Unit tests: `servo-media-rust` 12 passed (including chunked-push streaming-before-EOS, live
  video-stream BGRA delivery and Opus-ogg decode), `servo-media-ffmpeg` 1 passed.

## 19-december-2026-select-options-length

Targeted run on the release build, one WPT job at a time:

- `html/select/options-length-too-large.html`: previously recorded as `CRASH` (the browser stopped responding
  while setting `options.length` to 100,000); now passes all 5 subtests. The expectation file was removed.
- `css/selectors/invalidation` (the whole directory, 145 test files): the `:has()` invalidation expectations that
  exist still match. A rerun of `html/select/options-length-too-large.html`,
  `css/selectors/invalidation/has-sibling-insertion-removal.html` and
  `css/selectors/invalidation/has-in-adjacent-position.html` reports "3 ran as expected".

The README conformance scores are unchanged: this was a targeted run, not a full-suite run.
