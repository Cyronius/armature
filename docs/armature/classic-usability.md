# Making Classic usable every day

## Daily-driver review · 22 December 2026

Branch `origin/improvement/classic-daily-driver` from `66a630e6e20`. [Open the comparison guide](../../etc/classic/README.md).
The [first matching heading](classic-review/workflows/1-1.png) stays visible while typing.
Compare the [old result](classic-review/workflows/1-0.png) and [Firefox](classic-review/workflows/1-2.png).

### Independent baseline

Method: dual-agent (A: alex0, jordan0, sam0, riley0, casey0, heavy0, convert0 · B: detector0)

Each reviewer drove their own isolated Classic and Firefox windows at 1000 × 740 on software
Xwayland. These are independent heuristic judgments of tested tasks. Initial Classic includes
the earlier strip and recovery work below. The older installed release is the website baseline.
H1–10 follow Impeccable's Nielsen rubric in order. Scores are out of 40.

| Persona | Classic H1–10 | Classic | Firefox | Workflow and principal friction |
|---|---|---:|---:|---|
| Alex | 2 3 2 3 2 3 3 3 2 3 | 26 | 35 | Jump to section 74, switch tabs and resume typing. Draft lost and same-title history indistinguishable. |
| Jordan | 2 3 3 2 2 2 3 3 2 2 | 24 | 33 | Follow a link, go back, search and bookmark. Find obscured text. Hover gave little guidance. |
| Sam | 2 3 2 2 1 2 2 3 2 2 | 21 | 33 | Ctrl+B followed by typing changed a page form. Toolbar traversal stopped at Menu. |
| Riley | 2 3 2 2 2 3 3 3 3 2 | 25 | 33 | Escape during a 3.5 s response delay failed to stop navigation. |
| Casey | 2 4 2 2 2 3 3 3 1 3 | 25 | 35 | Switching tabs carried Find to an unrelated page. Reopening lost form text. |
| Heavy daily driver | 2 3 2 2 2 2 2 3 1 2 | 21 | 34 | 25 tabs, two windows. Opening 24 links required 23 trips back. Search overlooked the other window. |
| Firefox convert | 2 3 3 2 2 3 3 3 2 2 | 25 | 34 | Middle-click switched tabs. A failed Find retained the previous highlight. |

Mean Classic **23.9**, Firefox **33.9**. The goal requires 36 and every persona at least 32.
The compact frame, simple home, visible focus rings, menu grouping and shortcut hints helped.
The static detector reported zero flags on the frozen HTML copy. No overlay or screen reader
was attached. The Firefox scores are context for these reviews. The target stays fixed.

### Initial backlog and Round 1 status

Frequency is the number of reviewers who reproduced a symptom, not a prevalence estimate.
Within severity, prioritize unintended edits or lost work, then repeated interruptions.

| ID | Severity | Reports | Impact and verification | State |
|---|---|---:|---|---|
| UX-01 | P1 | 1 | [Ctrl+B changed Notes](classic-review/workflows/2-0.png). Search should leave the draft intact. | [Round 1 verified](classic-review/workflows/2-1.png) |
| UX-02 | P1 | 3 | [Reopen HTTP tab](classic-review/workflows/7-0.png) loses form state. File recovery silently fails too. | Open |
| UX-03 | P1 | 5 | Find hides heading, retains stale highlight or crosses tabs. | Round 1 verified on local cases |
| UX-04 | P1 | 3 | Address text and caret disappear on switching tabs. | Round 1 verified by pointer and keyboard |
| UX-05 | P1 | 2 | [Middle/Ctrl+click](classic-review/workflows/5-0.png) interrupts reading. | Open |
| UX-06 | P1 | 1 | [Delayed response](classic-review/workflows/6-0.png) shows old URL, no Stop or Escape. | Open |
| UX-07 | P1 | 1 | Search from window B cannot switch to a tab in window A. | Open |
| UX-08 | P1 | 1 | Tab cannot exit toolbar. F6 has no effect. | Round 1 tested without sidebar |
| UX-09 | P2 | 2 | Missing link destinations and tooltip cues. | Open |
| UX-10 | P2 | 2 | Identical titles, offscreen tabs and missing overflow cues. | Open |
| UX-11 | P2 | 3 | Generic missing-file and reset guidance. | Open |
| UX-12 | P2 | 1 | Literal Ctrl+Shift+= ignored. Zoom level absent. | Chord fixed, indicator open |
| UX-13 | P2 | 1 | No pin or move-to-window action. | Open |
| UX-14 | P2 | 1 | New tab bookmark tile looks actionable. | Open |
| UX-15 | P2 | 1 | Linux Alt+number aliases absent. | Open |

### Round 1 · Make the keyboard destination predictable (45c1c11b517)

Find now uses toolbar space and searches incrementally. Next and Previous are reachable without
obscuring the page. A miss clears the old selection and offers no web submission in Classic.
Address edits and Find stay with the tab and URL, in memory. The sidebar focuses its search
field. F6 switches focus and the shifted plus key zooms. Chromeless retains the drawer.

The release built with the unrelated local script change excluded. The 35 frontend checks
passed. All six WPT results matched expectations, including the known bidi failure. The desktop
test preserved a typed note, edited a draft after a round trip, advanced to match 2 of 100 by
pointer and returned focus to the page. The repository-wide tidy run flagged a specification
link, corrected here, as well as pre-existing EyeDropper and dependency checks.

The five repeated public pages all produced screenshots and accepted focus and downward
scrolling in both engines. Return to the initial offset failed within 250 ms on Firefox MDN
and GitHub. Single observed load times in ms were Wikipedia 484 / 734, MDN 460 / 880,
Rust 591 / 402, GitHub 5481 / 1633, Hacker News 824 / 917 (Armature / Firefox).
Shared machine load and live content make these diagnostic observations only.
The full 50-site collection, long-session tests and further independent rounds are tracked separately.

Questions skipped: the user authorized ongoing implementation and reevaluation.

### Round 1 recheck · 9b59093f1e2

Method: dual-agent (A: alex1, jordan1, sam1, riley1, casey1, heavy1, convert1 · B: detector1)

The release contains `cde56421aa5` (layout and masking), `85c33afb3ce` (expectation)
and `45c1c11b517` (Classic). The last commit adds the viewer and tests. Verified the tip on
`origin/improvement/classic-daily-driver` before opening new isolated windows for this review.
The static check of the frozen chrome document returned no flags. Runtime observations follow.
A dash means the reviewer supplied no separate Firefox score.

| Reviewer | Classic H1–10 | Classic | Firefox | Result |
|---|---|---:|---:|---|
| Alex | 3 4 3 3 3 3 3 4 2 3 | 31 | — | Address caret and Find survived switching. F3 and Ctrl+G after Escape did nothing. |
| Jordan | 3 4 2 3 2 3 3 4 2 2 | 28 | 33 | A second star click removed the bookmark silently. Back changed the fragment without returning to the earlier position. |
| Sam | 2 4 2 3 2 3 2 4 3 2 | 27 | 35 | After finding “river” in section 7 and pressing Escape, Tab jumped back to Notes. At 200%, tabbing could move below the viewport. |
| Riley | 2 3 2 3 2 3 3 4 3 2 | 27 | 35 | During a 2.6 s wait for headers, Escape did not cancel navigation. The error omitted the port. |
| Casey | 3 4 2 3 2 3 3 4 2 3 | 29 | 36 | Switching preserved a note and a partial address. Reopening lost the HTTP note and scroll position. |
| Heavy daily driver | 2 4 2 3 3 3 3 3 1 3 | 27 | — | Local files did not reopen. Search was limited to one window. Overflow had no visible controls. |
| Firefox convert | 3 3 2 2 2 3 3 3 2 2 | 25 | — | Middle-click interrupted reading. The bookmarks menu survived an address edit. Local file reopen failed. |

Mean **27.7/40**, up 3.9 points before rounding. Lowest **25**. This round found new P1
issues. The streak without a new critical or high-severity finding is zero.

| ID | Severity | Reports | Impact and next test |
|---|---|---:|---|
| UX-16 | P1 | 1 | Focus moves off screen at 200%. Follow focus through links 7–11. |
| UX-17 | P1 | 1 | Find loses the starting point for keyboard navigation on Escape. |
| UX-18 | P1 | 1 | Back from an in-page link leaves the wrong paragraph on screen. |
| UX-19 | P1 | 1 | Accidental second click deletes a bookmark. |
| UX-20 | P2 | 1 | F3 and Ctrl+G should repeat the last Find in either direction. |
| UX-21 | P2 | 1 | A menu survives Ctrl+L or a new tab. |
| UX-22 | P2 | 1 | Ctrl+Shift+W does not close a window. Test recovery first. |

### Website baseline · installed release 10255f234dc

[50 signed-out comparisons](classic-review/observations.tsv) with Firefox 162.0.1.
Firefox produced 50 WebDriver images. Armature produced 39 with WebDriver and 11 on a
separate headed retry at eight seconds. The retry supplies visual evidence only. Viewport
differences remain in the [measurements](classic-review/metrics.tsv). The viewer labels them.

| First viewport review | Sites |
|---|---:|
| Similar / cosmetic | 8 / 8 |
| Disruptive difference / unusable | 14 / 3 |
| Access gate / different live content | 8 / 7 |
| Crash / incomplete | 1 / 1 |

| ID | Priority | Reproduction and next action |
|---|---|---|
| WEB-01 | P0 | Twitch (#33) showed an animation ordering panic. Focus and scroll succeeded on the crash document itself. Check detached animation targets and repeat on the site. |
| WEB-02 | P1 | Blank or unusable applications. Inspect first script exceptions and stalled requests against the Firefox render. |
| WEB-03 | P1 | Eleven screenshots failed on the driver path. Separate paint stability waits from browsing failures. |
| WEB-04 | P1 | Compare mask icons on MDN (#7) and line breaks on Rust (#8) after the first release. |
| WEB-05 | P2 | Inspect placeholder paint and selection on multiple search sites with a reduced form. |

The original run observed document completion on 46 Armature and 49 Firefox loads. Their
medians were 1264.5 and 1143 ms respectively. Process-tree RSS medians were 458.5 and
1486.5 MiB. Shared pages may be counted repeatedly. The median focus command took 11.6 ms
over 39 Armature samples and 20.3 ms over 50 Firefox samples. These populations include
failed site journeys. They cannot establish a browser speed advantage.

### Round 1 full website repeat

All 50 entries ran again in both browsers. A second visit in a regular Classic window
provided nine of the 50 Armature images. Firefox supplied 50 driver captures. The five
earlier paired pilot visits are part of this set. On the repeated visits Armature reported
42 complete documents (median 1176 ms), 49 RSS samples (median 471 MiB) and 48 focus
commands (median 13.4 ms). Firefox reported 48, 50 and 50 respectively (1227.5 ms,
1470 MiB and 18.65 ms). The rest of the machine was in use, including a release build.

The first page of MDN (#7) now shows the navigation icons and Rust (#8) lost its extra
line, moving the green section up to the Firefox position. WEB-04 is verified for these
two examples. GitHub (#11) still took 5481 ms against 1633 ms on Firefox. Twitch (#33)
again reported a comparison panic. On Reddit (#21) and Figma (#43) the processes exited
after an assertion at `libswscale/swscale_internal.h:777` (WEB-06, P0). Both logs show
an unspecified video pixel format. A separate desktop picture does not clear the failure.

### Round 2 · Remain on the current task

Commits `2b54fc67123` (animations), `411df15ed11` (media) and `8da5adba17b` (browser).

The next batch prioritized interruptions during reading, accidental deletion, recovery
and two engine crashes. The review viewer now opens on the earliest and latest available
Classic capture and identifies the round under each menu. Firefox remains selectable.
Use the Websites view and choose the same numbered site on either side. The complete
series are `original` and `round1`. The six-site `round2a` series predates the decoder
change. The eight-site `round2` run uses the final binary for this batch.

| Issue | Desktop check and result |
|---|---|
| UX-05 | [Middle-click](classic-review/workflows/5-r2.png) and Ctrl+click left Field notes active. Ctrl+Tab brought the sample into view. |
| UX-02 | [Reopening a local file](classic-review/workflows/11-r2.png) restored the second tab. Form text and scroll recovery remain open. |
| UX-07 | [Search reached the other window](classic-review/workflows/14-r2.png). The isolated X server has no window manager. A test listener observed the request for the correct XID and honored it. Ctrl+L then selected the target address. Native Wayland focus transfer remains unverified. |
| UX-09, UX-10 | [Hover](classic-review/workflows/8-r2.png) shows the destination. The [crowded strip](classic-review/workflows/12-r2.png) shows arrows. |
| UX-12, UX-19 | The [zoom button](classic-review/workflows/10-r2.png) displayed 120%. A second bookmark action [focused Keep](classic-review/workflows/13-r2.png). |
| UX-20, UX-21 | Find advanced to [2 of 100](classic-review/workflows/9-r2.png) with F3 and 3 with Ctrl+G after Escape. The simulated Ctrl+L path dismissed the menu. |
| WEB-01 | The 192-event detached-tree case failed on Round 1 and passed on both Round 2 builds. Twitch showed channels and a black player on both desktop retries. Navigation still timed out in WebDriver. |
| WEB-06 | Conversion now starts with a decoded video frame. Both live tests again logged unknown formats in the MP4 header. Neither repeated the fatal assertion. Reddit timed out on focus. Figma returned to the original offset but took 1546.8 ms to focus. Both needed desktop captures. |

Linux release builds succeeded in 9m20s and 35s with the unrelated working-tree change
excluded. The release executable SHA-256 begins `bcd462922015`. All 49 simulated workflow
checks passed. The desktop checks used fresh profiles and software rendering. No screen
reader or full-day session has been verified. No score is assigned for these implementation
checks. Reviewers will score the published build independently.

The final 24-file WPT run matched 16 expectations. All eight new media probes timed out on
both this release and the previous release. WEB-07 (P1) tracks the media input queue.
Loading the local movie_5.webm and sound_5.oga fixtures showed download progress and
suspend, then readyState 0 after 2.2 seconds in Classic rounds 1 and 2. Both decoder unit tests passed, including format and dimension changes. Tidy
reported existing EyeDropper documentation and EOF issues, dependency licenses, duplicates
and advisories. All five comparison scripts passed Ruff.

### Round 2 recheck · d3e2db5c15c

Method: dual-agent (A: alex2, jordan2, sam2, riley2, casey2, heavy2, convert2 · B: detector2)

Verified the remote tip before this independent seven-persona evaluation. Each reviewer
used fresh windows of each browser. The static detector reported no flags. Its separate
desktop inspection caught blank content under the previous address roughly 650 ms after
Ctrl+T, twice. No CDP overlay was available. No accessibility tree inspection was performed.

| Reviewer | Classic H1–10 | Classic | Firefox | Observation |
|---|---|---:|---:|---|
| Alex | 3 4 3 3 2 4 3 4 2 3 | 31 | 33 | Finished a keyboard workflow in under a minute. Correcting a failed Find reset the match. Reopen lost Notes. |
| Jordan | 3 3 2 3 3 3 3 4 1 2 | 27 | 35 | Retrieved a bookmark. Back twice left section 2 in place after removing its fragment. Missing files got network guidance. |
| Sam | 3 4 2 3 3 2 3 4 3 2 | 29 | 33 | Reflowed at 200%. After finding Section 88, Escape and Tab returned to the first link. Gray highlight had low contrast. |
| Riley | 2 3 2 2 2 3 3 4 3 2 | 26 | 37 | Both Escape and the idle Reload button failed to interrupt a delayed response. Ctrl+R recovered after refusal. |
| Casey | 3 4 2 3 2 3 3 4 2 3 | 29 | 33 | Kept caret and draft on switching. Typing into the third new tab lost the query three times. Reopen lost the draft and scroll. |
| Heavy daily driver | 2 4 3 3 3 3 3 4 2 3 | 30 | 35 | The tab switcher found another window. After a burst of 23 tabs, content and address disagreed. Reopen lost a note. |
| Firefox convert | 3 4 2 2 2 3 3 4 2 3 | 28 | 35 | Background gestures worked. After recovery and opening a link, Ctrl+2 chose visible tab three. A local page lost its history and draft. |

Classic **28.6/40** (200/7), Firefox **34.4/40** (241/7). Minimum Classic score **26**.
The streak remains zero. The latest three Classic means are 23.9, 27.7 and 28.6.
The target remains 36 with every persona at 32 or higher.

| Priority | ID | Reports this round | Next step |
|---|---|---:|---|
| P1 | UX-02 | 4 | Recover appropriate non-sensitive form edits and reading position without keeping a closed document running. |
| P1 | UX-23 | 2 plus detector | Keep tab selection, visible address, content and icons in sync through successive Ctrl+T actions. Check immediately typed input. |
| P1 | UX-24 | 1 | Match numbered shortcuts to rendered tab order after recovery and Ctrl+click. |
| P1 | UX-06 | 1 | Show and cancel a pending navigation before response headers. Test both Escape and Stop. |
| P1 | UX-17 | 1 | Resume keyboard traversal at the match. Repeat at 200% zoom. |
| P1 | UX-18 | 1 | Preserve each same-document history entry’s scroll position. |
| P1 | WEB-07 | 8 tests | Make the player accept input after response headers and signal availability of the first samples. |
| P2 | UX-25 | 1 | Preserve the last successful match when correcting a typo. |
| P2 | UX-26 | 1 | Refresh the hovered link preview after scrolling. |
| P2 | UX-09, UX-11, UX-12 | 3 | Teach controls on hover, distinguish local file and server failures, expose zoom in the menu. |

Questions skipped: ongoing autonomous evaluation authorized by the user.

### Round 3 · Keep control while waiting

Release `f59e72399044` (binary SHA-256 prefix). Changes in `f2f0e56d1c7` (media),
`464e0f8ec35` (embedding) and `d9a0e5a5059` (Classic). The prior verified remote was
`d3e2db5c15c`. Use the Review links or choose Browser workflows 15–22 to compare images.

| ID | What changed and what the desktop check showed |
|---|---|
| UX-06 | With a 3.5 s server delay, [pending](classic-review/workflows/15-r3.png) shows the destination and Stop while the original address stays visible. [Escape](classic-review/workflows/16-r3.png) and [click](classic-review/workflows/17-r3.png) both kept /base after the wait. The next navigation succeeded. Round 2 failed both. Firefox stopped both. |
| UX-17 | At 200%, find Section 88, press Escape and Tab. [Classic](classic-review/workflows/18-r3.png) now outlines the nearby Next section link like Firefox. [Previously](classic-review/workflows/18-r2.png) this jumped to the header. |
| UX-24 | Reopen, Ctrl+click a link, then Ctrl+2. [Second visible tab](classic-review/workflows/19-r3.png) selected. Alt+1 also worked on Linux. |
| UX-23 | Reusing controls kept the icons visible [0.67 s after the burst](classic-review/workflows/21-r3.png). Ctrl+1 displayed Field notes at 0.21 s against 0.46 s previously, sampled under load. The initial Ctrl+T still showed a blank page under the old address at 0.77 s. Typing maps on the third tab [still failed](classic-review/workflows/20-r3.png) twice. P1 remains open. |
| UX-09, UX-11, UX-12 | A hover on the star showed Bookmark this page and its shortcut. Missing files [identify the filename](classic-review/workflows/22-r3.png). The menu exposes Zoom and page controls. |
| WEB-07 | Response headers now start byte delivery. The first decoded sample signals readiness. Both local samples reached readyState 4 from 0. Playback time stayed at zero with an ALSA output configuration error. Sustained playback remains open. |

The release built in 10m48s and rebuilt in 57s. A read-only mount excluded the unrelated
local script edit. All 62 frontend checks, 15 release media tests and the detached animation
fixture passed. The [30 WPT results](measurement-notes.md#21-december-2026-focus-stop-and-media)
matched expectations, including existing focus failures and a nonresponsive document abort test.
The eight media files improved from 16/32 to 32/32 subtests. Ruff passed. Tidy still flags
EyeDropper documentation and EOF, dependency licenses, duplicates and advisories.

Repeated 11 public pairs in `round3`. Nine Classic driver images, two additional desktop images
and 11 Firefox driver images. Both browsers delivered similar YouTube and Figma first views.
Figma focus took 74.2 ms after 1546.8 ms last round. Reddit's capture timed out, focus took
3171 ms and the retry shows many missing images. Twitch timed out again. Its desktop retry
shows channel names with empty video tiles. Vimeo's top banner is clipped. SoundCloud supplied
different content and Firefox used 1280 × 700. GitHub took 2692 ms against 1675 in Firefox.
These single samples on a shared machine cannot establish a speed trend.

### Round 3 recheck · 9d7ff48ca46

Method: dual-agent (A: alex3, jordan3, sam3, riley3, casey3, heavy3, convert3 · B: detector3)

All seven reviewers used real, isolated browser windows after remote verification. The
separate detector recorded zero static findings. Its desktop inspection saw the previous
address over blank content twice at 650 ms. Search scope and three identical magnifiers
made the new tab and menu harder to understand. Screen-reader output and automatic focus
transfer between windows remain unverified.

| Reviewer | Classic H1–10 | Classic | Firefox | Observation |
|---|---|---:|---:|---|
| Alex | 3 4 4 3 3 3 3 4 3 3 | 33 | 32 | Keyboard journey completed. Correcting riverx and pressing Enter within 100 ms stayed at match one, four times. |
| Jordan | 3 4 3 3 3 4 3 4 4 3 | 34 | 33 | Found the saved bookmark. Twice, typing field after clicking the central search control dropped the query. |
| Sam | 3 4 4 3 3 3 3 4 3 2 | 32 | 34 | Zoom and menus worked. Find lost immediate input after F6 and a zoom reset. Thin dotted link focus was hard to see. |
| Riley | 2 4 2 2 2 3 2 4 4 3 | 28 | 36 | Escape and error recovery worked. A queued slow request silently won over the next address. No request reached the server for the second URL. |
| Casey | 2 4 3 2 2 3 3 4 2 3 | 28 | 36 | The caret survived four rapid opens. Ctrl+L from Notes dropped a draft, then a keystroke edited the note. Undo lost the note. |
| Heavy daily driver | 3 4 2 3 2 3 3 4 2 3 | 29 | 34 | At 24 tabs, seven readable titles. Cross-window search found a match. Ctrl+Shift+W did nothing. Undo lost the draft. |
| Firefox convert | 3 4 2 3 2 2 4 4 3 2 | 29 | 35 | Familiar modifier gestures worked. Back removed #s7 but left Section 7 visible. Undo lost the draft and Forward. |

Classic **30.4/40** (213/7), Firefox **34.3/40** (240/7). Classic minimum **28**. Four
reviewers below 32. The clean-review streak is zero. No score is inferred from the detector.

| Priority | ID | Reports | Next action |
|---|---|---:|---|
| P1 | UX-27 | 4 | Keep the new editor focused when the platform reports that input to a previous editor has ended. Test Find, Ctrl+L and new tabs. |
| P1 | UX-02 | 3 | Restore eligible drafts and the reading position in memory. Check local history and sensitive field exclusions. |
| P1 | UX-28 | 1 | A second submitted URL should supersede pending top-level navigation. Verify server requests and the final page. |
| P1 | UX-23 | 2 plus detector | Separate cold rendering cost from repeated tab switches. Inspect screenshots during the transition. |
| P1 | UX-18 | 1 | Store a position per entry and check Back, Forward and manual scrolling. |
| P2 | UX-25 | 1 | Honor Enter while the corrected incremental Find is pending. |
| P2 | UX-29 | 1 plus detector | Keep new-tab search predictable. Differentiate Zoom, Find and All commands. |
| P2 | UX-30 | 1 | Support closing a window by keyboard with a safe exit for multiple tabs. |
| P2 | UX-31 | 1 | Show a clear link focus outline and destination preview on Tab. |
| P2 | UX-32 | 1 | Explain why visiting local files leaves web history empty. |


### Round 4 · Recover work and follow the latest request

Commits `5da20f8ca4a` (navigation), `eee04515d2f` (expectations) and `e3d8ba3e5a6`
(shell). The release executable hash begins `508b9bead266`. Compare workflows 20 and 23–28
in the viewer. The optional single-file export includes all locally available images.

| ID | Desktop evidence |
|---|---|
| UX-27 | A delayed platform input disable blurred the next field. In a controlled trace, changing this one behavior kept all four letters. The final binary kept [maps](classic-review/workflows/20-r4.png) in the third tab, [bend](classic-review/workflows/23-r4.png) in the address with river unchanged in Notes and [zzz](classic-review/workflows/24-r4.png) in Find after F6 and zoom reset. Composition using a physical IME remains unverified. |
| UX-02 | [Undo](classic-review/workflows/26-r4.png) recovered river and Forward. A second scenario restored Section 7 after Page Down and the text after Home. No draft or local filename was found in the isolated profile. On HTTP, restoring the Subject left the autocomplete-off field blank. With a password present both stayed blank. |
| UX-28 | The older binary only requested /slow. [The newer one](classic-review/workflows/27-r4.png) requested /fast too and stayed there after /slow replied. Fast then slow, Escape and pointer Stop also worked. |
| UX-18 | [Back from Section 7](classic-review/workflows/25-r4.png) restored the top and draft. History entries now have their own scroll offsets and automatic or manual policy. Cross-document restoration remains incomplete. |
| UX-25 | Removing x from riverx then pressing Enter after 100 ms advanced to [2 of 100](classic-review/workflows/28-r4.png). The previous build stayed at 1. |
| UX-29, UX-30, UX-32 | New-tab search now always sends the user to the address field. Ctrl+Shift+A searches tabs. Zoom and commands use distinct icons. Ctrl+Shift+W offered Cancel first for two tabs, Escape kept both open and the single-tab check exited normally. Empty history explains the local file exclusion. |
| UX-23 | Cold first-open delay remains open. In additional Round 3 sampling, the address was stale at 0.76 s with an empty shader cache. The second open showed the new address at 0.21 s. A separate fresh profile sharing only the graphics cache showed the new address at 0.46 s. Shared-host timing is diagnostic. |

Undo is limited to the same regular window, exact URL and ten minutes. Recovery attempts up
to 32 visible, initially blank, eligible text controls per page, up to 16,384 characters.
The page is reloaded. This does not recover arbitrary application state. The checks exclude
password pages, autocomplete opt-outs, non-text controls, conflicting edits and changed field
identities. Sensitive information typed into an ordinary text box can still be eligible.

Two 11-site runs (`round3-history` and `round4`) each produced all 22 driver images. Only MDN
exposed a suitable distant section in both browsers. Back from #guides changed from
0 → 1371 → 1371 to 0 → 1371 → 0 in Classic. Firefox returned within one pixel on both runs.
The other ten sites cannot establish a restoration result. GitHub uses manual restoration.
Stack Overflow showed a challenge and npm challenged Classic. BBC did not reach observed
completion in the fourth Firefox sample. Those attempts remain in the ledger.

Linux release builds took 1m10s, 8m24s and 32s. The unrelated working-tree edit was excluded.
All 67 UI assertions, six field eligibility checks and Ruff passed. All 52 WPT files matched
their [verified expectations](measurement-notes.md#21-december-2026-history-and-scroll-restoration)
in 52.2 s after the separate expectation update. Tidy still reports existing EyeDropper
documentation and EOF issues plus dependency checks.


### Round 4 recheck · 06398350dfa

Method: dual-agent (A: alex4, jordan4, sam4, riley4, casey4, heavy4, convert4 · B: detector4)

Verified the four commits on `origin/improvement/classic-daily-driver` before seven independent
desktop comparisons. The detector returned zero static flags. It also reproduced Choose a
theme opening General and saw six command suggestions for a single letter. The cold profile
delays and the field errors below are visible only during desktop use.

| Reviewer | Classic H1–10 | Classic | Firefox | Observation |
|---|---|---:|---:|---|
| Alex | 3 4 4 4 4 3 3 4 3 3 | 35 | 33 | Found 100 matches and recovered the draft. A new tab still showed the previous URL at 650 ms. Gray highlight and limited Find controls. |
| Jordan | 4 4 3 3 4 3 3 4 3 3 | 34 | 34 | Saved and reopened a bookmark. No obvious way to rename. Missing-file guidance still prioritizes retry over correction. |
| Sam | 2 4 4 3 2 3 3 4 3 2 | 30 | 32 | Page and menu both show focus. Thin dotted links lack a keyboard destination. Both browsers moved the current link offscreen while zooming. |
| Riley | 2 4 3 3 3 2 4 4 4 4 | 33 | 38 | Stop and replacement worked. The requested address was missing from Ctrl+L during a 3.5 s wait. |
| Casey | 3 4 3 3 2 3 3 4 3 3 | 31 | 36 | Ordinary edits, interruption and undo worked. Five Ctrl+T presses 100 ms apart followed by river produced rver and rier. |
| Heavy daily driver | 3 4 4 3 4 3 3 4 4 4 | 36 | 34 | 24 tabs, two windows, undo recovered drafts. No total when only 15 choices fit. Misleading Enter hint on a remote match. Window focus transfer unverified. |
| Firefox convert | 3 4 3 3 2 3 3 4 3 3 | 31 | 36 | Modifier clicks worked. Close skipped the neighboring tab. Undo at Section 4 followed by Back lost the draft. Right-click Back did nothing. |

Classic **32.9/40** (230/7), Firefox **34.7/40** (243/7). Minimum 30. Three Classic
scores below 32. Zero clean rounds. The previous mean was 30.4. Task coverage and
reviewers vary, so the score changes alone cannot establish a performance improvement.

| Priority | ID | Reports | Next action |
|---|---|---:|---|
| P1 | UX-27 | 1, twice | Preserve every keystroke during a burst of new tabs. Check the previous page too. |
| P1 | UX-02 | 1 | Keep same-document Back and Forward on the recovered page. Retain redirect and sensitive-field protections. |
| P1 | UX-06 | 1 | Make the submitted address correctable while waiting. Distinguish it from the committed site identity. |
| P1 | UX-31 | 1 | Indicate only one keyboard target and preview the link before activation. |
| P2 | UX-23 | 2 | Reduce first-open and burst paint delays. Keep cold cache measurements. |
| P2 | UX-10 | 2 | Count switcher results, label remote actions and distinguish local filenames. |
| P2 | UX-33 | 1 | Select the neighboring tab on close and offer per-tab history. |
| P2 | UX-34 | 1 | Edit a bookmark title without removing it. |
| P2 | UX-35 | 1 | Let Escape dismiss suggestions before discarding text. |
| P2 | UX-36 | detector | Take Choose a theme to Appearance. Reduce one-character command noise. |
| P2 | UX-03, UX-11, UX-12, UX-13 | 1 each | Improve Find highlighting and options, error correction, zoom access, tab pinning and moving. |

#### Fourth website repeat

The 11 original pairs above were retained and 39 added using the same build. All 50 pairs
have images in the local viewer. See the [ledger](classic-review/metrics.tsv) for each attempt.
Positive outcomes below use the entire 50-site denominator, including unavailable probes.
The scroll column counts a positive displacement. A short page may not scroll. The return
probe tests restoring position after a scroll, separately from history traversal.

| Run | Driver images | Focus | Scroll | Return | Median load ms (n) | Probe ms (n) | RSS MiB (n) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Original Classic | 39 | 34 | 24 | 39 | 1264.5 (46) | 11.6 (39) | 458.5 (50) |
| Round 4 Classic | 46 | 44 | 30 | 49 | 1235 (49) | 11.6 (50) | 509.5 (50) |
| Original Firefox | 50 | 47 | 36 | 46 | 1143 (49) | 20.3 (50) | 1486.5 (50) |
| Round 4 Firefox | 50 | 47 | 34 | 46 | 1016 (47) | 16.5 (50) | 1502.5 (50) |

Reuters, Guardian, Reddit and Figma required desktop fallback in Classic. Bing timed out
during the scroll probe after capture. Only MDN, IKEA, Best Buy, Commons and Naver exercised
the optional distant fragment traversal in both browsers. All five returned to the original
position. DuckDuckGo and Brave showed selection blue over empty search hints (WEB-05).
The automated counts improved but the probe median stayed flat and sampled RSS increased.
Shared-host timings, different site states, bot challenges and process models limit comparison.
These are single visits, with no clean-machine speed claim.


### Round 5 · Keep typing, preserve the page and show the destination

Release `3f2de8fe8cc8` (SHA-256 prefix). Commits `c1f02d4f347` for keyboard focus
and empty fields, `c5280515bc6` for recovered anchor history, `f5bb83687e3` for
Classic controls and Web Animations, and `f153b6c69ec` for the stale WPT expectation.

| Issue | What the desktop run showed |
|---|---|
| UX-27 | [After five rapid opens](classic-review/workflows/29-r5.png), the entire word river was present and the original note still contained bridge. Three previous candidate runs also succeeded. Reusing the input avoided an intermediate blur and a handoff of typing to the page. Cold first paint still needs work. |
| UX-02 | [Undo and Back](classic-review/workflows/30-r5.png) recovered draft and the top of the page. The first candidate retained the page but missed the scroll position. The second recorded previously unvisited history slots, then Forward returned to Section 4. Only adjacent top-level anchor traversals are linked, never inferred solely from matching URLs. This does not recover arbitrary script history or the exact offset of a different document. |
| UX-06 | [While waiting](classic-review/workflows/31-r5.png), the submitted URL appears with Opening, with the old site identity hidden. The same works on [a new tab](classic-review/workflows/32-r5.png). Page-initiated links retain the current address. A new edit survived arrival in the shell tests. |
| UX-31 | [Menu focus](classic-review/workflows/33-r5.png) no longer competes with the page. [Keyboard traversal](classic-review/workflows/34-r5.png) outlines the active link and shows its target. Screen reader announcements and physical IME composition remain unverified. |
| UX-33, UX-10 | [Right-click Back](classic-review/workflows/35-r5.png) opened tab history. Choosing an entry returned to the note. Closing the leftmost tab [selected its neighbor](classic-review/workflows/36-r5.png). The [switcher](classic-review/workflows/38-r5.png) shows position and total. Untitled local tabs use their filenames. |
| UX-34–36 | [Rename](classic-review/workflows/37-r5.png) selected the old name. The new title appeared in the sidebar. Escape now dismisses address suggestions before canceling edits. Choose a theme opened Appearance. The switch hint and two-step Escape are covered by bridge assertions. |
| WEB-05 | The [reduced case](classic-review/workflows/39-r5.png) leaves the placeholder unselected. A populated input still highlights its actual value. Bing, DuckDuckGo, Brave, Startpage and Naver no longer showed the false selection in the repeat. |

#### Website changes and next investigations

The 18 paired visits in `round5` used the first desktop candidate. Armature captured
14 automatically and four in a separate desktop pass (Guardian, Reddit, Commons, Figma).
Reddit also timed out scrolling. Commons timed out navigating. Firefox captured 18.
Classic had 17 successful focus probes, 14 positive scrolls and 16 position returns.
Firefox had 18, 15 and 15. Median load, focus round trip and process RSS were 1,351 ms
(16), 24.4 ms (17), 542 MiB (17) for Classic and 1,034.5 ms, 13.3 ms, 1,488.5 MiB
(all 18) for Firefox. These live visits cannot establish a browser speed ranking.
The six pairs under `round5-confirm` used the release after correcting scroll restoration.
All twelve driver captures completed. MDN returned from 1,371 px to 0. The Firefox
and Classic runs with six extra seconds are separate under `round5-settled`.

* WEB-02. In Round 4, Bluesky stopped on a missing animate method with zero links.
  Enabling the Web Animations preference alone on that binary produced navigation
  and three links. Round 5 did the same, then a separate delayed sample had 147
  links and a loaded feed. A dark rectangle replaces the modal heading. Discourse
  still returns a document with body class crawler to Classic. Firefox receives
  the forum application. Waiting longer did not turn that document into the app.
* WEB-08. In a separate GitLab experiment the empty overlay measured 824 × 742 px
  starting at x=447. With :has() enabled the overlay was gone. Adding container
  queries still gave one 1,006 px track. Firefox had 684 px and 290 px tracks.
  Both probes used a temporary preference override. The release retains its
  defaults for these two features.
* WEB-09. Trello showed its illustration only in the standard repeat. The second
  attempt missed it again. Missing media, access blocks and load timeouts remain
  visible in the ledger and viewer. Compare each pair at the same capture delay.

Release builds took 5m30s, 6m29s, 32s and 5m42s. The final build passed 76 shell
checks and six field-policy checks. All 73 [WPT results](measurement-notes.md#21-december-2026-control-selection-and-keyboard-focus)
matched expectations. Ruff passed. Tidy still reported the existing dependency
checks and EyeDropper spec-link and EOF findings. The unrelated working-tree change
was excluded from release builds. Verified the portable viewer on Firefox including
workflow 29 → 30, native-size zoom, synchronized scrolling and fit.

The 360.7 ms IKEA focus probe on the final build prompted three fresh paired visits.
Classic recorded 362.1, 360.4, 447.4 ms.
Firefox recorded 8.9, 10.4, 13.5 ms.
WEB-10 (P1) tracks the persistent delay. Round 4 recorded 452.2 ms, the original 165.5 ms.
Separate element discovery, layout and focusing before assigning a cause. All repeats are included.

### Independent review of Round 5 · a8b6fb7ecbe

Method: dual-agent (A: alex5, jordan5, sam5, riley5, casey5, heavy5, convert5 · B: detector5)

Seven separate profiles per browser at 1000 × 740. The reviewers used keyboard and pointer
in the running applications. No screen reader or physical IME was attached.

| Persona | Classic H1–10 | Classic | Firefox | What happened |
|---|---|---:|---:|---|
| Alex | 3 4 4 3 3 4 3 4 3 3 | 34 | 32 | Corrected riverx, then Escape and F3 within 100 ms. All three tries used the old query. Find and Undo hints helped. |
| Jordan | 4 4 4 3 3 3 3 4 4 3 | 35 | 31 | Saved a bookmark, changed appearance and recovered a page. A toolbar bookmark displayed the start of a long file path. No Help action. |
| Sam | 3 4 4 3 3 3 3 4 4 2 | 33 | 31 | Reached section 100 at 200%, opened an error and went Back. F10 and Alt+F failed to open the menu. Gray Find selection had 1.67 to 1 contrast against adjacent white. |
| Riley | 3 4 3 3 3 4 4 4 3 3 | 34 | 34 | The address 127.0.0.1:18794/ failed over HTTPS and displayed a lock. Firefox reached HTTP. Stopping a typed request lost its URL. |
| Casey | 3 4 4 3 3 4 3 4 4 4 | 36 | 35 | Both browsers kept a note and address edit over six rapid opens. Reselecting the active tab left suggestions above an active page caret. Ctrl+Home failed. |
| Heavy daily driver | 3 4 3 3 3 4 3 4 2 3 | 32 | 35 | A 24-tab run restored tab four with its draft. Closing the second window's final tab defeated both reopen shortcuts. Firefox restored the window. |
| Firefox convert | 3 4 4 3 3 3 3 4 3 4 | 34 | 37 | The recovered draft and fragment history survived Back. Alt+Enter replaced the page. Back history clipped local paths. A background tab appeared at the end. |

Classic **34.0/40** (238/7), Firefox **33.6/40** (235/7). Minimum **32**, up from 30.
The average needs another two points. Two P1 issues reset the clean-review streak to zero.
The static detector's single padding warning did not reproduce visually. The tab picker
clipped local paths and the two homepage customization actions shared an icon.

| Priority | ID | Reports | Action |
|---|---|---:|---|
| P1 | UX-37 | 1 | Stop claiming encryption on a failed connection. Preserve explicit schemes. Resolve bare loopback addresses consistently. |
| P1 | UX-38 | 1 | Recover recently closed regular windows, including closure of the last tab. Keep private windows excluded. |
| P1 | WEB-10 | 4 runs | Trace IKEA's interaction latency to the synchronous work after focus. |
| P2 | UX-10, UX-33 | 2 plus detector | Preserve filenames and distinguish fragments in history, bookmarks and switcher. |
| P2 | UX-39 | 1 | Dismiss stale suggestions when clicking the active tab. Route Ctrl+Home and Ctrl+End correctly. |
| P2 | UX-40 | 1 each | Match Firefox for Alt+Enter, F10 and Alt+F. |
| P2 | UX-25 | 1 | F3 should use the latest corrected text even during the incremental delay. |
| P2 | UX-06 | 1 | Keep stopped submissions available for correction. |
| P2 | UX-41 | 2 | Make the active Find match easier to see. |
| P2 | UX-13 | 1 | Pin, select and move tabs between windows. |
| P3 | UX-42 | 1 each | Review placement after returning to an opener, access to Help and duplicated customization icons. |

### Round 6 · Trust the address and recover a closed window

The regular release has SHA-256 prefix `b73a07cc89a0`. The earlier screenshots and
scores above remain available. All 13 new workflow cases use the regular release.
Open **Site results** in the [comparison viewer](../../etc/classic/README.md)
to sort full cohorts by response or load time. Select a row for the corresponding pair.

| Issue | Desktop evidence |
|---|---|
| UX-37 | [Before](classic-review/workflows/41-r5.png) and [after](classic-review/workflows/41-r6.png) an HTTPS request to a local HTTP server. The parser marks a network error on the document. The site indicator and certificate lookup honor it, including after Back and Forward. An explicit scheme is preserved. [Bare loopback](classic-review/workflows/42-r6.png) reached the HTTP server. |
| UX-38 | Closing the last tab of a second regular window then using Ctrl+Shift+T [reopened page 25](classic-review/workflows/43-r6.png). Ctrl+Shift+N restored [two tabs with the second selected](classic-review/workflows/52-r6.png). A third, private window was absent after close and retry. This restores history and selection, without form text or geometry. The recovery list is bounded to ten regular windows in memory. |
| UX-25, UX-41 | Backspace, Escape and F3 at 100 ms intervals [used the corrected query](classic-review/workflows/44-r6.png) on all three tries. The gray highlight remains harder to distinguish than [Firefox's](classic-review/workflows/44-ff.png). |
| UX-39, UX-40 | The original notes field had the only visible caret after reselecting its tab. [Ctrl+Home](classic-review/workflows/46-r6.png) worked after undo at section 16. Ctrl+End reached section 100. [Alt+Enter](classic-review/workflows/47-r6.png) kept the source open. Alt+F and [F10](classic-review/workflows/50-r6.png) each focused the first menu action. |
| UX-06 | [Stop before headers](classic-review/workflows/49-r6.png) shows how to edit a submitted URL. Ctrl+L selected it for retry. A desktop check caught the status behind the home surface. Reordering the two layers made the hint visible. The hint expires in 15 seconds. |
| UX-10, UX-33, UX-42 | The local file bookmark uses the basename. The [tab picker](classic-review/workflows/51-r6.png) keeps the end of a local path. [Tab history](classic-review/workflows/48-r6.png) identifies the active title and fragment. Theme and Customize now use separate icons. Earlier titles outside stored history can still fall back to URLs. |

`./mach build --release` passed. The first unit run exposed outdated assertions
about the shape of input regions. Updated the assertions and checked a clipped pass-through
region. All 44 shell unit tests, 87 frontend checks, six field-recovery checks and Python
format and lint checks passed. The final 101 targeted WPTs matched expectations in 63.3 s.
Known failures remain in [measurement notes](measurement-notes.md).
Tidy reported existing dependency diagnostics and EyeDropper link and newline issues.
The build and test environment used the committed copy of the unrelated local
`components/script/coop.rs` edit. The working copy remained untouched.

#### Why relational selectors remain experimental

The `round6-has` trial ran all 50 websites with the CSS `:has()` preference,
followed by four additional alternating visits to IKEA and a separate release comparison.
These are shared-machine observations, including periods of concurrent tests and desktop
checks. Website content and network responses varied. A missing load has no timing sample.
The number in parentheses is the measured population for each median.

| Experimental cohort | Driver images | Focus successes | Scroll down | Load median | Focus probe median | RSS median |
|---|---:|---:|---:|---:|---:|---:|
| Firefox | 50 | 47 | 34 | 943.5 ms (48) | 10.9 ms (50) | 1508 MiB (50) |
| Classic with `:has()` | 42 | 40 | 28 | 975.5 ms (46) | 8.4 ms (46) | 497 MiB (47) |

The eight additional desktop images include a crash page. See
[all 50 observations](classic-review/observations-round6-has.tsv) and the
[raw measurement ledger](classic-review/metrics.tsv). The driver and the desktop
fallback can capture different content. Neither is counted as task completion
merely for having an image.

* **WEB-08**. The GitLab project overlay disappeared with relational selectors. Project
  details still stacked above the file list. Both engines parsed the 768 px container rule.
  With container queries also enabled, the 1006 px ancestor still had container type
  `normal` in Classic. Firefox reported `panel / inline-size` and used tracks of
  684 and 290 px. The stylesheet's `container` shorthand was dropped in Classic.
  The vendored shorthand definition and parser enable it only for Gecko.
* **WEB-10**. The US English control on IKEA took 2096.3, 97.6 and 1821.3 ms
  with the selector enabled and 146.6 and 228.8 ms disabled in the same executable.
  Two enabled runs missed the screenshot deadline. Both disabled runs captured.
  The normal release took 117.5 ms, still slow. One enabled and one disabled repeat
  missed the load deadline. A separate instrumented visit measured 0.8 ms for
  `focus({preventScroll:true})` followed by 230 ms for a geometry read. Prioritize
  style and layout work on focus and mutations. Avoid attributing the full round trip
  to a single cause.
* **WEB-11 (P0 in the experiment)**. YouTube reproduced the same unstyled layout
  node panic in WebDriver, a desktop window and a third isolated run with
  `RUST_BACKTRACE=1`. The stack ran from `CounterBuilder::process_element` through
  `LayoutNode::style` to `servo_layout_element.rs:213`. The ordinary release showed
  the search prompt. Keep the preference off pending a reduced case and regression
  coverage. The GitLab improvement is absent from the normal release.

#### Regular release confirmation

Commits `2c2f2a6e3e3` (engine), `d0ece7e840d` (browser shell) and `b99de0d31f3`
(comparison tools) on `improvement/classic-daily-driver`. [Twelve affected pairs](classic-review/observations-round6.tsv)
used the shipping preferences. Seven Classic captures came through WebDriver,
five from the desktop at eight seconds. Nine controls took focus, six scrolled
and eight returned. Firefox gave 12 captures and 12 focus successes. This is a
particularly difficult subset. Avoid comparing its medians to the full cohort.
Eight Classic loads completed (1741 ms median) against 11 Firefox (1260 ms).
Classic's focus median was 65.7 ms over nine probes. Firefox's was 16.1 ms over
12. RSS medians were 546 MiB and 1526 MiB. Reddit and the Guardian took more
than a second to respond. Twitch, Commons and Al Jazeera hit driver navigation
timeouts and all three produced some readable content on desktop. There were
no panic-hook reports in the regular repeat. These gaps remain open.

### Independent review of Round 6 · b0be0fc5809

Method: dual-agent (A: alex6, jordan6, sam6, riley6, casey6, heavy6, convert6 · B: detector6)

Seven fresh, isolated desktop sessions compared the pushed release with Firefox on local pages.
Each reviewer chose a task. These scores measure different samples of the browsing experience
each round. The before/after pairs below are the controlled replays.

| Persona | Classic H1–10 | Classic | Firefox | Observation |
|---|---|---:|---:|---|
| Alex | 3 4 3 2 3 3 3 3 3 2 | 29 | 33 | Shift+Enter found the last ferry. Escape followed by Enter failed to open that link. Firefox gave it keyboard focus. |
| Jordan | 3 3 4 3 3 2 3 3 3 2 | 29 | 35 | Saved sections 5 and 10, returned to 5 and renamed it. Identical titles and a misleading removal label made the correct entry hard to identify. |
| Sam | 3 4 2 3 3 3 3 3 3 2 | 29 | 33 | At 200%, Tab after Find reached the next link. A new search after Back jumped from section 42 to 1. Ctrl+0 failed from the address field. |
| Riley | 3 4 3 3 2 3 3 3 4 3 | 31 | 34 | Both retried a missing file and preserved text on Back and tab recovery. Ordinary reload erased an amended draft only in Classic. A long tooltip persisted across navigation. |
| Casey | 3 4 4 4 3 3 4 3 4 4 | 36 | 34 | A form and interrupted search kept their focus. The hovered tab looked more active than the selected one. |
| Heavy daily driver | 3 4 3 3 4 3 3 4 4 3 | 34 | 37 | Opened 24 background tabs and recovered a three-tab window. Shift+click replaced the directory. A recovered tab moved past its neighbor. |
| Firefox convert | 3 4 4 3 4 2 3 3 4 3 | 33 | 34 | Saved and renamed a bookmark, corrected a sidebar search and recovered typing focus. Both the star and sidebar suggested deletion to reach Rename. |

Classic **31.6/40** (221/7), Firefox **34.3/40** (240/7). Minimum **29**. Four reviewers
scored below 32. The mean fell by 2.4 points. High-severity findings reset the streak to zero.

The isolated static scan reported one padding warning on the address bar. The detector
found normal vertical clearance at 100% and 120%. It did confirm the caret disappearing
when editing the end of a long path. Browser overlays and screen-reader output were
unavailable. Local workflows used isolated 1000 × 740 software-rendered windows.
An initial auxiliary window launched with the wrong working directory was repeated
from the repository root. The repeat loaded successfully.

| Priority | ID | Reports | User impact and next check |
|---|---|---:|---|
| P0 experimental | WEB-11 | 3 runs | A layout panic with relative selectors enabled blocks rollout. Test sibling insertion and recheck YouTube. |
| P1 | UX-43 | 1, twice | Keep eligible unsaved input across ordinary reload. Verify both named and unnamed fields, private windows and sensitive-field exclusions. |
| P1 | UX-44 | 2 | Preserve reading position on new searches and allow Enter on a found link after Escape. Keep Tab behavior on plain text. |
| P1 | UX-34 | 2 | People feared deleting a bookmark to rename it. Fix both entry points, offer a name at save time and acknowledge changes. |
| P1 | UX-45 | detector | The address caret disappeared past the right edge, hiding edits. Check End, append, ArrowLeft, Home and Escape. |
| P1 | WEB-10 | prior runs | Keep measuring slow focus and layout on IKEA. |
| P2 | UX-41 | 2 | Distinguish the active match from the page at normal and high zoom. Show wraparound and keep matches away from the edge. |
| P2 | UX-46 | 1 each | Make the active tab distinct under hover. Limit stale or oversized tooltips and dismiss on Escape. |
| P2 | UX-47 | 1 | Honor Shift+click and preserve the position of a reopened child among its siblings. |
| P2 | UX-40 | 1 | Reset zoom from the address editor. |
| P2 | UX-33 | 1 | Distinguish anchors in bookmark lists and support editing without reopening. |
| P2 | UX-48 | 1 | Check visited-link styling in controlled HTTP and local-file cases. Preserve history privacy. |
| P3 | UX-49 | 1 each | De-emphasize the home field while editing the address. Improve discoverability of Reopen when the stack is empty. |

### Round 7 · Preserve the reading position and the task

#### First candidate

The release built in 9 min 25 s. In the same new X11 window test, Firefox passed
draft restoration and activating a found link. The pushed Round 6 binary failed both
assertions after a successful typing check. The first Round 7 candidate passed them,
including Back. Its separate unnamed-field trial recovered “river” while a private
window and a field marked `autocomplete="off"` both reloaded empty. The synthetic
bridge passed 97 checks and the release shell passed 44 unit tests.

Three problems surfaced during verification.

* The first bookmark name appeared selected while Ctrl+A selected the page behind
  the editor. The shell must explicitly transfer the keyboard to the interface.
* At 200%, the search outline drew a vertical stroke in the middle of “Section 42”.
  The text was split across two paint fragments.
* The selector traversal fix made 232 subtests pass and exposed eight failures
  across the `:is()` and `:not()` complex-selector cases. All eight reproduced.
  Four more unexpected passes already occurred on `b0be0fc5809`.

#### WEB-11 · The missing style path

A class change in one branch plus an insertion in its neighbor left an unstyled
node during the subsequent width read. Relative matching had widened the traversal
to the root after script had cleared dirty flags above the local subtree.
[The reduced case](../../tests/wpt/mozilla/tests/css/has-new-sibling.html)
checks both insertion and replacement. Before the change, the reduced probe
reported the same unstyled-node panic as YouTube, a zero-width item and black
text. The candidate produced 42 px and green text.

A separate [three-site diagnostic](classic-review/observations-round7-has.tsv)
used the first candidate (`a1218a718bb7` SHA-256 prefix) with the experimental
selector preference, Linux software rendering and a 1280 × 800 content area.
Firefox 162.0.2 was the live reference. Driver load and focus are milliseconds.
RSS is in MiB. Each cell shows Classic / Firefox. These single cold visits
under shared load test functionality and flag outliers. They cannot establish
a general speed improvement.

| Site | Load | Focus | RSS | Observed result |
|---|---:|---:|---:|---|
| GitLab | 6644 / 1419 | 49.4 / 12.1 | 564 / 1552 | The overlay is gone in the experiment. Header width and content placement differ. |
| IKEA | 5498 / 1913 | 2142.7 / 9.0 | 627 / 1515 | Focus and scroll returned. A driver timeout required a separate desktop screenshot. Images remained blank. |
| YouTube | 2191 / 1491 | 5.7 / 20.4 | 639 / 1915 | Search page rendered and Guide took focus. No panic in this run. Playback remains untested. |

Keep `:has()` disabled by default while WEB-10 remains open. The fallback capture
now reads the same preference overrides as its driver run. Timeouts remain in the ledger.

#### Verification on the second candidate

The rebuilt release (`327120f736b1` SHA-256 prefix) moves keyboard focus to
the bookmark editor and paints the match across adjacent text fragments.
When a nested sibling selector can reach below a neighboring element, layout
now also visits its subtree. A second rebuild removed an unused import.

All 14 matched checks are in **Browser workflows**, cases 53–66. These are
repeatable comparisons for specific reports. The independent critique uses
new tasks. The links below show screenshots in order of execution.

| Issue | Before | After | Firefox | What to inspect |
|---|---|---|---|---|
| UX-41 | [Round 6](classic-review/workflows/53-r6.png) | [Round 7](classic-review/workflows/53-r7.png) | [Firefox](classic-review/workflows/53-ff.png) | Shift+Enter wraps and shows 3 of 3 on the last ferry. |
| UX-44 | [Round 6](classic-review/workflows/54-r6.png) | [Round 7](classic-review/workflows/54-r7.png) | [Firefox](classic-review/workflows/54-ff.png) | Escape then Enter opens Fares to Seaport. |
| UX-41 | [Round 6](classic-review/workflows/55-r6.png) | [Round 7](classic-review/workflows/55-r7.png) | [Firefox](classic-review/workflows/55-ff.png) | Section 42 has a continuous yellow highlight at 200%. |
| UX-44 | [Round 6](classic-review/workflows/56-r6.png) | [Round 7](classic-review/workflows/56-r7.png) | [Firefox](classic-review/workflows/56-ff.png) | After Back, a new query finds river at 42 of 100. |
| UX-40 | [Round 6](classic-review/workflows/57-r6.png) | [Round 7](classic-review/workflows/57-r7.png) | [Firefox](classic-review/workflows/57-ff.png) | Ctrl+0 resets the page from the address field. Check the different reading position after zoom. |
| UX-43 | [Round 6](classic-review/workflows/58-r6.png) | [Round 7](classic-review/workflows/58-r7.png) | [Firefox](classic-review/workflows/58-ff.png) | The draft bridge 123q survives Ctrl+R. |
| UX-46 | [Round 6](classic-review/workflows/59-r6.png) | [Round 7](classic-review/workflows/59-r7.png) | [Firefox](classic-review/workflows/59-ff.png) | The long tab hint stays within a compact box. |
| UX-46 | [Round 6](classic-review/workflows/60-r6.png) | [Round 7](classic-review/workflows/60-r7.png) | [Firefox](classic-review/workflows/60-ff.png) | Back clears the hint even if the pointer stays still. |
| UX-34 | [Round 6](classic-review/workflows/61-r6.png) | [Round 7](classic-review/workflows/61-r7.png) | [Firefox](classic-review/workflows/61-ff.png) | Ctrl+D saves the page and selects the name. |
| UX-34 | [Round 6](classic-review/workflows/62-r6.png) | [Round 7](classic-review/workflows/62-r7.png) | [Firefox](classic-review/workflows/62-ff.png) | Enter commits river 5. The acknowledgement is small and transient. |
| UX-45 | [Round 6](classic-review/workflows/63-r6.png) | [Round 7](classic-review/workflows/63-r7.png) | [Firefox](classic-review/workflows/63-ff.png) | The appended x and the end of East-shore.html remain visible. |
| UX-45 | [Round 6](classic-review/workflows/64-r6.png) | [Round 7](classic-review/workflows/64-r7.png) | [Firefox](classic-review/workflows/64-ff.png) | Home shows the beginning of the URL again. |
| UX-47 | [Round 6](classic-review/workflows/65-r6.png) | [Round 7](classic-review/workflows/65-r7.png) | [Firefox](classic-review/workflows/65-ff.png) | Reopened lines.html is third and keeps its opener. |
| UX-47 | [Round 6](classic-review/workflows/66-r6.png) | [Round 7](classic-review/workflows/66-r7.png) | [Firefox](classic-review/workflows/66-ff.png) | Shift+click creates a window with a single tab. |

Other changes distinguish the selected tab under hover, dismiss hints on Escape
and allow renaming from the sidebar and bookmarks bar. The regular release
again recovered text in an unnamed input while the autocomplete opt-out and
private profile stayed empty. The snapshot requires the same URL, still-empty
fields and a matching identity. It cannot recover arbitrary application state.

The experimental retest repeated the three visits with the same preference.
The YouTube prompt returned without the panic, with some navigation controls
missing. GitLab still put the file list below the fold. IKEA reached interactive
state, missed the ten-second load cutoff and timed out taking a screenshot.
A separate headed capture still lacked the product images.

| Site | Load | Focus | RSS |
|---|---:|---:|---:|
| GitLab | 10161 / 1596 | 44.2 / 12.2 | 577 / 1557 |
| IKEA | — / 1741 | 1708.8 / 14.9 | 622 / 1584 |
| YouTube | 2913 / 3200 | 5.1 / 17.6 | 619 / 1806 |

#### Regular release comparison

[17 regular visits](classic-review/observations-round7.tsv) with matching Firefox
visits, same method and an optional section jump. The subset covers the search
pages, reading and documentation tasks, repositories, and sites with previous
crashes or slow responses. Each median uses the available observations.
Differences in load completion and page content limit speed comparisons.

| 17-site subset | Original Classic | Round 4 Classic | Round 7 Classic | Round 7 Firefox |
|---|---:|---:|---:|---:|
| Median load ms (completed) | 1171 (14) | 1251.5 (16) | 974.5 (14) | 989 (17) |
| Median focus ms (measured) | 11.1 (14) | 15.9 (17) | 20.2 (16) | 20.5 (17) |
| Median RSS MiB (measured) | 507 (17) | 535 (17) | 531.5 (16) | 1480 (17) |
| Focus succeeded | 13 | 16 | 16 | 17 |
| Downward scroll moved | 10 | 12 | 13 | 13 |
| Return to original offset | 14 | 17 | 16 | 14 |

Both browsers completed the two applicable section jumps, on MDN and IKEA.
The Guardian, Reddit and Figma timed out during capture. Their focus times
were 4215.9, 2228.9 and 1438.6 ms. Twitch again timed out in navigation.
The separate desktop captures preserve those four failures in the ledger.
The Guardian and IKEA missed the load cutoff. The GitLab overlay persists
with default settings. Discourse delivers a simpler topic list. Investigate
the response and application startup before assuming a layout cause.

#### Release checks

* Release build succeeded. All 44 release shell unit tests, 97 frontend checks,
  six recovery checks and the desktop draft, Find and Back test passed.
* In [251 WPT files](measurement-notes.md#21-december-2026-selector-invalidation-and-find)
  all results matched expectations on repeat. Relative invalidation gained
  260 subtests with zero losses. The focused 145-file score rose from 84.18%
  to 86.00%. Existing failures, including the abort test crash, still count.
* Scoped Python and Rust formatting and diff checks passed. Repository tidy
  remains blocked by existing EyeDropper specification comments, a missing
  final newline and dependency checks. The unrelated local edit to
  `components/script/coop.rs` stayed outside the release and commits.
* Firefox displayed both the offline review and the standalone comparison
  of following a found link. Use **Review details** to switch rounds and
  **Compare** for the paired task.
* Branch `improvement/classic-daily-driver` contains `9145ee3f49b` (browser
  and regressions), `60bb5f3ab67` (expectations) and `485ad5cc5df` (viewer and evidence).

### Independent review of Round 7 · e9e15822da3

Verified `origin/improvement/classic-daily-driver` at `e9e15822da3b71860f5a3a00957931fbf7938dc5`.
Method: dual-agent (A: alex7, jordan7, sam7, riley7, casey7, heavy7, convert7 · B: detector7)

Seven independent reviewers designed their own local tasks on the pushed release.
Each compared actual Firefox and Classic windows with temporary profiles at 1000 × 740.
These are heuristic assessments. They do not cover screen-reader announcements,
OS focus policy, authenticated websites or long-term restart recovery.

| Persona | Classic H1–10 | Classic | Firefox | Observation |
|---|---|---:|---:|---|
| Alex | 3 4 4 3 3 3 3 4 3 2 | 32 | 35 | Cited the second cutover in a draft and recovered both tabs. The typo was easy to miss. Short strips faded titles prematurely. |
| Jordan | 3 3 3 3 3 3 4 3 4 3 | 32 | 33 | Recovered from a bookmark search typo and resumed typing. Escape kept the new bookmark with its old name. The text suggested it would cancel the save. |
| Sam | 3 4 3 3 4 3 4 4 3 2 | 33 | 32 | At 160% followed a record by keyboard and returned to the highlighted row. Escape left the highlight after Back. Zoom required a submenu. |
| Riley | 3 4 4 3 3 3 4 4 3 3 | 34 | 35 | Retained a draft across a missing file, retry, Back, undo and F5. Missing file, permission errors and previously visited links were hard to distinguish. A stale link preview remained. |
| Casey | 3 4 4 3 3 3 4 4 4 3 | 35 | 36 | Recovered a dispatch draft and recorded Dock 18. Find hid the source address and the selected tab clipped the title. |
| Heavy daily driver | 3 4 4 4 3 3 4 3 4 3 | 35 | 35 | Opened 24 tickets, recovered an edited owner and opened a second window. The overflow strip showed no change after a successful middle-click. |
| Firefox convert | 3 4 4 3 4 3 3 3 3 3 | 33 | 35 | Found a rota, pasted its URL and recovered the draft. Switching to the address interrupted Find and clipped the week number in the title. |

Classic **33.4/40** (234/7), Firefox **34.4/40** (241/7). The minimum rose from
29 to 32. All seven cleared the individual threshold. The mean gained 1.9 points
using unrounded values. One consecutive review without a new P0 or P1. The 36-point
mean and two consecutive reviews remain open. Find contrast, active-tab clarity
and draft retention drew positive feedback. The returning workflows matter more
than cross-round differences between unrelated tasks.

The independent detector flagged compact padding on the address field. Its desktop
checks found enough space at this size. It confirmed the bookmark ambiguity, a
truncated title with a URL-only tooltip and a tooltip over a keyboard-opened menu.
Live detector overlays and CDP were unavailable.

| Priority | ID | Reports | User impact and next check |
|---|---|---:|---|
| P2 | UX-50 | 3 | A miss looks like a successful count, far from the query. Add a cue near typing and search refinement. |
| P2 | UX-51 | 3 | Short tab strips truncate important title endings on selection. Widen them when space permits. |
| P2 | UX-52 | 2 | Find hides the source, Ctrl+L interrupts it. Keep the site identifiable while searching and support resuming. |
| P2 | UX-34 | 1 + detector | Distinguish a new saved bookmark from an existing rename and explain Escape. |
| P2 | UX-53 | 1 | No visible confirmation when a background tab opens beyond the strip. Show the count and position in overflow. |
| P2 | UX-54 | 1 | Make zoom adjustments and current scale directly available from the menu. |
| P2 | UX-55 | 1 | Differentiate missing and unreadable local files and show the decoded path. |
| P2 | UX-56 | 1 | Allow Escape after leaving Find to dismiss its old highlight without clearing other selections. |
| P2 | UX-48 | recurring | Local visited links never change color. Layout disables visited styling and anchors use the unvisited state. A privacy-preserving history partition and paint-only styling need dedicated coverage. |
| P3 | UX-46 | 1 + detector | Clear the outgoing destination on navigation. Avoid lingering tooltips over menus and show bookmark names. |
| P3 | UX-57 | 1 | Distinguish filtered matches from total tab count. |

### Round 8 · Keep the source and the action visible

#### WEB-12 · What the slow focus probe measures

The original probe runs **after** the WebDriver screenshot. A client timeout
after six seconds can leave the server busy with that request. Armature can
wait ten seconds for a stable frame after the animation frame callback.
Time an in-document operation separately before interpreting a long driver
round trip as a slow input event.

Two [five-site diagnostic sets](classic-review/timing-diagnostic.tsv) used
the same Round 7 release, Firefox reference, 650 ms settling time and software
rendering. One requested the screenshot, the other skipped it. Each launched
a fresh process. All values below are milliseconds. The inner probe includes
target discovery, hit testing, focus and reading a label. The call column
times only `el.focus()`. These diagnostics ran on a shared machine and the
visits overlapped. Neither measures input to paint.

| Classic visit | Capture | Driver | Page probe | Focus call | Driver without capture | Page without capture | Focus call without capture |
|---|---|---:|---:|---:|---:|---:|---:|
| Guardian | timeout | 4318.6 | 40.2 | 30.3 | 80.4 | 38.0 | 29.8 |
| Reddit | timeout | 3879.2 | 71.1 | 61.6 | 253.2 | 24.6 | 2.2 |
| IKEA | image | 239.6 | 196.5 | 191.5 | 1237.8 | 194.1 | 174.3 |
| Twitch | image | 561.1 | 11.2 | 8.8 | navigation timeout | — | — |
| Figma | timeout | 3843.4 | 10.3 | 5.9 | 159.4 | 37.5 | 7.2 |

For Guardian both Classic visits focused “Support us”. The in-page probes
differed by 2.2 ms. The roughly four-second gap is consistent with waiting
for the older request. Firefox received different content, and one of its
Guardian sessions was 1280 × 650. Reddit and Figma also changed during loading.
On IKEA the US English button took 174–192 ms inside Classic against 2–3 ms
in Firefox. WEB-10 still needs profiling. The original driver times remain in
the main ledger. Future comparisons record both clocks and mark timeouts.

Two additional Armature-only profiler samples used `--profile=60` and
`--profiler-trace-path`. Counting layout records written while waiting for
the first focus probe showed six long passes (124–195 ms) in one interval
and four (73–100 ms) in another. The first in-page measurements were 142.2
and 112.6 ms. Repeating with focus already held took 3.1–9.4 ms.
Trace writes are asynchronous. These intervals can include unrelated work.
One diagnostic mistakenly requested an Armature trace from Firefox and
failed before it could time focus. The paired Firefox data above came from
the separate timing runs. A reduced reproduction still needs to distinguish
script-triggered reflows from the rendering cost of changing focus.

#### Changes and desktop verification

Cases 67–81 compare the same stages on Round 7, Round 8 and Firefox.
Open **Browser workflows** and use the arrow keys to step through them.
These are separate from the seven independent assessments.

| Issue | Round 7 | Round 8 | Firefox | Result |
|---|---|---|---|---|
| UX-50 | [Before](classic-review/workflows/67-r7.png) | [After](classic-review/workflows/67-r8.png) | [Reference](classic-review/workflows/67-ff.png) | A typo changes the input background and shows “No matches” beside it. |
| UX-52 | [Before](classic-review/workflows/68-r7.png) | [After](classic-review/workflows/68-r8.png) | [Reference](classic-review/workflows/68-ff.png) | Find keeps the filename or host visible where space permits. Ctrl+L and Escape return to the match. |
| UX-56 | [Before](classic-review/workflows/70-r7.png) | [After](classic-review/workflows/70-r8.png) | [Reference](classic-review/workflows/70-ff.png) | The second Escape clears the Find selection. A dialog gets first refusal and an ordinary selection survives in cases 80–81. |
| UX-54 | [Before](classic-review/workflows/71-r7.png) | [After](classic-review/workflows/71-r8.png) | [Reference](classic-review/workflows/71-ff.png) | The menu exposes zoom out, current scale with reset and zoom in. Changing scale leaves it open. |
| UX-34 | [Before](classic-review/workflows/72-r7.png) | [After](classic-review/workflows/72-r8.png) | [Reference](classic-review/workflows/72-ff.png) | Ctrl+D saves immediately. The editor explains that Escape retains the original name and offers View bookmarks. |
| UX-55 | [Before](classic-review/workflows/74-r7.png) | [After](classic-review/workflows/74-r8.png) | [Reference](classic-review/workflows/74-ff.png) | The error names the missing file. Technical details include the decoded path. |
| UX-46 | [Before](classic-review/workflows/75-r7.png) | [After](classic-review/workflows/75-r8.png) | [Reference](classic-review/workflows/75-ff.png) | Retry, then Tab. The first candidate still showed the outgoing URL. Clearing pending hover text on an error removed it. |
| UX-55 | [Before](classic-review/workflows/76-r7.png) | [After](classic-review/workflows/76-r8.png) | [Reference](classic-review/workflows/76-ff.png) | A file that exists without read permission gets a distinct access error. |
| UX-51 | [Before](classic-review/workflows/77-r7.png) | [After](classic-review/workflows/77-r8.png) | [Reference](classic-review/workflows/77-ff.png) | Tabs can use 264 px each, up from 200. Long titles still truncate. |
| UX-53 | [Before](classic-review/workflows/78-r7.png) | [After](classic-review/workflows/78-r8.png) | [Reference](classic-review/workflows/78-ff.png) | After a background middle-click the strip shows 24 tabs and keeps the active page. |
| UX-57 | [Before](classic-review/workflows/79-r7.png) | [After](classic-review/workflows/79-r8.png) | [Reference](classic-review/workflows/79-ff.png) | Tab search retains the window heading and indicates more rows above. Filtering labels the match count. |

The desktop search for “river” returned five matches, three with Match case
and two with Whole words also selected. Ctrl+L followed by Escape kept both
filters. The Unicode checks use original text offsets. The 1,000-match cap
and the single-text-node boundary remain. At narrow widths the controls
shorten and the source can disappear. UX-48 remains open. Showing visited
links requires a privacy-preserving implementation in the engine.

#### WEB-13 · Collapsed product grid (P1)

The first four IKEA images loaded in both browsers with matching intrinsic
widths of 640, 400, 400 and 400 px. All five Classic cards had the same
rectangle, (646, 262) at 586 × 781. Firefox placed them at (48, 250),
(646, 250), (945, 250), (646, 550) and (945, 646). The named areas in
the 56.25 em layout depend on `:has(> :nth-child(5):last-child)`.
The computed grid areas were `none` on default Classic. The items
therefore shared one implicit cell.

The [reproduction](../../etc/classic/relational-grid.html) has no external
assets. It removes and restores the final card. The three counts of distinct
positions were 1, 1, 1 on [default Classic](classic-review/workflows/82-r8.png)
and 5, 4, 5 with [relative selectors enabled](classic-review/workflows/82-experiment.png).
[Firefox](classic-review/workflows/82-ff.png) also places all five. The
live experimental visits timed out during diagnosis. Keep WEB-10 open and
test dynamic invalidation and performance before enabling this by default.

#### WEB-14 · Different documents (P2)

[Page samples](classic-review/page-delivery.tsv) separate content differences
from layout errors. Discourse delivered Classic a body with the class
`crawler`, two scripts and no modules. Firefox got 40 scripts including
28 modules. The Classic table of links and Firefox welcome screen therefore
exercise different content. Wikipedia had an expanded language list in
Classic and a donation overlay in Firefox. Keep these visible in the
comparison. The measurements alone cannot establish why the site chose
a particular response.

#### Full comparison with Firefox 162.0.2

[50 paired visits](classic-review/observations-round8.tsv), Linux software
rendering, geckodriver 0.36.0. Round 8 used candidate `9a3e21efc73b`.
Subsequent changes were in Classic markup. The headless engine was unchanged.
Counts cover all attempts. Medians use observed values only, with the sample
size in parentheses. The runs share machine resources and live content changes.

| Measure | Original Classic | Round 4 Classic | Round 8 Classic | Round 8 Firefox |
|---|---:|---:|---:|---:|
| Driver captures | 39 | 46 | 42 | 50 |
| Focus acquired | 34 | 44 | 42 | 47 |
| Scrolled and returned | 24 | 29 | 31 | 31 |
| Load ms | 1264.5 (46) | 1235 (49) | 1295.5 (44) | 1289 (48) |
| Driver focus ms | 11.6 (39) | 11.6 (50) | 14.3 (46) | 22.5 (50) |
| Page probe ms | — | — | 8.1 (42) | 10 (47) |
| Focus call ms | — | — | 6.1 (42) | 10 (47) |
| Process tree RSS MiB | 458.5 (50) | 509.5 (50) | 479 (47) | 1493.5 (50) |

Classic improved task counts over baseline, but lost captures and focus
successes since Round 4. There is no general load-time win. Separate
desktop visits at eight seconds supplied all eight missing images, including
the mostly empty Twitch and Commons results. Four section jumps in each
engine returned to the prior position. A challenge page, short page or
unavailable action limits what a successful probe establishes.

Seven Firefox windows changed height after navigation. The harness now
retains the first dimensions, corrects the viewport before taking the
screenshot and labels resized frames. [Twelve repeats](classic-review/observations-round8-confirm.tsv)
with `b87628b84c87` covered six affected sites. A further
[seven repeats](classic-review/observations-round8-final.tsv) with the final
release covered Al Jazeera and several slow or incomplete sites. All seven
Firefox repeats of the mismatched frames reached 1280 × 800. Correcting the
size after load does not remove possible effects of the initial viewport.

The final seven deliberately include hard cases. Classic obtained three
driver screenshots and three successful focus probes against seven of each
for Firefox. AP stalled at focus. Twitch, Commons and Al Jazeera timed out
during navigation. On IKEA, the three Classic focus calls took 223.9, 221.7
and 225.8 ms against 3, 1 and 1 ms for Firefox. See the
[paired timings](classic-review/focus-timing.tsv) and [all attempts](classic-review/metrics.tsv).
Investigate the repeated stalls and failed images before claiming a speed gain.

#### Release checks

* `./mach build --release` succeeded. The final binary was `ddda3ebf7ed5`
  by SHA-256 prefix. All 44 shell release tests, 114 frontend assertions,
  six recovery checks and nine Find checks passed. Real desktop tests
  exercised draft recovery, Find, link activation, Back and cases 67–81.
* All [261 WPT files matched expectations](measurement-notes.md#21-december-2026-escape-and-dialog-cancellation).
  The ten Escape and dialog tests scored 100% in both browsers. The existing
  navigation crash and other expected failures remain.
* Rust and Python formatting of the touched files and diff checks passed.
  Repository tidy still flags EyeDropper source and dependency checks.
  The isolated build kept the existing local edit to `components/script/coop.rs`
  outside this release and branch.
* Firefox displayed the portable comparison, persona details and the new
  **Visible problems** filter, which showed 21 of the 50 Round 8 sites.
  Toggle **All sites** to include variants and cosmetic differences.
* `improvement/classic-daily-driver` contains `94d15cdae68` (browser and
  regressions) and `66821976282` (tools and visual evidence).

### Independent review of Round 8 · 22b30c21d6c

Method: dual-agent (A: alex8, jordan8, sam8, riley8, casey8, heavy8, convert8 · B: detector8)

Seven fresh, isolated local workflows on the pushed revision. Each reviewer
used both actual browsers at 1000 × 740. The harness used temporary profiles,
software rendering and an explicit window focus step. Screen-reader output,
restart persistence and automatic OS focus transfer remain unverified.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 3 4 3 2 2 3 3 3 4 2 | 29 | 33 | Reopened the stock page at its old position. Space after middle-click followed the link again in the original tab. Quick Escape missed the last Find edit. |
| Jordan | 3 4 4 3 3 3 4 3 3 3 | 33 | 35 | Saved and renamed a bookmark, then resumed typing. Bookmarks kept a blue search ring while input went to the draft. First save lacked Undo. |
| Sam | 3 4 4 3 2 3 3 4 2 1 | 29 | 32 | Completed dispatch at 160%. Tabbing to Apply changed no pixels on the button. The user had to guess where Enter would act. |
| Riley | 3 4 4 3 3 3 3 3 4 3 | 33 | 34 | Reopened an expense draft after recovering from a missing policy. Find missed visible input values and similar titles lost the distinguishing suffix. |
| Casey | 4 4 4 4 3 4 3 4 4 3 | 37 | 35 | Returned to a receipt, resumed a claim and recovered the finished draft and scroll after closing. Neither browser restored the reopened caret. |
| Heavy daily driver | 3 4 4 3 3 3 4 3 4 4 | 35 | 36 | Handled 24 background proposals and two windows, found Aspen and recovered an edited proposal. Visited links still looked new. The first visible tab icon clipped. |
| Firefox convert | 4 4 4 3 2 3 3 4 3 2 | 32 | 35 | Completed the stock lookup. At wraparound Next moved 46 px. Clicking the same point silently enabled Whole words. |

Classic averaged **32.6/40** (228/7), down 0.9 points using unrounded
scores. Firefox averaged **34.3/40** (240/7). The minimum fell to 29.
Four new P1 reports reset the clean review count to zero. Recovery of
drafts and reading position, active-tab contrast and keyboard access to
the error actions were strengths.

The detector independently reproduced the moving Next button and found
a bookmark edit collision at 360–396 px. Its static scan again warned about
address field padding. The 1000 px captures showed clear insets. No live
detector overlay, CDP or console scan was available.

| Priority | ID | Evidence | User impact and action |
|---|---|---|---|
| P0 | WEB-15 | Commons and local video | Preloaded video can consume multiple GiB and stall navigation. Bound decoded storage and test replay. |
| P1 | UX-58 | Firefox convert and detector | A second click at the same position changes filters at wraparound. Stabilize the control positions. |
| P1 | UX-59 | Sam | Keyboard focus disappears on Apply. Ensure focused controls have a visible default. |
| P1 | UX-60 | Alex | Space after a background open replaces the working page. Preserve scrolling and Enter activation. |
| P1 | UX-61 | Riley | Find gives a false negative inside an editable draft. Search live text and exclude hidden and password controls. |
| P1 | WEB-16 | Twitch and a local object graph | A diagnostic object preview can stall ordinary browsing. Avoid unused debugger work. |
| P2 | UX-62 | Jordan | After closing a tab the sidebar implies focus where typed text will not go. Clear stale focus on switch. |
| P2 | UX-63 | Alex | Escape during the 140 ms delay loses the last Find edit. Flush the final query. |
| P2 | UX-64 | detector | At 360 px the new bookmark badge takes the name field's space. Give editing priority. |
| P2 | UX-65 | Alex and Firefox convert | Match case and Whole words resemble status text. Distinguish the controls and add shortcuts. |
| P2 | UX-48, UX-51 | Heavy and Riley | Previously opened links and same-prefix titles are still hard to distinguish. |
| P3 | UX-34, UX-53 | Jordan and Heavy | Offer an immediate bookmark undo, move confirmation nearer the edit and avoid a partially clipped icon in the strip. |

### Round 9 · Keep control during search and media playback

The release addresses the four P1 workflows from the Round 8 review. Open
**Browser workflows** in the [viewer](../../etc/classic/README.md) for cases
83–96. Select Firefox in either pane. The two default panes show Classic
before and after each change.

| ID | What changed | Headed check |
|---|---|---|
| UX-58, UX-65 | Reserve space for counts, wrap and misses. Outline the search options and add Alt+C and Alt+W. | Clicking Next twice at x=747 cycles 2 → 1 → 2. Previously the second click toggled Whole words. [Before](classic-review/workflows/92-r8.png) · [After](classic-review/workflows/92-r9.png) |
| UX-59 | Show keyboard focus on default controls. | Tab from ETA to Apply now outlines the button. Enter confirmed the selected row. [Before](classic-review/workflows/84-r8.png) · [After](classic-review/workflows/84-r9.png) |
| UX-60 | Let Space scroll while a hyperlink has focus. | After a middle-click, Space [scrolled the dispatch list](classic-review/workflows/83-r9.png) and left the second tab in the background. Enter still followed a link after Find. |
| UX-61 | Search current input and textarea values. Exclude passwords, disabled and hidden fields and stale textarea defaults. | Searching for taxi visits two text fields, [Notes](classic-review/workflows/88-r9.png) and the confirmation. Formerly two results included stale text. Field selection is gray and less obvious than yellow page highlights. |
| UX-62, UX-63 | Clear sidebar focus on switch. Complete a pending query on Escape. | The search ring clears on tab change. Pressing Escape within 140 ms of typing orb [locates dock 43](classic-review/workflows/89-r9.png). |
| UX-64, UX-34 | Give the bookmark name more room at small widths and offer Undo bookmark. | At 360 px the [new name and actions fit](classic-review/workflows/93-r9.png). Confirmation placement, similar titles (UX-51), clipped tab icons (UX-53) and visited-link cues (UX-48) remain open. |

#### WEB-15 and WEB-16

Tracing Commons showed the FFmpeg prefix decoder retaining decoded pictures.
A 12-second 640 × 360 clip contains 288 frames. Keeping each in RGBA costs
about 253 MiB per copy. The player now reads compressed packets on demand,
seeks from a keyframe, avoids copying unchanged prefixes and releases the
player lock while decoding. Video-only playback can use the wall clock.
The first candidate advanced the clock without painting. The final build
delivers frames in the expected channel order and notifies the page.
Compare [Round 8](classic-review/workflows/95-r8.png),
[Round 9](classic-review/workflows/95-r9.png) and
[Firefox](classic-review/workflows/95-ff.png). Rewind also changed the picture.

Twitch sampled in debugger preview creation as well as media handling. Skip
debugger-only previews when disconnected. The long console message still prints.
[Three trials per binary](classic-review/local-performance.tsv) on a shared
Linux machine gave these medians. Times include normal scheduling noise.

| Local task | Round 8 | Round 9 release |
|---|---:|---:|
| Paused video, process peak | 798.7 MiB | 304.6 MiB |
| Process start to observed loadeddata | 709 ms | 357 ms |
| Log a nested object with repeated references | 842.58 ms | 2.46 ms |

Audio and compressed input still grow with duration. Growing prefixes are
demuxed again. Long playback, device output, MSE seeks and A/V sync need
separate tests. One visible video frame on a live site cannot verify playback.

#### Paired website visits

The [measurements](classic-review/focus-timing.tsv) distinguish the driver
call, page code and focus itself. A 250 ms process-tree sampler stopped visits
above 4 GiB. The threshold applies to both browsers. Samples can overshoot it.
No desktop retry followed a memory stop.

| Site | Round 8 peak MiB | Round 9 release peak MiB | Release result |
|---|---:|---:|---|
| Twitch | 4,213 stopped | 741 | Player and tiles appeared. Navigation still took 8.1 s. |
| Wikimedia Commons | 4,129 stopped | 531 | Picture and controls match. The section jump returned to the top. |
| Al Jazeera | 1,448 | 892 | Central video painted. Side images remain missing. |

The [visit ledger](classic-review/metrics.tsv) retains each run and failure.
The 17-site candidate comparison used the same IDs as the corresponding
subsets below. Response is median driver time in ms over returned calls.
A return check measures the original scroll position and can succeed on
a short page or access gate.

| Browser and run | Focus | Scrolled down | Returned | Response | Calls |
|---|---:|---:|---:|---:|---:|
| Classic original | 9 | 7 | 10 | 25.7 | 10 |
| Classic Round 8 | 13 | 11 | 14 | 162.3 | 14 |
| Classic round9, 274fc394c6da | 16 | 12 | 17 | 134.6 | 17 |
| Firefox matched to round9 | 15 | 11 | 14 | 22.2 | 16 |

Four Classic screenshot calls timed out. The Guardian, Reddit, Figma and
Naver have separate desktop captures. Firefox exceeded the memory cutoff on
AP. GitLab and IKEA still show major layout gaps. The three-site repeat
called round9-final used the intermediate clock fix (6a3e579a9a27).
The actual release is **round9-verified** (2f899ca0e3ba). All five paired
visits including YouTube and the Guardian focused and returned, three scrolled
in each browser. Median response was 65.3 ms vs 27.5 ms in Firefox. On the
Guardian, capture timed out and the next driver call took 4,481 ms despite
only 28 ms inside the page. Keep investigating queuing and capture.

#### Release checks

* Release build succeeded in 54 s. All 16 media and 44 shell unit tests passed.
  All [281 WPT files](measurement-notes.md#21-december-2026-console-and-keyboard-activation)
  matched expectations, including known failures.
* 116 frontend, 15 Find and six recovery checks passed. Desktop checks covered
  reload, link activation, Back, keyboard and pointer work. Firefox displayed
  the review, the portable comparison and the complete Round 8 site filter.
* Touched Rust and Python formatting, Ruff and diff checks passed. Tidy still
  reports unrelated EyeDropper and dependency issues. The pre-existing local
  edit in components/script/coop.rs stayed outside the build and commits.
* Branch `improvement/classic-daily-driver` contains `53de9212bb8` (media),
  `aafd40597d3` (console), `9479dc06508` (browser UX) and `020a3054d1e` (evidence).

### Independent review of Round 9 · ad99b21d09f

Method: dual-agent (A: alex9, jordan9, sam9, riley9, casey9, heavy9, convert9 · B: detector9)

Seven independent reviewers compared the verified release with Firefox using
their own isolated local workflows on a Linux software desktop at 1000 × 740.
Classic averaged **34.3/40** (240/7), up 1.7 points. The minimum rose from 29
to 32. Firefox averaged **33.6/40** (235/7). These tasks differ across rounds.
The average remains below 36. One new high-severity issue resets the clean
review count to zero.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 4 4 3 3 4 3 3 | 36 | 35 | Compared two fare sheets and resumed the budget. Undo restored prices but no caret. The tab menu did not identify what would reopen. |
| Jordan | 3 3 4 3 3 3 4 3 4 3 | 33 | 33 | Recovered from a mistyped bookmark search. The filter still looked focused while Page Down scrolled the page. Saving and renaming were hard to distinguish. |
| Sam | 3 4 4 4 3 3 4 3 3 2 | 33 | 35 | Located and checked a dispatch route at 160%. Its checkmark looked like an empty square. The zoom action was unexplained from the keyboard. |
| Riley | 3 4 4 3 4 4 4 4 3 4 | 37 | 34 | Reconciled two charges, recovered from a typo and restored the invoice with its comment. Escape kept the yellow highlight after leaving Find. |
| Casey | 4 4 3 3 3 3 4 4 3 2 | 33 | 32 | Retained a note across task switches. Reopening preserved text but lost editing focus. Hovering the close button showed only a page title. |
| Heavy daily driver | 4 4 4 4 3 3 4 3 4 3 | 36 | 33 | Managed 24 background quotes and another window. Filtering worked. Visited links, hidden query IDs and repeated window labels made scanning harder. |
| Firefox convert | 3 4 3 3 3 3 3 4 3 3 | 32 | 33 | Recovered a handover and reopened the schedule. Quick Enter wrapped to the earlier deadline and Ctrl+F cleared the active query. |

The active-tab stripe, Find counts, wrapped results, bookmark recovery hints
and compact tab menu helped. The arrow tooltips already document Enter and
Shift+Enter. The detector found one possible padding issue in the address
field. Captures showed clear insets but confirmed ambiguous long bookmark
titles. No CDP overlay, screen reader, real profile or restart testing.
The desktop harness explicitly assigned window focus.

| Priority | ID | Reports | Next action |
|---|---|---|---|
| P1 | UX-66 | Sam, reproduced | Draw a visible check and partial mark without relying on an installed symbol font. |
| P1 | WEB-10, WEB-13 | Two site timeouts in seven trials | Bound style work on local child mutations, check adjacent anchors and measure again. |
| P2 | UX-67 | Alex, Casey | Return to the same editing position only if the original field is still eligible, empty and unchanged. |
| P2 | UX-68, UX-69 | Firefox convert | Investigate the wrong deadline on quick Enter. Restore Ctrl+F selection and count while Find is open. |
| P2 | UX-62, UX-34 | Jordan | Clear the filter focus after navigating within a tab. Label the editable name separately from the completed save. |
| P2 | UX-70, UX-51 | Sam, detector | Explain the zoom reset on focus. Show enough bookmark title and address to tell October from November. |
| P2 | UX-48 | Heavy | Local links still lack visited styling. A privacy-safe engine implementation remains necessary. |
| P3 | UX-71, UX-72 | Alex, Casey, Heavy | Identify the closed tab in the menu, describe the close button and retain distinguishing query IDs in the picker. |
| P3 | UX-73, UX-74 | Riley, Jordan | Review selection color on Escape, Find miss guidance and transient old-tab identity during new-tab creation. |

### Round 10 · Recognize a choice and resume editing

The [comparison viewer](../../etc/classic/README.md) opens on case 98. Select
a column heading in **Review** for the seven tasks behind that score.
Cases 97–111 have paired Classic and Firefox captures.

| Issue | Before | Round 10 | Firefox | Result |
|---|---|---|---|---|
| UX-66 | [Square](classic-review/workflows/98-r9.png) | [Tick](classic-review/workflows/98-r10.png) | [Reference](classic-review/workflows/98-ff.png) | At 160%, the selected route, partial route and disabled selection use distinct marks. CSS borders avoid fallback glyphs. Space toggled the first row off again. |
| UX-67 | [Lost caret](classic-review/workflows/103-r9.png) | [Resumed](classic-review/workflows/103-r10.png) | [Reference](classic-review/workflows/103-ff.png) | Undo a close and type a before b. Classic restored “room 136 ab” with no extra click. Both other captures still read “room 136 b”. |
| UX-68 | [First result](classic-review/workflows/104-r9.png) | [Second](classic-review/workflows/104-r10.png) | [Reference](classic-review/workflows/104-ff.png) | Click inside the first Cutoff, search for cutoff at 100 ms per key and press Enter. The second deadline is 17:00. |
| UX-69 | [Empty bar](classic-review/workflows/105-r9.png) | [Selected query](classic-review/workflows/105-r10.png) | [Reference](classic-review/workflows/105-ff.png) | Ctrl+F keeps the count and selects the active query. Shift+Enter returns to the first deadline. |
| UX-34 | [First save](classic-review/workflows/107-r9.png) | [Labeled field](classic-review/workflows/107-r10.png) | [Reference](classic-review/workflows/107-ff.png) | The name field identifies what typing changes. The action changes from a saved confirmation to saving an edit. |
| UX-51, UX-62 | [Sidebar](classic-review/workflows/110-r9.png) | [Preview](classic-review/workflows/110-r10.png) | [Reference](classic-review/workflows/110-ff.png) | Down after a filter shows title and destination beside the list. Activating the bookmark releases sidebar focus. Pointer activation also cleared it. |
| UX-70 | [Zoom](classic-review/workflows/100-r9.png) | [Reset hint](classic-review/workflows/100-r10.png) | [Reference](classic-review/workflows/100-ff.png) | Tabbing to 160% shows the reset action and shortcut. |
| UX-71, UX-72 | [Menu](classic-review/workflows/101-r9.png) | [Named tab](classic-review/workflows/101-r10.png) | [Reference](classic-review/workflows/101-ff.png) | Reopen names the tab. The [close tooltip](classic-review/workflows/109-r10.png) names the action. Local tab search keeps query IDs and groups results by window. |

**Recovery limits.** Only eligible captured fields can receive the prior
selection. Tests preserved a different focus choice and newer text, skipped
an invisible input and retained login and autocomplete exclusions. The
same-URL and ten-minute limits still apply. Script-managed editors, restart
and accessibility technology remain unverified.

**Find limits.** The old search started from a collapsed caret two characters
into the first match. The first candidate ignored that caret but reused the
previous result number after reload, even after Ctrl+Home. The release keeps
that number only within a search to support typo correction. All three quick
trials from the top found result two. With automatic scroll restoration and
no Ctrl+Home, the sequence was two, one, two. Classic prioritizes the current
reading position and wraps from the lower viewport. Firefox gave two, two,
two. Keep this difference on UX-68. UX-48 and UX-73–74 remain open.

#### WEB-10 and WEB-13 · Cost of updating one card

Previously a child change inside a relative selector search could request a
restyle of the entire document. The prototype chooses the highest potentially
affected ancestor, including the parent of possible sibling anchors. It keeps
the document fallback for shadow boundaries. Layout workers now share the
child marker atomically.

[Local trials](classic-review/selector-performance.tsv) used alternating runs
of Round 9 and the isolated selector build (`31778baa86a5`). Three runs of
24 measured mutations per size, with two warmups each, verified parent,
descendant and sibling styling. Median of the per-run lower medians went from
3.18 to 1.77 ms beside 500 rows and from 12.44 to 7.13 ms beside 2,000.
The [fixture](../../etc/classic/selector-mutations.html) forces layout too.

**Keep relative selectors experimental.** Seven paired visits per version
improved from five to seven successful focus checks and five to six returns.
Driver captures fell from four to three. Twitch still timed out on scroll.
IKEA's layout separated the cards, but the photos were missing. Its driver
response took 4,506 ms following a capture timeout, with 217 ms inside
focus. Figma timed out on capture in the second run. Load events were
missing on three Classic visits in each run. These are shared-machine,
live-content observations. Causality is unresolved.

#### Website and release checks

[All attempts](classic-review/metrics.tsv) and [both clocks](classic-review/focus-timing.tsv)
include timeouts. The eleven-site default-settings candidate (`3691a299a4f6`)
focused and returned on eleven sites, up from nine in Round 8 and seven in the
original subset. Eight scrolled, up from seven and five. Median driver times
were 70.4 ms in Classic and 21.3 ms in Firefox. The original Classic median
was 38.9 ms on just seven responses. The Guardian, Reddit and Amazon needed
desktop captures. Firefox received a continuation page from Amazon.

The final five-site repeat (`round10-verified`, `03118033d98d`) captured and
focused all five in each browser. Two could scroll. Classic returned on all
five and Firefox on four. Classic median response was 23.3 ms vs 16.6 ms.
Default Classic still hid most of GitLab and collapsed IKEA's gallery. Both
lacked load events. Twitch and YouTube navigation completed. This does not
check streaming quality.

* The release build succeeded in 33 seconds after the Find adjustment. The
  preceding builds took 8 min 56 s for the selector prototype and 1 min 52 s
  for the integrated candidate.
* All 44 shell unit tests, 125 frontend checks, 17 Find checks and 10 recovery
  checks passed. The desktop regression verified reload, Find, Enter and Back.
  Firefox displayed the updated review, portable comparison and site filter.
* All [291 WPT files](measurement-notes.md#21-december-2026-checkbox-appearance-and-relational-restyles)
  matched expectations. The README corrects the transposed Firefox and Armature
  columns from Round 9. Format, Ruff and diff checks passed. Tidy still reports
  pre-existing EyeDropper and dependency issues. The local coop.rs change stayed isolated.
* `improvement/classic-daily-driver` contains `8503dfc7c66` (selector scope),
  `10145f7a2c6` (checkboxes), `f592886b6d4` (Classic) and `24529d864b6` (viewer and evidence).

### Independent review of Round 10 · 821033a682f

Method: dual-agent (A: alex10, jordan10, sam10, riley10, casey10, heavy10, convert10 · B: detector10)

Classic averaged **34.7/40** (243/7), up 0.4 points. The minimum fell from 32
to 30. Firefox averaged **34.3/40** (240/7). The seven reviewers independently
chose complete tasks in fresh 1000 × 740 Linux software desktops with isolated
local profiles. Tasks vary across rounds. One newly reproduced P1 resets the
clean review count to zero.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 3 4 3 4 3 3 3 | 35 | 34 | Restored the correct balance even after a rapid close and reopen. Both opened ledger links still looked new. Find options competed with the arrows. |
| Jordan | 3 3 4 3 3 3 3 3 4 3 | 32 | 33 | Corrected a bookmark typo and canceled a rename. The first save instruction clipped before the Enter hint. The confirmation was far from the star. |
| Sam | 3 4 3 3 3 3 3 3 3 2 | 30 | 35 | Found section 54 at 160%. Resetting zoom jumped to sections 83–94 with the focused link offscreen. The badge repeated it at 200%. Find controls were small. |
| Riley | 3 4 4 4 4 3 4 4 4 3 | 37 | 36 | Recovered from a missing file. The draft and caret survived reload and undo. Two tabs had identical visible titles and the reference link stayed blue. |
| Casey | 4 4 4 4 4 3 4 4 4 4 | 39 | 36 | Resumed a shift handoff at the exact insertion point after closing it. The short tab menu named the closed tab but faded the end of handoff. |
| Heavy daily driver | 3 4 4 4 3 3 4 3 4 4 | 36 | 34 | Opened 24 routes and another window, keeping both notes. No link indicated a route already opened. A clipped row appeared below the tab list heading. |
| Firefox convert | 4 4 4 3 3 3 4 4 3 2 | 34 | 32 | Restored a directory and finished an incident note. A failed Find preserved the reading position. Unmarked opened links and unclear Find toggles needed work. |

Returning to the draft and caret, error recovery, active-tab marking and
explicit Find misses helped people recover. A separate detector run returned
one static padding warning. The address and Find text had clear insets in
actual captures. The detector confirmed clipping on a long Find source filename.
No runtime overlay or CDP access to browser chrome. No screen-reader or restart
coverage. The harness assigned initial window focus.

| Priority | ID | Reports | Next action |
|---|---|---|---|
| P1 | UX-75 | Sam, reproduced | Keep the focused control or visible passage in view during zoom, including the reset badge. |
| P2 | UX-48 | Alex, Heavy, Riley, Firefox convert | Distinguish opened links without exposing browsing history. Test modified, middle and ordinary clicks. |
| P2 | UX-76 | Sam, Alex, Firefox convert | Group the match count and arrows. Make persistent options identifiable and explain keyboard actions on focus. |
| P2 | UX-62 | Jordan | Shorten the first save instruction, make completion explicit and keep the Escape advice. |
| P2 | UX-77 | Riley, Casey | Preserve distinguishing title suffixes on the strip and allow room for the closed tab name in its menu. |
| P3 | UX-78 | Heavy | Inspect clipped tab list rows when the restored item is near the end. |
| P3 | UX-74, UX-79 | Alex, detector, Jordan | Suggest relaxing restrictive Find filters on failure, indicate clipped filenames and review confirmation placement. |

### Round 11 · Keep your place while reading

From `821033a682f` on `origin/improvement/classic-daily-driver`. Zoom is
`60acc8e05e5`, link feedback and input handling are `b5f5238ca61`, Classic
controls are `435ff477978`, and the comparison tools and evidence are
`7633ed9ba9f`. The graphical viewer includes 130 workflows. Open the local
report at `#ux/112` for the zoom comparison or `#review/10` for the eight
issues and outcomes. Click any issue to jump to its evidence.

| Issue | Round 10 | Round 11 | Firefox | Observation |
|---|---|---|---|---|
| UX-75 | [Before](classic-review/workflows/112-r10.png) | [After](classic-review/workflows/112-r11.png) | [Reference](classic-review/workflows/112-ff.png) | Ctrl+0 kept section 54 in view. It previously jumped to 83–94. The badge at 200% passed too. |
| UX-75 | [Before](classic-review/workflows/116-r10.png) | [After](classic-review/workflows/116-r11.png) | [Reference](classic-review/workflows/116-ff.png) | After five Page Downs Classic centered on 49. Enlarging now keeps 49 near the middle. It previously centered on 29. Firefox initially scrolled farther. |
| UX-48 | [Before](classic-review/workflows/118-r10.png) | [After](classic-review/workflows/118-r11.png) | [Reference](classic-review/workflows/118-ff.png) | Ctrl-click, middle-click and a fragment link changed ink. Script still sees zero visited matches and the original colors and sizes. Changing href cleared only the changed link in case 119. |
| UX-77 | [Before](classic-review/workflows/120-r10.png) | [After](classic-review/workflows/120-r11.png) | [Reference](classic-review/workflows/120-ff.png) | Three worksheets with the same long prefix show their distinguishing suffixes. The recovery menu wraps the full name. Identical titles still require more context. |
| UX-62 | [Before](classic-review/workflows/121-r10.png) | [After](classic-review/workflows/121-r11.png) | [Reference](classic-review/workflows/121-ff.png) | A completed first save offers Done and Enter without clipped instructions. The Escape explanation remains. |
| UX-74, UX-76 | [Before](classic-review/workflows/123-r10.png) | [After](classic-review/workflows/123-r11.png) | [Reference](classic-review/workflows/123-ff.png) | With a partial word and Alt+W, Clear filters retries in one click. Arrows sit by the count. Keyboard focus shows a shortcut hint. Tested 360, 540, 720, 800, 925 and 1,000 px. Narrow windows use abbreviated toggles. |
| UX-75 | [Before](classic-review/workflows/126-r10.png) | [After](classic-review/workflows/126-r11.png) | [Reference](classic-review/workflows/126-ff.png) | On the live Python documentation site, Find tutorial, Escape, Ctrl+Enter, Ctrl+Tab, Page Down and zoom to 150%. Classic now shows the chapter list. Previously it scrolled back into the introduction. |
| UX-78 | [Before](classic-review/workflows/129-r10.png) | [After](classic-review/workflows/129-r11.png) | [Reference](classic-review/workflows/129-ff.png) | After opening 24 deliveries with Ctrl+Enter, selecting delivery 23 shows whole rows and directions for more items. Case 128 shows opened links. |
| UX-48, UX-75 | [Before](classic-review/workflows/130-r10.png) | [After](classic-review/workflows/130-r11.png) | [Reference](classic-review/workflows/130-ff.png) | Keyboard activation opened a tab with Ctrl preserved. The original marked link stayed focused and visible. |

The first candidate passed a check for selector privacy but left a keyboard-opened
link blue. A screenshot caught it. The revised check expects a script click
to remain untrusted and the Ctrl+Enter click to inherit keyboard trust and
the Ctrl modifier. Firefox and the final release passed. The first candidate
failed that stronger check. The release limits link feedback to activated
HTML anchors with HTTP, HTTPS or file targets in that document. It records
an activation, including cases where a destination could later fail. It does
not color duplicate URLs, consult history or survive a new document.
Zoom favors a visible focused control, then samples near the center. Large
unbroken blocks, nested scrollers, dynamic content and fixed elements deserve
further checks. UX-79 remains open for confirmation placement and clipped
source filenames. Chromeless keeps its own controls.

#### Fifth full 50-site comparison

The full `round11` pass used the first release candidate `491e5ae464aa`
with Firefox 162.0.2. The later `round11-verified` run used the corrected
release `5c89ad9d3f8e` on eight pairs. Preserve both in the viewer. The
50-site pass preceded the keyboard event and tab list fixes. No final
completion run is claimed. See [measurements](classic-review/metrics.tsv),
[focus timings](classic-review/focus-timing.tsv), [all 50 visual judgments](classic-review/observations-round11.tsv)
and [the repeat](classic-review/observations-round11-verified.tsv).

| Run | Driver captures | Focused | Scrolled and returned | Complete load ms (n) | Focus probe ms (n) | RSS MiB (n) |
|---|---:|---:|---:|---:|---:|---:|
| Original Classic | 39 | 34 | 24 | 1264.5 (46) | 11.6 (39) | 458.5 (50) |
| Round 8 Classic | 42 | 42 | 31 | 1295.5 (44) | 14.3 (46) | 479 (47) |
| Round 11 Classic | 44 | 45 | 31 | 1170 (46) | 15.5 (49) | 504.5 (50) |
| Round 11 Firefox | 49 | 47 | 30 | 1270 (49) | 20.8 (49) | 1484 (49) |

The final three columns show medians among available values. On the 39
originally measurable focus pairs, the median rose from 11.6 to 12.2 ms.
On the 42 pairs with in-page focus timings in both R8 and R11 the median
focus call changed from 6.1 to 5.7 ms. Only 22 of 46 comparable loads
were faster than the original. Do not infer a general speed win. These are
shared-machine observations with concurrent work, variable pages and network
conditions. Seven Firefox viewports were corrected after load. RSS sums
processes, including shared pages. A control can accept focus on an unusable
page. The AP visit exceeded the 4096 MiB Firefox process-tree limit. Classic
never completed the focus probe on Reuters. No process crash was detected in
the Classic logs. Six Classic driver captures timed out. All six have
separate desktop images. The next driver action took 1.8–5.1 s on the five
that returned it. Avoid confusing those delays with time spent in focus().

Of 50 pairs, 14 were similar, nine cosmetic, ten variants, eight gated,
five incomplete, three disruptive and one unusable. Gaps remain on Bing
(2, missing cards), GitLab (12, compressed project), IKEA (29, collapsed
grid), Internet Archive (35, empty body) and Al Jazeera (49, missing
photographs). Twitch showed a video frame, Commons showed its lead
photograph, Trello regained the phone image and the Naver portal loaded
cards. The repeat included 2, 7, 9, 11, 12, 29, 43 and 49. Classic focused
eight controls, returned after seven scrolls and captured seven pages
directly. Figma required a separate desktop image. Classic's median load
was 2182.5 ms against 1064.5 in Firefox, and its median driver focus probe
was 33.2 ms against 14.6. The layout problems on 2, 12, 29 and 49 persisted.

#### Verification and remaining work

Two isolated release builds took 8m40s and 7m59s. The unrelated local change
in `components/script/coop.rs` was excluded. The final binary passed 44 shell
unit tests, 134 frontend checks, 17 Find checks, ten recovery checks and the
expanded headed workflow. Of 318 WPT files, 317 met expectations. The only
unexpected result, WEB-17, predates these changes. See [measurement notes](measurement-notes.md#21-december-2026-classic-link-paint-and-zoom).
All 4,460 file and subtest outcomes were unchanged. Rustfmt, Ruff and diff
checks passed. Repository tidy still flags existing EyeDropper documentation,
the WebIDL final newline and dependency policy issues.

WEB-18 tracks link-heavy layout overhead. Three alternating fresh processes
per binary, seven 1,200-link list replacements each, produced 36.2 to
41.1 ms medians on a temporary page. Repeating with the committed fixture
gave 38.8 to 37.4 ms. The direction reversed. Treat this as uncertain.
Measure before optimizing additional style work. P1 work remains on the
project and shopping grids. Preserve adverse results and recheck functional
actions even on visually similar pages.

### Independent review of Round 11 · 1d61447ba5d

Method: dual-agent (A: alex11, jordan11, sam11, riley11, casey11, heavy11, convert11 · B: detector11)

Classic averaged **35.1/40** (246/7), up from 34.7. The minimum rose from 30
to 32. Firefox averaged **33.3/40** (233/7). This is the first consecutive
review without a new P0 or P1 after the Round 10 zoom problem. Both the
36-point average and a second clean review remain outstanding.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 3 3 3 4 4 3 3 | 35 | 34 | Recovered the gate and a focused dispatch note. Two links reverted to blue after reopening the list. |
| Jordan | 3 4 4 3 3 3 3 4 3 2 | 32 | 31 | Corrected a meal search, chose meal B and finished the note. Reopening Find left the old highlight under an empty query. Could not find Help. |
| Sam | 3 4 4 3 4 3 4 4 4 3 | 36 | 32 | Found Zoe, followed the handover link at 200% and returned. Tabbing past Menu gave no focus cue. The sidebar icon had no keyboard hint. |
| Riley | 3 4 4 3 4 3 4 4 4 3 | 36 | 34 | A 99-row lookup, reopen, reload and Back preserved the handoff text. Reopening lost the visited color. Closing offered no visible Undo. |
| Casey | 3 4 4 4 4 3 4 4 3 3 | 36 | 34 | Found the second shipment after an interruption. Find focus and the note survived. A link preview remained after scrolling, and Undo was hard to find. |
| Heavy daily driver | 4 4 4 3 3 3 3 4 4 3 | 35 | 35 | Worked through 24 reports and a two-window schedule. The tab list filtered immediately. The % prefix offered a web search. Reopen moved a neighbor out of view. |
| Firefox convert | 4 4 4 3 4 3 4 4 3 3 | 36 | 33 | Copied the deadline URL, restored the source and resumed the note at its caret. Background close buttons were hidden. Wanted a next step on a Find miss. |

The seven reviewers worked independently in new 1000 × 740 Linux desktops
with temporary profiles. They chose local tasks and inspected both browsers.
The harness assigned initial focus. These workflows do not establish assistive
technology support, restart behavior or all-day reliability. Active tab accents,
draft recovery and legible counts helped. Firefox clipped some Find messages
at this size. The detector saw distinct names on the strip but identical
truncation in tab search at 480 and 640 px. Its one static padding warning
did not correspond to clipped input text on screen. No CDP or overlay.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P2 | UX-80 | Heavy, reproduced | Tab query could become a web search. Use % and a space to search open tabs. A miss should stay local. |
| P2 | UX-81 | Jordan, reproduced | Reopening Find lost the query. Restore the selected term, settings and count on this page. Avoid scrolling on reopen. |
| P2 | UX-82 | Sam, reproduced | No cue from toolbar to page. Label toolbar controls and indicate when the page receives focus. |
| P2 | UX-83 | Casey and Riley | Missing one-click Undo. Show a short-lived button tied to the newest single close. Keep the menu and Ctrl+Shift+T. |
| P2 | UX-84 | Casey, reproduced | Stale link preview after Find. Clear the old destination on Find and when leaving a tab. |
| P2 | UX-48 | Alex and Riley | Reopening lost visited colors. Still open. Preserve visual history without exposing destinations through script or shared storage. |
| P2 | UX-85 | Convert, reproduced | Hidden background close button. Show close buttons when the strip has room. |
| P2 | UX-77 | Detector | Tab search hid distinguishing words. Show the title differences in the tab list as well as the strip. |
| P3 | UX-86 | Jordan | Hard to discover shortcuts. Make the command list searchable by chord. A full Help guide remains open. |
| P3 | UX-87 | Heavy | Neighbor slid out of view. Investigate strip scroll anchoring when reopening near the end of a long list. |
| P3 | UX-74 | Convert | No next step after a plain Find miss. Clear filters is available for restricted searches. Test short recovery advice for ordinary misses. |

### Round 12 · Returning to work

Use **Review** for the seven independent assessments and their scores.
In **Browser workflows**, press **F** to switch the left image between
the previous Classic and Firefox. The right side keeps the current task.
The viewer has 145 comparisons.

| ID | Previous | Round 12 | Firefox | What to check |
|---|---|---|---|---|
| UX-81 | [Before](classic-review/workflows/133-r11.png) | [After](classic-review/workflows/133-r12.png) | [Reference](classic-review/workflows/133-ff.png) | Search for expr, advance to row 24, press Escape and reopen Find. The selected term and 2 of 3 count return without moving the page. |
| UX-80 | [Before](classic-review/workflows/134-r11.png) | [After](classic-review/workflows/134-r12.png) | [Reference](classic-review/workflows/134-ff.png) | Ctrl+L and `% delivery 02` offer a tab switch. Enter selects the delivery sheet. In Firefox use Down then Enter. Enter alone left the Firefox list open in the initial run. |
| UX-83 | [Before](classic-review/workflows/136-r11.png) | [After](classic-review/workflows/136-r12.png) | [Reference](classic-review/workflows/136-ff.png) | Ctrl+W offers Undo close immediately. Click it to undo this close. Ctrl+Shift+T also works. |
| UX-82 | [Before](classic-review/workflows/142-r11.png) | [After](classic-review/workflows/142-r12.png) | [Reference](classic-review/workflows/142-ff.png) | Tab out of the toolbar at 200%. A brief page focus message precedes the first link. The sidebar has a keyboard tooltip. Firefox has a different focus order. |
| UX-77 | [Before](classic-review/workflows/143-r11.png) | [After](classic-review/workflows/143-r12.png) | [Reference](classic-review/workflows/143-ff.png) | Find Dockside and Westfield in two nearly identical January schedule names. |
| UX-48 | [Before](classic-review/workflows/138-r11.png) | [After](classic-review/workflows/138-r12.png) | [Reference](classic-review/workflows/138-ff.png) | Still open. The colors on both links reset after closing and restoring the original list. |

UX-84 clears a stale link preview when Find changes the reading position.
A stationary pointer does not necessarily refresh to the new destination.
UX-85 keeps close buttons visible on wide background tabs. UX-86 names
the commands and shortcuts list and makes it searchable by key. A dedicated
help guide, an ordinary Find miss suggestion and strip anchoring on reopen
remain open. The Find count is a snapshot. Enter checks the live page.
Navigating, loading or closing the tab drops the snapshot.

#### WEB-10 and WEB-19 · Scope of a style update

A subject like `.card:has(.badge)` can change when the badge is removed.
Only that card and its descendants need a fresh style in the simple case.
Retain broader invalidation for preceding siblings, non-subject anchors,
filtered sibling positions and shadow trees. Avoid repeatedly writing
selector bits that are already present. Moving an element still records
its flags on the new parent.

The first release exposed a regression. Changing an inherited language
left red descendants in two sections of the language reftest. The old
release restyled those sections only because a third section happened to
gain a child. Removing that unrelated append made both versions fail.
A new local check on the old release got zero padding instead of 23 px.
Record the descendant restyle when the language changes, including
`xml:lang`. Keep this regression in the local WPT.

The [local trials](classic-review/selector-scope.tsv) use three alternating
fresh sessions per binary. The first candidate reduced the median of the
three 2,000-row list medians from 12.79 to 6.86 ms. The sibling control
changed from 7.00 to 6.94 ms. These shared-machine samples include forced
layout. They do not measure time to load a website.

#### WEB-13 · Empty cards can be late photos

The separate `round12-probe` and `round12-after` trials enabled `:has()`
on sites 2, 7, 9, 11, 12, 29, 31, 33, 43 and 49. They compare the
Round 11 release with the first Round 12 candidate. Both focused nine
controls, returned after six scrolls, and observed seven complete loads.
Direct captures went from eight to nine. Driver focus median fell from
55.7 to 42.3 ms but only four of nine comparable sites improved. In-page
focus rose from 5.5 to 6.7 ms and the median process tree went from 561 to
559 MiB. Only one of seven complete loads was faster. Shared-machine work,
server variance and different media frames limit attribution. IKEA timed
out on focus in both. Keep the preference experimental.

A second diagnostic omitted the driver screenshot. It counted images
with a positive natural width and a bounding rectangle intersecting the
viewport. On IKEA, both browsers had 12 of 12. The lead rectangle was
586 × 684 at (48, 250) with a 640 px source in each. Classic reached
the initial inspection at 13,174 ms against 2,412 in Firefox. Classic
took 2,697 ms for the later driver interaction, including 221 ms inside
focus. A separate window at 3, 8, 15, 25 and 40 seconds showed a blank
page, empty cards, partial photographs, then a filled gallery in both
last frames. Choose **Compare loading** for site 29. These additional
frames do not replace the original timeout or eight-second capture.

On Al Jazeera the inspection found only two image rectangles in view in
Classic against eight in Firefox. The side photos were still absent at
40 seconds. The video showed MEDIA_ERR_DECODE in that visit. Bing had
zero in-view images despite 27 with a natural width, against 11 in view
in Firefox. Investigate placement and visibility before attributing these
gaps to image decoding. GitLab's visible image counts were nine each,
but the sidebar information still displaced the file list.

#### Verification and remaining work

On `origin/improvement/classic-daily-driver` the engine change is
`50ba0dfcffd`, regression coverage and corrected expectation `410ee435184`,
Classic `6532c3dce1b` and the viewer and evidence `dcda4be57b0`.
The first isolated release took 8m50s, the shell refresh 31s and the
language correction 8m42s. The unrelated local edit in
`components/script/coop.rs` was excluded. The resulting executable
(`da10687821a7`) passed 44 shell unit tests, 150 interface checks, 17 Find
checks, ten recovery checks and the real desktop regression workflow.
All 15 new comparison steps use this last release. The 2,000-row list
repeat went from 12.25 to 6.75 ms, with both sibling controls at 6.72 ms.
The [expanded WPT run](measurement-notes.md#21-december-2026-language-and-relational-selectors)
had two new passes in 4,552 matching outcomes. The earlier CSS zoom
failure remains. Formatting, Ruff and diff checks passed. Tidy still
reports EyeDropper documentation and WebIDL formatting and dependency
policy issues in Cargo.lock and deny.toml.

The default release repeated the same ten websites as the experiments.
All ten focused and seven scrolled and returned, matching the last full
Round 11 run on those sites. Direct screenshots rose from eight to nine.
Figma used the separate desktop capture. Its driver focus probe took
4,036 ms, with 6.1 ms in the actual focus call. On the ten pairs, the
median driver response worsened from 60.2 to 100.8 ms even as in-page
probe time fell from 14.6 to 9.1 ms. Eight complete load pairs rose from
1,950.5 to 1,969.5 ms. The ten-site RSS median decreased from 560.5 to
557.5 MiB. Firefox's corresponding measurements were 22.3 ms, 9.5 ms,
1,503.5 ms (ten loads) and 1,503 MiB. See the [measurement ledger](classic-review/metrics.tsv)
and [separate clocks](classic-review/focus-timing.tsv). Shared-machine
conditions included other tests. GitLab's project strip and IKEA's collapsed
grid remain P1 problems. Focus on IKEA still used 227 ms inside the page.
This targeted run leaves the most recent full cohort at Round 11.

### Independent review of Round 12 · a404d573dad

Method: dual-agent (A: alex12, jordan12, sam12, riley12, casey12, heavy12, convert12 · B: detector12)

Classic averaged **33.0/40** (231/7), down from 35.1. The minimum fell to
28. Firefox averaged **33.4/40** (234/7). One critical and one high issue
reset the clean review count to zero. The participants chose different tasks
from earlier rounds. In particular this round included a direct AT-SPI probe.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 3 3 3 3 4 4 3 | 35 | 34 | Compared deployment plans, recovered a tab and pasted its address back into the draft. Ctrl-click switched tabs instead of selecting a group. F3 worked across tabs but was hard to discover. |
| Jordan | 3 4 3 3 3 3 3 3 3 4 | 32 | 32 | Saved the commute as bus, recovered from a typo and reopened it. Ctrl+D failed from bookmark search twice. Removing it required recreating the bookmark. |
| Sam | 2 4 4 2 3 3 2 3 3 2 | 28 | 32 | Found Staff lockers at 200% and recorded key tag 25 by keyboard. The enabled Linux accessibility registry found no Classic application. Address and page both appeared focused after F6. |
| Riley | 3 4 4 3 3 3 4 3 4 3 | 34 | 34 | Recovered a broken reference and restored the 600 ms decision. A long hover preview lost its fragment. Similar tabs began with a number stripped of its context. |
| Casey | 3 4 4 3 3 3 4 4 4 3 | 35 | 34 | Reopened and saved meet 3 with the caret restored. Visited color disappeared. The adjacent Save button sat 30 px below the input and a click missed. |
| Heavy daily driver | 2 4 3 3 2 4 3 4 3 4 | 32 | 33 | Managed 27 tabs across two windows. The right issue opened behind the current window. Undo displaced New tab under a stationary pointer. |
| Firefox convert | 4 4 3 3 3 4 4 3 4 3 | 35 | 35 | Found the Oregon shipping price and resumed the order. Escape kept a new bookmark that Firefox discarded. Three cues competed to explain completion. |

Seven separate 1000 × 740 Linux desktops used temporary profiles, local
fixtures and actual keyboard and pointer input. Reviewers inspected both
browsers independently. They could finish the visual tasks, and praised
the active tab, focused draft recovery and legible Find status. Firefox
clipped some status text. Heavy needed to raise a window manually. The
isolated XWayland display lacked a window manager. Sam used an isolated
accessibility registry and focus listener. No spoken output was tested.
The detector checked Whole words, Match case, wrap, a miss and clearing
filters. Its single static cramped-padding flag on #urlbar at line 646 did
not show clipping at this width. No CDP or overlay was available.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P0 | UX-88 | Sam, reproduced | Missing Linux accessibility tree. Register Classic when AT-SPI is enabled. Expose the toolbar, active document and actual focus changes. |
| P1 | UX-89 | Heavy, two runs including only three tabs | Tab search left a different window in front. Raise the selected tab’s window on an explicit switch. If the desktop denies activation, explain where to look. |
| P2 | UX-83 | Heavy and Casey | Undo displaced New tab. Keep the plus at its edge when the strip overflows. The named undo tooltip already exists. |
| P2 | UX-90 | Jordan twice | Ctrl+D ignored in bookmark search. Honor the advertised shortcut while the toolbar or sidebar has focus. |
| P2 | UX-82 | Sam | Stale page focus feedback. Clear the page hint on F6. Investigate retained CSS focus outlines independently. |
| P2 | UX-48 | Casey and previous rounds | Reopen lost visited color. Preserve the visual mark without exposing destinations to pages, other tabs or disk. |
| P2 | WEB-20 | Casey | Misaligned inline controls. Reduce to a form-control baseline test. Check vertical alignment with matching heights. |
| P2 | UX-34 | Convert and Jordan | Esc kept a new bookmark. State explicitly that Escape keeps it, remove repeated completion instructions and clarify the saved destination. |
| P2 | UX-91 | Jordan | No undo after removal. Allow recovering a deleted bookmark with its original title and position. |
| P2 | UX-92 | Alex | Ctrl-click could not select several tabs. Design selection, batch close and undo together. Test shift ranges and groups. |
| P2 | UX-81 | Alex | Find repeat shortcut hidden. Hint F3 on a new tab when the last search is available. |
| P2 | UX-93 | Riley | Long destinations clipped. Retain origin and fragment in hover previews. Indicate overflow in the resting address. |
| P2 | UX-77 | Riley | A leading number lost its label. Keep a distinguishing phrase such as Draft 2 together in compact titles. |
| P3 | UX-86 | Riley | Reload shortcut missing. Teach Ctrl+R for the current tab without suggesting that it reloads a background tab. |
| P3 | UX-56 | Detector | Old Find highlight. Check when the highlight should clear after Escape. |

### Round 13 · Using the browser with assistive technology

Open the [Linux focus comparison](classic-review/index.html#ux/146) in the
local viewer. Each panel includes the controls that the Linux listener
actually identified. Use Right to follow the task and F to check Firefox.
There are now 160 workflow comparisons. The [site results](classic-review/index.html#sites/round13/visual)
show this round’s ten sites. A full run remains the default for the results button.

| ID | Before | Round 13 | Firefox | Outcome |
|---|---|---|---|---|
| UX-88 | [Find](classic-review/workflows/146-r12.png) | [Find](classic-review/workflows/146-r13.png) | [Find](classic-review/workflows/146-ff.png) | Find in this page, Staff lockers, Key tag, Record and the address field generated named focus events in Classic. The previous release produced none. |
| UX-82 | [F6](classic-review/workflows/151-r12.png) | [F6](classic-review/workflows/151-r13.png) | [F6](classic-review/workflows/151-ff.png) | Focus reaches the address bar and the previous page hint clears. A page can retain its outline. |
| UX-89 | [Enter](classic-review/workflows/153-r12.png) | [Enter](classic-review/workflows/153-r13.png) | [Enter](classic-review/workflows/153-ff.png) | Search for notes from a second window. This time the original dispatch window returned to the front and received keyboard focus. |
| UX-83 | [Click](classic-review/workflows/156-r12.png) | [Click](classic-review/workflows/156-r13.png) | [Click](classic-review/workflows/156-ff.png) | Close one of 14 tabs and click at the old plus position. New tab stays under the pointer. |
| UX-90 | [Save](classic-review/workflows/159-r12.png) | [Save](classic-review/workflows/159-r13.png) | [Save](classic-review/workflows/159-ff.png) | Ctrl+D works while filtering bookmarks. Enter saves the name. Escape explains that the new bookmark remains. Firefox discards it. |
| WEB-20 | [Cards](classic-review/workflows/160-r12.png) | [Cards](classic-review/workflows/160-r13.png) | [Cards](classic-review/workflows/160-ff.png) | Five image frames keep their height. The button beside the text input still sits too low. |

**What the Linux test proves.** On a private accessibility bus the old build
had no registered browser focus stream. On the new build the listener called
the Record action directly and verified the resulting window title, Recorded 25.
With Firefox the same call returned true twice without the title changing.
The original keyboard path worked in both browsers. A separate 200% repeat
reported the named controls through Back and the updated Noted button.
The Classic task also passed with four additional tabs, twelve switches
and four closes. Early attempts lost the toolbar on the first page switch.
The final adapter detaches background documents and waits for a complete
replacement tree before accepting incremental changes.

The Linux test still produces occasional cache signature warnings and
lookups of objects already removed during navigation. It covers a subset
of labels and one action. Orca was unavailable. Spoken feedback, keyboard
editing through assistive software, external label references and virtual
cursor reading need more work. UX-88 needs independent confirmation.
UX-89 was verified under unmanaged XWayland. The explicit switch respects
managed desktop focus policy. Classic gives a hint if the original window
retains focus. Native Wayland activation needs a separate check.

#### Live layout and responsiveness

[Al Jazeera, before and after](classic-review/index.html#web/49/round12-armature/round13-armature)
shows the missing pictures. The browser had decoded the originals at 1280 px.
A frame in a column flex container had a resolved width, a 3:2 ratio and an
absolutely positioned child. It contributed zero height. Transferring the
ratio for intrinsic contributions changed one measured frame from 267 × 0
to 267 × 178. The automatic minimum still uses its own content measurement.
Bing thumbnails still begin at y=1132 versus 610 in Firefox. GitLab remains
narrow and IKEA's grid collapses. Figma timed out on direct capture and needed
a separate desktop image. Keep these failures in the comparison.

| Median or count | Round 12 | Round 13 | Firefox this round |
|---|---:|---:|---:|
| Direct screenshots | 9/10 | 9/10 | 10/10 |
| Focus, scroll, return | 10, 7, 10 | 10, 7, 10 | 10, 7, 7 |
| Load, available samples | 1,970 ms (8) | 2,252 ms (10) | 1,212 ms (10) |
| Driver response | 100.8 ms | 77.1 ms | 32.6 ms |
| In-page probe | 9.1 ms | 11.7 ms | 9.5 ms |
| Focus call | 7.5 ms | 8.7 ms | 7.0 ms |
| Peak sampled RSS | 557.5 MiB | 543.0 MiB | 1,531 MiB |

Matching the eight available Classic loads gives 1,970 → 1,410 ms.
Only four of ten driver round trips got faster. Figma took 4,032 ms.
Eight page probes and seven focus calls failed to improve. This single
live pass overlapped local checks and cannot establish a general speedup.

#### Release verification

Branch `improvement/classic-daily-driver`. Layout `b66b408ce8f`,
expectations `ad882d718b1`, test setup `1dea90eb211`, shell and semantics
`056f5eeeecb`, comparison tools and captures `0eaf2a74a81`.
`./mach build --release` succeeded, SHA-256 prefix `108ec2091eb0`.
The desktop checks passed along with 153 workflow assertions, 17 Find checks,
10 recovery checks, 44 shell and 3 Servo unit tests. The first integration
run stalled when rustls could not choose between providers. Initializing
the same provider as the shell in the test harness let all 34 accessibility
tests pass in separate processes. Python lint, formatting and whitespace
checks passed. Repository tidy still flags the EyeDropper source and IDL,
FFmpeg licenses, duplicate dependencies and advisories.

The [targeted WPT results](measurement-notes.md#22-december-2026-flex-ratios-and-accessibility)
include 98 new accessibility subtest passes, three new public layout passes,
four new local assertions passing and unchanged outcomes across 363 regression
files. The zoom reference mismatch and the heading mutation failure remain.
No whole-suite estimate was recalculated.

### Independent review of Round 13 · 3591032286e

Method: dual-agent (A: alex13, jordan13, sam13, riley13, casey13, heavy13, convert13 · B: detector13)

The mean fell from 33.0 to **32.0/40** (224/7), with a minimum of 25.
Firefox averaged **34.4/40** (241/7). The clean count stays at zero.
The Linux desktop now receives focus events, but a nonvisual user could
not read the phone numbers. Text entry, result visibility, bookmark saving
and narrow Find controls also blocked or misdirected actions.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 2 4 4 3 3 3 3 3 3 3 | 31 | 34 | Drafted prod 7 test 1. Find advanced to the second retry offscreen in both logs. Escape and three PageDown presses were needed per log. Separate block rows worked. |
| Jordan | 3 4 3 3 2 3 4 3 3 3 | 31 | 33 | Saved office, corrected a search and finished west oak. View bookmarks and clicking outside lost the new name. An old filter hid a renamed bookmark. |
| Sam | 2 4 3 2 2 2 3 3 2 2 | 25 | 33 | At 200% followed the duty-list link and returned. AT-SPI could not read either extension. A failed search and typing digits provided no spoken-software events. Recovered by sight and Shift+Tab. |
| Riley | 4 3 4 3 3 3 3 3 4 3 | 33 | 35 | Recovered a broken report and copied the count. After Forward and Back the note survived but typing was lost. The Find field clipped the start of the query. Québec appeared percent-encoded. |
| Casey | 3 4 3 3 3 4 4 4 3 4 | 35 | 36 | Looked up Amy’s shift, reopened a draft and previewed it. The text survived, but Cover confirmed was unchecked through both undo routes. Firefox kept both. |
| Heavy daily driver | 2 4 4 3 3 3 3 3 4 4 | 33 | 35 | Managed 24 runbooks and a draft across two windows. Recovered notes and switched windows successfully. Filtering for roll twice left the first two matches hidden. Shift-click could not select a range. |
| Firefox convert | 4 4 4 4 3 3 4 4 3 3 | 36 | 35 | Copied a source address into the handover, reopened it and kept the full draft. The two Service desk tabs had identical hover titles. The open tabs list showed distinct file paths. |

All seven used temporary profiles, 1000 × 740 local pages, desktop clicks,
keyboard input and screenshots in both releases. Roles and tasks were
chosen separately. This round does not establish network behavior or
persistence after restart. Sam checked actual AT-SPI objects and events
without a speech engine. Heavy explicitly focused the new window before
the return search. The compact frame, visible selection, Undo close,
error recovery and legible Find counts were common strengths.

The detector reported cramped padding at #urlbar line 648, but the controls
had visible clearance. A separate live pointer test confirmed collisions
in the narrow Find row. Clicking (574, 61) at 641 px or (684, 61) at 741 px
opened Sidebar. The same timetable worked at 1000 px. Static detection used
a temporary copy. CDP, console overlays and a live server were unavailable.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P0 | UX-94 | Sam, independent paragraph probe | Text missing from Linux assistive reading. Expose ordinary text through AT-SPI and check the actual contents of a paragraph, including non-ASCII characters. |
| P1 | UX-95 | Sam | Silent editing and Find status. Deliver text-change and match-status events. Cover the first edit, a typo, a recovery and a protected password. |
| P1 | UX-96 | Alex on three pages | Find counted a result offscreen. Measure and reveal the selected glyphs inside a long block. Check preformatted logs and explicit line breaks. |
| P1 | UX-97 | Heavy twice | Selected tab search result out of view. Reset stale scroll on filtering and reveal the chosen row even when its index stays unchanged. |
| P1 | UX-98 | Jordan twice | Renaming lost work on dismissal. Commit a changed name on View bookmarks or outside click and make the cancellation path clear. |
| P1 | UX-104 | Detector, pointer at 641 and 741 px | Find controls activated Sidebar. Reserve enough room for Whole words and Clear filters before the toolbar runs out of space. |
| P2 | UX-99 | Casey twice | Undo silently lost a checked control. Restore eligible checkbox states with the same document and identity guards as drafts. |
| P2 | UX-100 | Riley and Sam | History lost draft focus. Return focus and caret when the user returns to a draft, and respect a subsequent move to the top. |
| P2 | UX-81 | Alex and Riley | Find query and hint clipped. Give the text more room. Keep the count legible and secondary controls discoverable. |
| P2 | UX-101 | Jordan | Old bookmark filter hid renamed item. Clear a stale filter on fresh entry and simplify the save action. |
| P2 | UX-92 | Heavy and earlier reviews | Range selection unavailable. Select several tabs and offer actions scoped to the selection. |
| P2 | UX-102 | Heavy | Identical weights in tab results. Emphasize the query within each matching title or address. |
| P2 | UX-103 | Riley | Escaped filename hard to scan. Keep the actual navigation URL and show readable filename characters where safe. |
| P2 | UX-77 | Convert | Hover titles indistinguishable. Include a distinguishing path when the full titles collide. |

### Round 14 · Finding and reading the right line

The previous review gave the highest priority to three tasks. Read a plain
paragraph without sight, see the result that Find counts, and recover work
when closing a bookmark editor or a tab. The graphical report opens with
[Find in a log](classic-review/index.html#ux/161). Press **F** to put
Firefox on the left and the right arrow to step through the workflow.

| Task | Round 13 | Round 14 | Firefox | Result |
|---|---|---|---|---|
| Find the second retry | [Before](classic-review/workflows/161-r13.png) | [After](classic-review/workflows/161-r14.png) | [Firefox](classic-review/workflows/161-ff.png) | Enter moves from row 17 to 55 in both a single preformatted block and a log with explicit line breaks. Shift+Enter returns to 17. |
| Read Monday's number | [Before](classic-review/workflows/168-r13.png) | [After](classic-review/workflows/168-r14.png) | [Firefox](classic-review/workflows/168-ff.png) | Linux AT-SPI Text returned “Monday • 2345” and “Tuesday • 3489” at 200% zoom. The earlier tree had neither. |
| Search 25 tabs | [Before](classic-review/workflows/170-r13.png) | [After](classic-review/workflows/170-r14.png) | [Firefox](classic-review/workflows/170-ff.png) | Filtering from the last tab reveals the selected first result. Down, Up, Enter opens Rollout 1. |
| Rename a bookmark | [Before](classic-review/workflows/174-r13.png) | [After](classic-review/workflows/174-r14.png) | [Firefox](classic-review/workflows/174-ff.png) | Ctrl+D, type office, click the page and open bookmarks. The new name survives. Escape cancels the rename. |
| Restore a handoff | [Before](classic-review/workflows/176-r13.png) | [After](classic-review/workflows/176-r14.png) | [Firefox](classic-review/workflows/176-ff.png) | Reopening restored the note and Cover confirmed. Preview accepted it without further input. |
| Use adjacent controls | [Before](classic-review/workflows/177-r13.png) | [After](classic-review/workflows/177-r14.png) | [Firefox](classic-review/workflows/177-ff.png) | In the 54 px row the baseline spread fell from 34 px to zero. Firefox differed by 1 px. Its date and time affordances remain absent in Classic. |

#### What changed

* **UX-94 and UX-95**. AccessKit now exposes ordinary text through a label
  with a text run. The first edit of a field with a placeholder emits its
  actual text. A real listener received “No matches” for lockx and “1 of 1”
  after Backspace. The client read the key number from a paragraph, observed
  2 then 5 in the entry, clicked Record through AT-SPI and verified the
  title “Recorded 25”. Firefox exposed the text and edits. Its action left
  the title unchanged in this harness. A seven-character test password
  remained masked and absent from the text and insertion events. AT-SPI
  still logged signature warnings. Speech, reading order through mixed
  markup and virtual cursor movement need independent validation.
* **UX-96, UX-81 and UX-104**. Text ranges map UTF-16 offsets to selected
  glyphs, with justification, scroll offsets and writing direction. Classic
  gives the query more space and keeps the controls together. At 641 px,
  clicking Word checked it. At 741 px, Clear filters reset both switches.
  Visual examples 179 and 180 reuse those coordinates on the older layout.
* **UX-97, UX-102 and UX-77**. The switcher reveals the selection below
  the sticky heading and marks matching text. Duplicate titles get
  additional location context. Multi-selection remains open as UX-92.
* **UX-98, UX-101 and UX-99**. Viewing bookmarks or clicking outside saves
  a changed name. Returning to the list clears the stale filter. Recovery
  stores changed checkboxes in memory and verifies the URL, control identity,
  default, value and form restrictions. It leaves an edited or mixed
  checkbox alone. History focus and caret restoration (UX-100) and
  escaped file names (UX-103) remain open.
* **WEB-20**. Buttons and single-line controls now export their centered
  baselines, including under minimum heights. The first attempt broke
  twelve checks, including color and image controls. Narrowing the logic
  to controls with text baselines and centering the editor even when only
  the minimum is definite recovered all twelve.

#### Website comparison

[Browse all 50 pairs](classic-review/index.html#sites/round14/visual) ·
[Measurements](classic-review/metrics.tsv) · [Focus timing](classic-review/focus-timing.tsv) ·
[Visual notes](classic-review/observations-round14.tsv).
All sites were visited in both browsers with cold profiles at 1280 × 800,
the normal preference set, a 4,096 MiB process tree limit and section-link
checks. The original run predates the revised focus timing and memory
sampler. Live traffic, content variation and overlapping tests affect
timings. These are one-pass observations on a shared host.

| Count or median (available samples) | Original Classic | Round 11 | Round 14 | Firefox 162.0.2 |
|---|---:|---:|---:|---:|
| Driver screenshots | 39 | 44 | 44 | 49 |
| Focused target | 34 | 45 | 44 | 46 |
| Moved down | 24 | 31 | 30 | 35 |
| Returned to start, including short pages | 39 | 49 | 48 | 45 |
| Focused, moved down and returned | 24 | 31 | 30 | 30 |
| Load, ms | 1,264.5 (46) | 1,170 (46) | 1,215 (46) | 1,211 (49) |
| Driver response, ms | 11.6 (39) | 15.5 (49) | 12.5 (48) | 20.9 (49) |
| Page probe, ms | — | 8.0 (45) | 8.1 (44) | 11.0 (46) |
| Focus call, ms | — | 5.8 (45) | 5.3 (44) | 10.0 (46) |
| RSS, MiB | 458.5 (50) | 504.5 (50) | 484 (50) | 1,473 (49) |
| Peak sampled RSS, MiB | — | 570.5 (50) | 561.5 (50) | 1,527 (50) |

Against the original 39 common responses, the median went from 11.6 to
12.3 ms. Twenty got faster. Of 46 common loads, 24 got faster. RSS dropped
on eight sites. Against Round 11, 26 of 48 common driver responses were
faster and 39 of 50 used less RSS at measurement. The improvements in
coverage coexist with several slower responses. There is no general
speedup claim. Both browsers followed section links and restored position
on MDN, IKEA, Best Buy, Commons and Naver. Those five tasks do not establish
complete shopping or account workflows.

Classic had 14 similar views, nine cosmetic differences, 11 content variants,
seven access gates, four incomplete views, three disruptive layouts and two
unusable visits. Firefox reached 4,191 MiB on AP and was stopped. Classic
timed out capturing Reuters, Guardian, Reddit, Amazon, SoundCloud and Figma.
Separate eight-second desktop frames cover those six. Reuters and Amazon
also timed out on focus. The other four timings can include time spent
waiting for a screenshot. No missing observation was counted as fast.

* The Arabic story photos beside Al Jazeera's lead video remain visible.
  Bing's cards, GitLab's collapsed project area and IKEA's gallery are still
  disruptive. Internet Archive lacks the search area. eBay returned an
  error page to Classic. No cause is assigned to the differing server response.
* The **Compare loading** control for sites 22–24 shows independent desktop
  visits at 3, 8, 15, 25 and 40 seconds. The initial feeds were incomplete.
  By 40 seconds Mastodon had a post and Bluesky showed an account prompt.
  Discourse retained the simple topic list. These visits used a different
  desktop color preference and cannot replace the original captures.

#### Release verification

On `origin/improvement/classic-daily-driver`, ranges `4a9bafc6764`,
baselines `854a90fbaf0`, accessibility `ad4b1f0afa0`, shell `9a837f0e83f`,
regression tests `0979740b932` and expectations `432b7c011b2`.
Viewer and measurements `07b05069128`. The release build passed in 1m50s,
SHA-256 prefix `c6324eaaab7d`. The tests ran with a clean copy of
`components/script/coop.rs` mounted over the unrelated working copy.

* 159 workflow assertions, 17 Find checks and 14 recovery checks passed.
  Desktop checks covered reload, Find, link activation, zoom, selector
  privacy, returning to the draft and the Linux text and activation task.
* 44 shell, three Servo and 35 isolated accessibility tests passed. The
  first integration run exposed two stale assertions. The click test now
  checks both the label's text range and its underlying text run. The
  move test checks exact parent and child IDs in document order instead
  of depending on hash iteration order.
* [Targeted WPT results](measurement-notes.md#22-december-2026-text-geometry-and-controls)
  gained 91 control checks and six soft-hyphen cases. A separate SVG
  Element check became intermittent (WEB-22). The 363-file regression
  set matched all 4,552 previous outcomes, including the zoom mismatch.
  The heading mutation failure remains. The initial platform tree now
  sends one additional node in the partial move test, with unchanged DOM
  work. That expectation change contributes no behavioral gain.
* Python lint and formatting, Rust formatting and whitespace checks passed.
  Repository tidy remains blocked by the existing EyeDropper links and
  IDL newline, dependency duplication, licenses and advisory findings.

### Independent review of Round 14 · 1a9a4221e39

Method: dual-agent (A: alex14, jordan14, sam14, riley14, casey14, heavy14, convert14 · B: detector14)

Classic averaged **32.6/40** (228/7), up from 32.0. Firefox
averaged 33.0. Five reviewers reached 32 and the lowest score stayed at 25.
No critical item surfaced in this review. The four high-severity issues keep
the clean streak at **zero**. Logging the number of a claim worked. There was
no accessible way to identify the field that required it. Ordinary blank
drafts recovered well, including field focus. Editing existing text revealed
a different loss.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 3 4 3 4 2 3 4 4 2 3 | 32 | 34 | Wrote release notes, corrected a search and pasted an API address. Undo close lost the added word five in a textarea that began with Max attempts. Firefox kept it. |
| Jordan | 3 3 4 3 3 3 3 3 3 3 | 31 | 31 | Found the taxi cap and pasted it into the expense memo. New View meant a background tab. F3 did nothing in an empty Find field that advertised it, twice. |
| Sam | 2 3 3 3 2 2 3 3 2 2 | 25 | 31 | Saved a $65 claim at 200%. The Find and save announcements worked. The amount entry had no name, failed submission gave no explanation and navigation announced unnamed sections. |
| Riley | 4 3 4 3 4 3 4 3 4 4 | 36 | 35 | Kept a dispatch handover through Undo close, a missing file, Back and reload. The encoded route name was hard to recognize. Find clipped its readable version. |
| Casey | 4 3 4 3 4 3 4 3 4 3 | 35 | 33 | Finished travel notes after looking up Birch. Undo restored the caret. The filter abbreviations needed hover help and the highlight filled a row 62 px high. |
| Heavy daily driver | 3 4 4 4 3 3 4 3 4 3 | 35 | 34 | Restored a contract draft and searched 25 tabs across two windows. Fading and close icons obscured record numbers. Typing hid the tab-search mode cue. |
| Firefox convert | 4 3 4 3 3 3 4 3 4 3 | 34 | 33 | Recorded the second nylon price, bookmarked the source, reopened it and pasted the address. Escape kept a new bookmark that Firefox removed. Two filter labels needed explanation. |

All seven chose their own tasks in independent 1000 × 740 Linux desktop
sessions with temporary profiles and local pages. They inspected screenshots
and compared with Firefox. The accessibility review used real AT-SPI events,
without spoken output. The heavy user explicitly focused windows and checked
discovery across windows. The convert excluded an uncertain rapid-input timing
observation in Firefox. No account or restart coverage. Task difficulty
varies by reviewer and round.

The compact toolbar and blue tab edge made switching clear. The Find count
fit at 1000 px, while Firefox sometimes clipped its message. Filtering the
15 visible rows in tab search helped. The brief “Aa” and “Word” labels
cost two people a hover. The independent static detector reported one
cramped-padding warning at the URL bar. It had visible clearance in the real
session. A second live check reproduced a stale count after a page click.
The detector used an isolated copy and screenshots. CDP and the overlay
were unavailable. No server ran.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P1 | UX-105 | Alex | Lost edits to prefilled textareas. Reopen a tab with an edited default value. Recover additions and deletions only if the underlying form is unchanged. |
| P1 | UX-106 | Sam | Unnamed amount input. Associate a visible external HTML label with the right field and expose its name and relation through AT-SPI. Test changes to the association. |
| P1 | UX-107 | Sam | Silent failed form submission. Explain the first unhandled invalid field visibly and through accessibility. Respect cancelled invalid events. |
| P1 | UX-108 | Sam | Unnamed navigation destination. Expose a titled active document when a navigation or Back completes. |
| P2 | UX-109 | Jordan twice | Advertised F3 action ignored. Repeat the last query when Find is open with an empty field, including after Undo close. |
| P2 | UX-110 | Jordan | New View menu wording. Name the destination a tab in Classic. Omit irrelevant editing commands over plain links. |
| P2 | UX-111 | Sam | Focus clipped after zoom reset. At 160%, return to a form, reset zoom and traverse fields. Bring the focused control fully into view. |
| P2 | UX-103 | Riley again | Encoded filenames. Align the safe display text in hover previews, Find and the location field without changing the navigation URL. |
| P2 | UX-112 | Heavy and Casey | Ambiguous search modes. Keep a visible Tabs label when filtering and expand Find filters at comfortable widths. |
| P2 | UX-77 | Heavy and Riley | Distinguishing title suffixes lost. Keep record numbers visible under hover, show full titles in the wide picker and allow longer hover text. |
| P2 | UX-113 | Riley | Source label clipped. Use an ellipsis for the Find source and show the full filename on hover. |
| P3 | UX-114 | Casey | Row-sized highlight. Check text with 60 px line spacing and constrain the highlight to the text area. |
| P3 | UX-115 | Alex | Undo shortcut hard to learn. Expose Ctrl+Shift+T alongside Undo close where it fits. |
| P2 | UX-116 | Firefox convert | Unclear bookmark cancellation. Make the difference between keeping and removing a new bookmark clear. Separate status text from selectable commands. |
| P2 | UX-117 | Detector twice | Stale Find position. Search cedar, advance to 2 of 5, Escape, click empty space and reopen Find. Restore the selection or reset a stale count. |

### Round 15 · Recovering work and understanding forms

Open [the expense form](classic-review/index.html#ux/181),
[Undo Close](classic-review/index.html#ux/188),
[the link menu](classic-review/index.html#ux/189),
[the selection test](classic-review/index.html#ux/195) or
[the detached document comparison](classic-review/index.html#ux/200).
The [previous review](classic-review/index.html#review/14) has the scores
and links to the relevant workflows. Use the two dropdowns over the images
to compare Classic revisions and Firefox.

#### What changed for the person browsing

* **UX-105 · Existing drafts.** Type “ five” after “Max attempts”, close
  the draft and undo. The [old tab](classic-review/workflows/188-r14.png)
  lost the edit. The [new one](classic-review/workflows/188-r15.png)
  kept the text and insertion point. Restoring a deliberately emptied
  note also works. Recovery compares the original text, current value
  and field identity. Changed defaults and newer work are left alone.
  The original and edited strings share the existing in-memory budget.
  Inputs with prefilled values, opted-out fields, login forms and
  private windows remain excluded.
* **UX-106 · Identify the field.** The amount entry went from an empty
  name to “Amount in dollars” through Linux AT-SPI. The engine resolves
  external and wrapping HTML labels, ordered multiple labels, explicit
  names, reassignment, edits, removals and ID changes. The AccessKit
  tree has the relationship. The installed Linux adapter
  (`accesskit_atspi_common` 0.19.1) exports only ControllerFor in
  `relation_set`. The entry's AT-SPI relation list remained empty.
  Separate relation exposure is still open. The computed name command
  in WebDriver remains unavailable.
* **UX-107 · Explain blocked submissions.** Try a [blank claim](classic-review/workflows/181-r15.png)
  or a [room number in the wrong format](classic-review/workflows/197-r15.png).
  The first unhandled error appears with the field, without taking input
  focus. A custom message stays plain text. A page that handles the
  invalid event can present its own explanation. The first design covered
  the next action at 200% and on a short field at normal size. The revised
  notice uses adjacent space when available. It still has a bounded height,
  and errors from nested frames lack an exact anchor. **UX-118 · P2.**
  In the compact rota form, submitting an empty entry temporarily covers
  the adjacent Record button. Typing clears the notice. Keep that button
  visible throughout correction.
* **UX-108 · Follow a link and return.** The Linux event trace now reads
  Facilities rota, Keys, Facilities rota. An early build announced the
  previous title on Back. Waiting for the new title fixed this in both
  the rota and claim workflows.
* **UX-109 and UX-117 · Find.** Reopen the schedule and press F3 in
  empty Find. [The last query](classic-review/index.html#ux/192) can run
  again. Reopening a prior query checks the page without changing focus,
  moving the selection or scrolling it. A cleared selection has a total
  without a current index. The conference test compares Tuesday's room
  before and after clicking the margin. Desktop Find is still a literal
  text-node search. It does not cover every case of text spanning markup.
* **UX-110, UX-112 and UX-113 · Context and wording.** The link menu
  uses “New Tab” and removes inactive edit commands over ordinary links.
  The enabled actions retain their indices. Tab search keeps a visible
  mode label, Find expands its filters at 970 px and wider, and the
  truncated page identity offers the full name on hover. The Firefox
  screenshots of F3 and Ctrl+Shift+A show what the same keys did. The
  active tab differs after the middle click.
* **UX-111 · Keyboard visibility.** After resetting page zoom and tabbing
  to Save, the full action is visible in the [scrollport](classic-review/index.html#ux/201).
  Oversized controls can still be partially visible.

#### WEB-23 · A page moves after parsing unrelated HTML

The news cards below Bing search were missing from Classic's first
viewport. A temporary profile established a 568 CSS pixel displacement
between the card container and its auto-height parent. Removing the
transition did not fix it. A reduced standards page reproduced the shift
by creating a detached HTML document without a doctype. The visible
document still reported CSS1Compat. The new document had changed the
displayed document’s layout mode through their shared Window.

Only a document with a browsing context can now change layout’s quirks
mode. The detached document retains its own BackCompat mode. The new
test went from a 553 px offset to zero. In the live probe the offset
went from 568 px to zero, matching Firefox. The enclosing box still
started at 480 px in Classic and 526 px in Firefox. The probe used a
fresh profile with temporary style changes and restored the page. The
ordinary benchmark below uses the unmodified site. No domain check or
page-specific style went into the browser.

#### The 50-site repeat

[Open the 16 visible problems](classic-review/index.html#sites/round15/visual) ·
[All observations](classic-review/observations-round15.tsv) ·
[Per-site measurements](classic-review/metrics.tsv)

| Count or median (available samples) | Original Classic | Round 14 | Round 15 | Firefox 162.0.2 |
|---|---:|---:|---:|---:|
| Automated screenshots | 39 | 44 | 44 | 49 |
| Focused target | 34 | 44 | 44 | 45 |
| Moved down | 24 | 30 | 32 | 32 |
| Returned to start, including short pages | 39 | 48 | 49 | 45 |
| Focused, moved down and returned | 24 | 30 | 32 | 28 |
| Load, ms | 1,264.5 (46) | 1,215 (46) | 1,269 (47) | 1,250 (48) |
| Driver response, ms | 11.6 (39) | 12.5 (48) | 13.2 (49) | 20.3 (49) |
| Page probe, ms | — | 8.1 (44) | 8.1 (44) | 10 (45) |
| Focus call, ms | — | 5.3 (44) | 5.7 (44) | 8 (45) |
| RSS, MiB | 458.5 (50) | 484 (50) | 501 (49) | 1,482 (49) |
| Peak sampled RSS, MiB | — | 561.5 (50) | 571 (50) | 1,532 (50) |

On the same 45 sites with load times, the original median was 1,284 ms
and Round 15 took 1,199 ms. Twenty-four were faster. On 39 common driver
responses the median rose from 11.6 to 11.7 ms, with 19 faster. On 49
common RSS measurements it rose from 460 to 501 MiB. Nine were lower.
Against Round 14, 21 of 47 common driver responses were faster and
11 of 49 RSS readings were lower. Large outliers include Figma at
3,289 ms and Reddit at 4,374 ms. The response may include time waiting
for a failed capture. A zero travel distance, gate or successful probe
is insufficient evidence that a site works.

* Both browsers followed section links and restored position on MDN,
  IKEA, Best Buy and Commons. Classic also did so on Naver. The Naver
  screenshots show little beyond an empty search field.
* Firefox reached 4,342 MiB against the 4,096 MiB process limit on AP.
  Classic timed out on AP. Screenshot timeouts also affected Guardian,
  Reddit, Amazon, Figma and Naver. Separate desktop captures at eight
  seconds cover those six Classic visits. They do not change the counts.
* The 50 pairs include 13 similar, 10 cosmetic, 11 variant, six gated,
  six incomplete, two disruptive and two unusable. Bing now shows the
  cards. GitLab's narrow project area and IKEA's missing tiles still
  obstruct use. Classic lacks the archive search and received an error
  on eBay. Mastodon had a spinner where Firefox showed a post. These
  visits include different content, delays and access controls.

#### How quickly does the document change?

[Compare the samples](classic-review/index.html#timing) ·
[Raw measurements](classic-review/tab-switch.tsv) ·
[Reproduction](../../etc/classic/README.md#visible-tab-switch-timing)

Two runs per release each exercised 100 switches after four warm-ups.
The original browser selected the middle-clicked tab during setup. An
initial attempt stopped before collecting samples. The harness now
normalizes the initial selection and waits to see both documents.

| Release | Median, ms | 95th percentile, ms | Slowest, ms |
|---|---|---|---|
| Original | 16.3 / 16.4 | 19.7 / 20.7 | 20.7 / 23.1 |
| Round 14 | 16.7 / 16.7 | 21.3 / 21.7 | 25.9 / 22.7 |
| Round 15 candidate | 17.7 | 25.1 | 28.8 |
| Round 15 | 17.8 / 17.8 | 25.0 / 23.4 | 27.4 / 25.4 |
| Firefox | 32.4 / 36.0 | 41.0 / 42.7 | 44.1 / 50.2 |

All 900 timed switches reached the expected document. The measurement
starts at key injection and ends at the first observed color change in
the document. It uses software rendering with roughly 2 ms polling.
Shared build and network load varied. Classic was slower than its own
baseline here. The smaller numbers than Firefox on this local task
do not establish a general responsiveness advantage.

#### Verification

The release build took 8m27s after resolving two candidate compile
errors. SHA-256 begins `85ec521f7e2e`. A read-only checkout of the
committed `coop.rs` kept the unrelated edit outside the build and commits.
On `origin/improvement/classic-daily-driver` the relevant commits are
`ad1cded281f` (parser), `89f4052c706` (scroll), `c1fc3504600` (labels),
`477da23c191` (validation), `7824bd706c9` (Classic), `90cc682bca5` (tests),
`7453f266268` (expectation) and `c962ea346f7` (comparison tools and data).

* 44 shell, three Servo and 36 isolated accessibility tests passed.
  The browser passed 172 workflow, 20 recovery and 22 Find assertions,
  the X11 smoke test and the AT-SPI reading, editing and click check.
  Both browsers completed the keyboard claim at 200%. Classic announced
  the result after the accessible button action in the rota scenario.
  In two Firefox sessions the adapter accepted the click but the result
  did not appear. No inference about other assistive software follows.
* Both new regression tests failed on Round 14 and passed here.
  All 4,552 outcomes across the 363-file regression selection, 744
  accessibility outcomes, 7,837 quirks outcomes and 1,139 form outcomes
  matched the previous build, including prior failures. DOM Parsing gained
  two passes and lost one crash. The [measurement notes](measurement-notes.md#22-december-2026-documents-and-keyboard-interaction)
  explain a non-reproducible published score and two variable focus checks.
* Rust formatting on the changed files, Ruff and whitespace checks passed.
  Tidy still reports existing EyeDropper, end-of-file, FFmpeg licensing,
  duplicate dependency and advisory issues. The viewer was opened in
  Firefox with the review and site filters, timing controls and keyboard
  navigation through the portable file.


### Independent review of Round 15 · b1f11346756

Method: dual-agent (A: alex15, jordan15, sam15, riley15, casey15, heavy15, convert15 · B: detector15)

Classic averaged **34.1/40** (239/7), up from 32.6. Firefox
averaged 33.1. Six reviewers reached 32 and the lowest score rose
to 30. All finished, including Jordan by manually replacing the line.
Three high-severity problems and a crash in follow-up testing keep the
clean streak at **zero**.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 3 3 3 3 4 4 3 | 35 | 35 | Compared two storage limits, restored the scroll position and pasted the source URL. Ctrl-click and Ctrl+W closed only one of two intended tabs. The menu faded the title. |
| Jordan | 3 4 2 2 3 3 3 4 3 3 | 30 | 33 | Returned from a broken policy link and completed an expense note. Ctrl+Z failed to undo the second paste even without navigation. Firefox removed just the duplicate. |
| Sam | 2 4 4 3 3 3 4 4 3 4 | 34 | 31 | Found workshop room 312 and added it to a calendar at 160% and 200%. Tab after Back found the field. Initial focus events and the output confirmation were missing. |
| Riley | 3 4 4 3 3 3 4 4 4 3 | 35 | 33 | Restored a shift handoff, the insertion point and navigation history. Visited link colors vanished on restore and a failed file load counted as visited. |
| Casey | 4 4 4 4 3 3 4 3 4 3 | 36 | 32 | Resumed Find mid-task, finished the room and lunch note and recovered the caret after an interruption. The faded Undo cue was hard to locate again. |
| Heavy daily driver | 4 4 4 3 2 3 3 3 4 3 | 33 | 33 | Managed 25 tabs and a policy in a second window. Cross-window search found the account. Two clicks at the last close target closed then reopened the same tab. |
| Firefox convert | 3 4 4 3 3 3 4 4 4 4 | 36 | 35 | Recovered the second Quartz mention, URL, note and caret. Enter after a middle-click and return navigated the draft tab away without a visible focus cue. |

Reviewers used isolated 1000 × 740 Linux desktops, fresh profiles, real
key and pointer input and local fixtures. Sam used AT-SPI events without
spoken output. Heavy used harness-assisted window focus. Firefox displayed
the remote match but its capture did not confirm the last switch. Alex
repeated a Firefox path with explicit clicks after an unintended suggestion
opened. No account, restart or long-session conclusions. Scenarios differ.

Several reviewers praised the visible no-match state, the compact toolbar,
the active edge and the recovered caret. The detector found one possible
padding problem on the URL bar. The text was centered with visible clearance
in the inspected states. Four counts progressed from 1/7 through 1/5, 1/2
and 2/2. Clear filters worked. The detector used an isolated static copy and
desktop screenshots. No CDP overlay or runtime console was available.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P0 | UX-119 | Follow-up to Sam | Crash on window focus change. On Linux with AT-SPI active, focus a link after Ctrl+L and F6. Move to another window. The process reported Focused ID #30 is not in the node list and terminated. |
| P1 | UX-120 | Sam and repeat | Silent initial keyboard focus. Tab through two links, an amount and a button at startup. Only URLs were announced. Ctrl+L and F6 restored the missing focus events. |
| P1 | UX-121 | Sam and repeat | Silent submission result. Expose the implicit live status of an HTML output. An explicit status role worked. The plain output was silent in two review runs and on a separate expense form. |
| P1 | UX-122 | Jordan twice | Cannot undo a second paste. Paste twice into the focused note. Support Ctrl+Z and redo with separate paste steps and restore selection. Verify beforeinput cancellation and input events. |
| P2 | UX-123 | Heavy | Closing twice reopens the tab. At 25 tabs, keep the pointer at the rightmost close icon. Move Undo away from the next close target and preserve alignment. |
| P2 | UX-124 | Jordan | Missing editor Undo and Redo. Show Undo and Redo with shortcut hints and availability tied to the field history. |
| P2 | UX-125 | Firefox convert | Unmarked link focus on return. Middle-click a source link, switch tabs and return. Indicate where Enter goes before the next key. |
| P2 | UX-126 | Sam | Menu name runs into shortcut. Separate New tab from Ctrl+T in the accessible command name. |
| P2 | UX-127 | Riley twice | Visited colors lost on restore. Test restoring the two visited local references in the same browsing context and profile. |
| P2 | UX-128 | Riley | Broken file counts as visited. Check that a failed load and Back preserve the unvisited cue. Verify beyond local URLs. |
| P2 | UX-129 | Alex | No additive selection. Ctrl-click two tabs, close the selection and restore both. Add a visible selection state before enabling grouped actions. |
| P2 | UX-115 | Casey and Alex | Reopen command hard to rediscover. Keep a direct menu cue with the shortcut and identifiable title. Casey missed it after a pause. Alex found a truncated title. |
| P2 | UX-77 | Heavy and Riley | Titles and previews. Give the distinctive title more room and reduce path repetition and hover clipping in dense lists. |
| P2 | UX-113 | Detector | Find identity. The source still cuts off mid-word. Check the filename at 1000 px. |
| P3 | UX-130 | Convert and detector | Ambiguous highlight after Find. Distinguish the copyable selection after Escape from a live search result. Reopening after a page click shows a total without a highlight. |
| P3 | UX-131 | Casey | Hover outshines selection. Reduce the hover contrast on inactive tabs without losing the active edge. |
| P3 | UX-132 | Jordan | Copy Link gives no confirmation. Briefly confirm copying without covering content or shifting focus. |

### Round 16 · Getting back to work

[Start with the duplicate paste](classic-review/index.html#ux/202) ·
[Repeated close](classic-review/index.html#ux/210) ·
[Leave a window](classic-review/index.html#ux/213) ·
[Site problems](classic-review/index.html#sites/round16/visual) ·
[Last independent critique](classic-review/index.html#review/15)

The first priority was to keep a work session alive with accessibility
enabled. Next came silent focus, confirmation feedback and destructive
editing mistakes. The same builds also ran a crowded tab strip, an error
form and a site comparison.

#### What changed in the browser

| ID | Reproduction and verification |
|---|---|
| UX-119 | Open the expense form with Linux AT-SPI active. Focus Receipts with Ctrl+L, F6 and Tab, leave the window, return and press Tab. Round 15 terminated after reporting a missing focus ID. Round 16 reached Spending limits on four repeats, as did Firefox in the comparison. |
| UX-120 | Tab to Entrance immediately after startup. The visible focus now has a matching platform event. The initial links, field and button worked without visiting the toolbar first. |
| UX-121 | [Submit an amount](classic-review/index.html#ux/215). Empty input signalled the required field. The corrected form exposed its plain output as a polite status. The platform reported “Key tag accepted” after activation. |
| UX-122 | Paste Birch twice, undo one paste, redo it and cancel the next undo with beforeinput. Retry, cut a backwards selection and restore it. The new desktop check also verified grouping adjacent typing, discarding redo after a new edit and resetting after script changes. Round 15 failed. Classic and Firefox now passed. |
| UX-123 | With 25 tabs, select the last one and click the same close position twice. Rainier → Seashell → Rainier previously left 25 tabs. Classic and Firefox now reach Bloom with 23. In a dense strip, Undo moves to the toolbar. |
| UX-124 | [Right-click the field](classic-review/index.html#ux/206). Undo and Redo reflect the active field's history. Pointer actions and undo in the address field worked on the desktop. |
| UX-115, UX-126, UX-131 | The application menu reserves another line for the last closed title. Shortcut labels have a separator for assistive technology. Inactive hover is quieter. Long titles can still truncate. Check these changes in another independent review. |

The host accessibility adapter can receive a local document node ID while
looking up the root window tree. It may point to an unrelated object or
a missing one. Keep the document focus intact, briefly move the root to
its own window node during activation and reconnect its existing frame.
The test records AT-SPI events. It cannot establish what a specific
screen reader speaks. Firefox accepted the test's accessibility action
without completing that submission. A separate keyboard submission did
work and produced a text change.

Undo saves changed spans and selection direction in the live editor, up
to 100 edits and 1 MiB of text. A single edit larger than the budget
clears history. Passwords are excluded. Script replacements, type changes
and composition can reset it. Closing a tab can recover the draft but
loses the edit history. Rich text still needs separate work.

#### Website comparison

[Review every pair](classic-review/index.html#sites/round16) ·
[Visual observations](classic-review/observations-round16.tsv) ·
[Measurements](classic-review/metrics.tsv) ·
[Page and focus times](classic-review/focus-timing.tsv)

| Count or median (available samples) | Original Classic | Round 15 | Round 16 | Firefox 162.0.2 |
|---|---:|---:|---:|---:|
| Automated screenshots | 39 | 44 | 44 | 49 |
| Focused target | 34 | 44 | 44 | 45 |
| Moved down | 24 | 32 | 32 | 34 |
| Returned, including short pages | 39 | 49 | 49 | 45 |
| Focused, moved down and returned | 24 | 32 | 32 | 29 |
| Load, ms | 1,264.5 (46) | 1,269 (47) | 1,278 (47) | 1,122 (49) |
| Driver response, ms | 11.6 (39) | 13.2 (49) | 15.1 (49) | 18.3 (49) |
| Page probe, ms | — | 8.1 (44) | 8.8 (44) | 8 (45) |
| Focus call, ms | — | 5.7 (44) | 5.5 (44) | 7 (45) |
| RSS, MiB | 458.5 (50) | 501 (49) | 500 (49) | 1,487 (49) |
| Peak sampled RSS, MiB | — | 571 (50) | 565 (50) | 1,535.5 (50) |

Against the original on the same 45 measured loads the median fell from
1,284 to 1,210 ms, with 31 faster. On 39 shared driver responses it rose
from 11.6 to 12.3 ms, with 19 faster. On 49 shared RSS samples it rose
from 460 to 500 MiB, with six lower. Compared with Round 15, 32 of 47
loads, 24 of 49 responses and 35 of 49 RSS readings improved. A probe
can wait behind a failed capture. Reddit took 5,531 ms to respond.
Network, server and machine load varied. These are observations from
shared runs. The overall responsiveness goal remains open.

Inspecting the 50 pairs gave 13 similar, 11 cosmetic, ten differing
versions, three disrupted layouts, six incomplete pages, five gates and
two unusable pages. Firefox exceeded the 4 GiB process-tree limit on AP.
Both received errors at eBay. Classic missed six automatic screenshots.
The separate desktop frames for Guardian, AP, Reddit, Amazon, Figma
and Naver did not count as capture successes. Discourse served a plain
topic list to Classic. The IKEA gallery, GitLab project columns,
Vimeo header, missing Archive search and unfinished social feeds
still need work. Focus or scroll success alone says little about
completing a real task on these pages.

#### WEB-24 · Should the existing :has implementation be switched on?

[See the experimental run](classic-review/index.html#sites/round15-has/visual) ·
[All 50 judgments](classic-review/observations-round15-has.tsv)

Before testing the new revision, repeat all 50 sites with the Round 15
executable, changing only the Classic selector preference in the harness
(`--has-selector`). The live content still varies. The IKEA gallery
returned. The Vimeo headline fit. The GitLab overlay disappeared but the
project information remained stacked above the files. The GitLab load
was 7,916 ms. No load time was available for IKEA. Several Bing thumbnails
were black. Four follow-ups on npm, alternating default, enabled, enabled,
default, yielded a styled page, a giant unstyled logo, a challenge and
the same unstyled logo. This failure is reproducible in both modes.

| Classic | Default | Experimental |
|---|---:|---:|
| Screenshots | 44 | 43 |
| Focus, down, return together | 32 | 32 |
| Returns, including short pages | 49 | 48 |
| Matched load, ms (46) | 1,234 | 1,144.5 |
| Matched driver response, ms (48) | 13.6 | 16.6 |
| Matched RSS, MiB (49) | 501 | 500 |

Of the common samples, 27 loads and 19 driver responses were faster.
Keep the setting experimental. Follow up on invalidation and layout cost
using local reproductions. On two fresh IKEA traces, focusing the target
took 80.6 and 91.9 ms. Avoiding scroll reduced the focus call below
1 ms but the full script still took 85–94 ms. Moving that work to a
later geometry read does not speed up the interaction.

#### Responsiveness and open work

[Compare tab timing](classic-review/index.html#timing). Avoid measuring
hidden overlays or refitting an unchanged uncrowded strip when switching
tabs. Both sets of 100 Ctrl+Tab switches reached the expected page.
Medians of 15.9 and 15.6 ms were lower than 17.8 and 17.8 in Round 15
and 16.3 and 16.4 originally. The 95th percentiles were 24.1 and 24.8 ms,
against 25.0 and 23.4 last round and 19.7 and 20.7 originally. The slower
tail still matters. This test runs on two local documents with software
rendering. Compilation and website visits overlapped the timing runs.

**WEB-25 · Default column width.** [Compare two default inputs](classic-review/index.html#ux/216).
The input was 140 × 19 in Classic and 202 × 22 in Firefox. A follow-up
with 16 px monospace and 20 digits gave a content width of 168 px versus
200 px. Classic clipped the end of the number. The engine substitutes
half an em for the average advance, even for a fixed-width font.
Check sizes, font changes and the textarea path together.

Still open from the prior review are keyboard focus after following a link
in the background (UX-125), visited states on restoration and failed
loads (UX-127/128), additive selection (UX-129), dense titles and long
Find sources (UX-77/113), selection after closing Find (UX-130) and Copy
Link feedback (UX-132).

#### Release verification

The release build took 9m04s. The binary SHA-256 starts with
`02f2abca34f3`. As before, the build read the committed version of
`coop.rs` through a read-only mount and left the local edit untouched.
All 44 shell, three Servo library, 37 accessibility and four context menu
tests passed. The desktop and shell checks covered 174 workflow assertions,
22 Find checks, 20 recovery checks, X11 navigation, editing, repeated
close, platform focus, submission and recovery. The graphical viewer
was opened in Firefox at the review table, the portable undo comparison,
the site filter and both tab timing settings.

See the [WPT measurements](measurement-notes.md#22-december-2026-editing-and-live-feedback).
The existing zoom scroll and copy-paste reference mismatches remain.
Formatting and Python lint passed. Repository tidy remains red on the
unrelated EyeDropper spec comments and final newline, FFmpeg dependency
licensing, duplicate dependencies and advisory checks.

On `origin/improvement/classic-daily-driver`, the implementation and evidence
commits are `d3ad173ddfc` (live regions), `0819f3afa66` (history),
`225c8355240` (host focus), `32eda7ab4c1` (Classic), `8106ee3d420` (tests),
`c7e76e35ba5` (expectation) and `ac681d97363` (comparison tools and data).

### Independent review of Round 16 · e40c56f0ed0

Method: dual-agent (A: alex16, jordan16, sam16, riley16, casey16, heavy16, convert16 · B: detector16)

The verified feature tip was `e40c56f0ed07837138f283ddb9df3a3e15a2dbd7`.
Classic averaged **33.7/40** (236/7), down from 34.1.
Firefox averaged 33.4. All seven reached 32, up from six. The
minimum rose from 30 to 32. Two P1 findings leave the clean streak
at **zero**. Tasks varied between reviews.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 3 3 3 3 4 3 4 | 35 | 34 | Compared release notes and finished the cache handoff. The draft kept its caret. Shift-click then Ctrl+W closed only one tab. |
| Jordan | 3 4 3 3 3 3 3 3 4 3 | 32 | 32 | Completed a claim and corrected a misspelled policy bookmark. Reopening search overlaid old text and a placeholder. Back lost the mileage caret. |
| Sam | 3 4 4 3 3 2 3 4 3 3 | 32 | 34 | Kept the note and 200% zoom while finding a lift location. Find announced counts. Walking the browser tree reached only Search open tabs. |
| Riley | 3 4 3 3 2 3 4 4 3 3 | 32 | 31 | Recovered the dispatch handoff and found the right log. Closing on an error then reopening and going Back lost the earlier draft in both browsers. |
| Casey | 3 4 4 3 4 3 4 4 4 3 | 36 | 34 | Recovered the dispatch reminder in two clicks after an interruption and resumed typing. The menu separated a live match from the query. |
| Heavy daily driver | 4 4 4 3 4 3 3 3 4 4 | 36 | 34 | Navigated 25 tabs, duplicated a ticket in another window and finished the checklist. Missing Pin Tab and chopped letters made it harder to identify. |
| Firefox convert | 3 4 3 3 4 3 4 3 3 3 | 33 | 35 | Restored the notes, caret and schedule position. Reopening lost 110% zoom twice and reset the visited link color. |

Each reviewer used a fresh Linux profile and their own local task at
1000 × 740. Both browsers completed the main workflows. Classic's active
edge, complete no-match text, restored caret and obvious Undo helped.
Casey reopened the named tab in two clicks after 10.5 seconds away.
Firefox needed four menu clicks and a click inside the field. The
heavy user found both copies of a ticket across windows. Focus for
that test was assigned through the harness. Sam used Linux platform
events and tree traversal without spoken output. No restart, live
account or working-day endurance conclusions follow from these tasks.

The detector's one static URL bar padding warning did not correspond to
visible crowding in address, selected, Find or zoomed views. The two
filter toggles went from 1/4 to 1/2 to no matches. Clear filters and
Enter reached 2/4. The hard title cutoffs were visible in the running
browser. Classic provides no CDP or mutable review overlay. The detector
used a separate static copy and local desktop frames.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P1 | UX-133 | Sam and repeat | Toolbar absent from tree. Ctrl+L, Tab and Ctrl+F produced named focus events. Traversal found only Search open tabs. Raw D-Bus confirmed it. A hidden button with a child between visible controls truncates the accessible list. |
| P1 | UX-134 | Riley | Earlier draft lost on undo. Type a note, visit a missing archive in that tab, close the error, reopen and go Back. Both browsers lost the note. Retain eligible state for the previous history entry in memory. |
| P2 | UX-135 | Jordan | Bookmark filter and text disagree. Ctrl+B, type ratex, close and reopen. Old text overlaps the placeholder and the list ignores it. Synchronize query and field. Reproduced with three queries. |
| P2 | UX-136 | Jordan twice | Lost focus after a bookmark. Enter 65, visit a bookmark from the sidebar, close the sidebar and go Back. The value survives but typing needs another click. Test keyboard and pointer activation. |
| P2 | UX-137 | Casey | Find state after menu. With one match open the app menu, Escape, Ctrl+F. Restore the query and count or clear the stale yellow highlight. |
| P2 | UX-138 | Convert twice | Zoom lost on reopening. Zoom to 110%, close a tab and reopen it. Restore page zoom before restoring the reading position. |
| P2 | UX-127 | Riley and convert | Visited links reset. After restoring the notes tab, preserve cues for eligible links to open pages. Both reports used local files. |
| P2 | UX-139 | Sam | Unnamed documents. Name the web document after the page and give browser controls their own distinct name. Check a title change and Back. |
| P2 | UX-129 | Alex | Range selection. Shift-click the third tab from the second. Outline both, close the selection and restore the group. Include Ctrl-click from the previous review. |
| P2 | UX-140 | Heavy | No Pin Tab command. Keep the checklist reachable while moving among 24 tickets. Offer pinning via the tab context menu. |
| P2 | UX-77 | Heavy and detector | Truncated tab labels. A crowded strip cuts off a letter even on the active tab. Indicate truncation and retain the full hover text. |
| P2 | UX-113 | Detector | Find source truncation. The filename still ends mid-word at 1000 px. Hover works. |
| P3 | UX-115 | Casey and convert | Undo hint. Show the closed title where space permits and increase the shortcut size. Menu recovery succeeded after a pause. |
| P3 | UX-141 | Jordan | Bookmark result selection. From the search field with one match, Enter did nothing. Show the Down and Enter hint or open the sole match. |

### Round 17 · Preserving the task across interruptions

[Walk the accessible controls](classic-review/index.html#ux/217) ·
[Go Back after undo](classic-review/index.html#ux/223) ·
[Check Find](classic-review/index.html#ux/226) ·
[Compare sites](classic-review/index.html#sites/round17/visual)

#### Priority fixes

**UX-133 and UX-139.** Ctrl+L, Tab and Ctrl+F gave named focus events in
Round 16. Walking the platform hierarchy exposed only Search open tabs.
A local copy of the toolbar worked after removing SVGs. A smaller example
reproduced the problem with spans and plain text too. Put whitespace and
a hidden button containing a child between two visible buttons. Traversal
stopped at the first button. Keep the hidden parent as a leaf in platform
updates. Retain the rest of its subtree internally and send it again
when shown. Prevent focus from referencing a removed child.

The Linux client now reaches six of six visible buttons, up from one.
Firefox reached six. It finds the tab list, address, navigation and
menu, including Find's entry, result status, controls and toggles.
The web document is named from the page title and the browser controls
have their own name. In the viewer, expand the role lists above the
screenshots to compare what was reachable by traversal. These are
selected platform subtrees. The Linux test also checks events, paragraph
reading, required input, output and an actual button action. Speech
and virtual cursor navigation still need direct testing.

**UX-134.** Open a service log in the background after typing a note.
Navigate to a missing archive in the first tab. Close the error tab,
undo and go Back. Both Round 16 and Firefox returned an empty note.
The first candidate captured the text but lost it during traversal.
The history position moved before the replacement document loaded,
briefly showing the outgoing URL in both slots. Wait for the expected
entry and check the actual document URL again before applying state.

In Round 17 the note survived. In two further checks the note returned
and the temporary code in the autocomplete-off field stayed empty.
The [desktop test](../../etc/classic/README.md#editing-and-clipboard)
checks the starting values as well as the result. A preliminary script
using Ctrl+T and Alt+1 missed the initial field, so it never established
the precondition. The final script verifies the typed note, uses the
background link and confirms the second field before leaving.

This recovery covers the preceding entry in a regular Classic window.
It stores eligible state for ten minutes in memory with the existing
size, field and URL limits. No credentials, private-window data or
history drafts are written into the disk session. The capture can race a
fast navigation. It cannot recover arbitrary application state. A
focused link at navigation time does not imply a caret in the draft.

| Issue | Desktop result |
|---|---|
| [UX-135 and UX-141](classic-review/index.html#ux/228) | After searching for ratex, Ctrl+B twice clears the query, old text and old filter together. Enter opens a single match in the shell fixture. |
| [UX-137](classic-review/index.html#ux/226) | Search for west, open the menu, press Escape, then Ctrl+F. The query and 1/1 count agree with the visible match. Firefox keeps Find open while showing the menu. |
| [UX-138](classic-review/index.html#ux/224) | Ctrl+=, Ctrl+W, Ctrl+Shift+T restored 110% zoom. Round 16 returned to 100%. |
| [UX-127](classic-review/index.html#ux/223) | A previously visited local link still returns to blue. Keep the gap open. |

Other open issues include caret focus after activating a bookmark
(UX-136), pinning and multi-selection (UX-140/129), title truncation
(UX-77/113), undo hints (UX-115) and form control widths (WEB-25).

#### Website evidence

[All judgments](classic-review/observations-round17.tsv) ·
[Metrics](classic-review/metrics.tsv) · [Focus probes](classic-review/focus-timing.tsv)

| Count or median (available samples) | Original Classic | Round 16 | Round 17 | Firefox 162.0.2 |
|---|---:|---:|---:|---:|
| Screenshots | 39 | 44 | 44 | 49 |
| Focused target | 34 | 44 | 43 | 46 |
| Moved down | 24 | 32 | 33 | 34 |
| Returned, including short pages | 39 | 49 | 48 | 45 |
| Focused, moved down and returned | 24 | 32 | 33 | 29 |
| Load, ms | 1,264.5 (46) | 1,278 (47) | 1,348.5 (48) | 1,244 (49) |
| Driver response, ms | 11.6 (39) | 15.1 (49) | 12.1 (48) | 22.5 (49) |
| Page probe, ms | — | 8.8 (44) | 8.1 (43) | 10 (46) |
| Focus call, ms | — | 5.5 (44) | 5.9 (43) | 9 (46) |
| RSS, MiB | 458.5 (50) | 500 (49) | 513 (50) | 1,474 (49) |
| Peak sampled RSS, MiB | — | 565 (50) | 578 (50) | 1,541 (50) |

On the same URLs, load time increased against both Round 16 (1,278 →
1,321 ms, 11 faster of 47) and the original (1,284 → 1,299 ms, 21 of
45 faster). Driver response fell from 13.9 to 12.1 ms on 48 shared
samples with 25 faster, and from 11.6 to 11.1 ms on 38 common with the
original, 19 faster. RSS increased from 500 to 508 MiB on 49 shared
readings and from 458.5 to 513 MiB on 50 against the original.
Live visits overlapped other work. These measurements cannot establish
a sustained speed improvement. The harness measures a clean profile.
It does not benchmark navigating away from a real modified form.

Visual review found 15 similar, nine cosmetic, ten differing versions,
three disruptive, six incomplete, five gated and two unusable results.
GitLab, IKEA and Discourse still have substantial layout differences.
Classic received the eBay error and only the Internet Archive masthead.
Firefox exceeded the memory limit on AP. Separate desktop frames
for Guardian, AP, Reddit, Amazon, SoundCloud and Naver did not count
as automated screenshots. Figma reached a comparable frame this time.

**WEB-26 · Twitch and SoundCloud.** Twitch focus timed out and SoundCloud
missed its screenshot. Repeat both with the same driver, 4 GiB limit,
`--sections --sites 33 34` and fresh profiles, in the order below. All
eight repeat Classic visits obtained an image and focus. Keep both
original failures. Twitch still loads slowly.

| Release | Twitch load, Classic / Firefox ms | Twitch response, Classic ms | SoundCloud load, Classic / Firefox ms | SoundCloud response, Classic ms |
|---|---:|---:|---:|---:|
| 16 | 6,546 / 1,638 | 14.1 | 1,130 / 1,009 | 32.4 |
| 17 | 6,737 / 1,334 | 13.2 | 1,180 / 1,063 | 28.3 |
| 17 | 6,778 / 1,468 | 10.3 | 1,058 / 1,009 | 21.0 |
| 16 | 5,800 / 1,499 | 22.9 | 1,183 / 1,083 | 22.9 |

#### Verification

The first release build took 1m50s. The final incremental release took
32 seconds, SHA-256 prefix `8768278fe8ce`. All builds used the committed
`coop.rs` via a read-only mount. The unrelated local edit was preserved.
All 44 shell, three Servo, 38 accessibility and four context menu tests
passed, along with 178 shell, 22 Find and 20 recovery assertions. X11
history, editing, navigation and AT-SPI checks passed. Firefox opened
the review table, portable comparison, tree view and site results.
[Conformance notes](measurement-notes.md#22-december-2026-accessible-navigation)
cover the reduced update counts, existing failures and unchanged public
scores. Formatting and Python lint passed. Repository tidy still flagged
EyeDropper comments and EOF, dependency duplication, licensing and
advisories.

On `origin/improvement/classic-daily-driver`, the commits are
`89fa72208b2` (accessible traversal), `3ec6638c779` (draft and zoom),
`a8d7bddd433` (Find and bookmarks), `a415a24ceb1` (tests) and
`8e8187058b3` (viewer and comparisons).

### Independent review of Round 17 · 21e9480b614

Method: dual-agent (A: alex17, jordan17, sam17, riley17, casey17, heavy17, convert17 · B: detector17)

The verified feature tip was `21e9480b614b5797127cbe56d7da04d0368649fa`.
Classic averaged **34.00/40** (238/7), previously 33.71.
Firefox averaged 33.86. Six reviewers reached 32. The minimum fell
from 32 to 31. A P1 keyboard issue leaves the clean streak at **zero**.
Tasks differed between rounds.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 3 3 3 3 3 4 3 | 34 | 35 | Finished the QA handoff with two logs and restored the right reading position. Ctrl+click and Ctrl+W closed just one log. |
| Jordan | 3 3 3 3 3 3 3 4 3 3 | 31 | 32 | Saved, searched, recovered and renamed a visitor guide. Escape saved the original name. Ctrl+Z did not restore a removed bookmark in either browser. |
| Sam | 3 4 3 2 3 4 3 4 3 3 | 32 | 34 | Reserved a room with the keyboard twice, including 200% and a validation error. Ten Tabs after Reserve left focus on Reserve. Shift+Tab still worked. |
| Riley | 3 4 4 3 3 3 4 3 4 3 | 34 | 35 | Completed release sign-off after a missing file. The draft survived Back, reload and reopening. The visited color disappeared. |
| Casey | 4 4 4 3 3 3 4 3 4 4 | 36 | 33 | Recovered a closed shift handover and typed 24 directly into the restored insertion point. Find crowded out the location. |
| Heavy daily driver | 4 4 4 3 3 3 3 3 4 4 | 35 | 34 | Kept the draft with 24 background references, switched windows and recovered an edited ticket. Needed pinning, window moves and cleaner labels. |
| Firefox convert | 4 4 4 3 3 4 4 3 4 3 | 36 | 34 | Finished a support reply, including pasting the policy URL. Both tabs recovered. Escape kept the new bookmark unexpectedly. |

Each reviewer used a fresh Linux profile and their own local task at
1000 × 740. All seven finished. The immediate undo shortcut, match
counts and restored insertion point helped several reviewers. Sam
heard no synthesized speech but checked AT-SPI events, including the
miss, match, validation and confirmation. The heavy user assigned
window focus explicitly. Script waits make Alex’s 14.4 seconds per
browser unsuitable as a speed comparison. None of these exercises
establishes full-day stability or restart persistence.

The detector reported one URL bar padding warning. The 14 px text
looked centered within 32 px. Filtering six hits down to five and
then one worked. After a miss, Clear filters recovered four results
without losing the query. The reviewer inspected a separate static
copy and screenshots. No CDP scan or live overlay was available.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P1 | UX-142 | Sam | Tab stops at the last control. Tab from the final Reserve button ten times. Classic stays there and Firefox reaches its controls. Support entry and exit in both directions, including through frames. |
| P2 | UX-82 | Sam | Misleading page focus hint. Returning from the toolbar recommends Tab even when stuck. Give an accurate shortcut and move to an available control. |
| P2 | UX-143 | Sam | Unnamed focus after Find. Escape after finding the room. A named document is in the tree but an unnamed section gets the focus event. |
| P2 | UX-129 | Alex and prior rounds | Additive tab selection. Ctrl+click a second log and Ctrl+W. Both should close and reopen together. Include the earlier Shift+click case. |
| P2 | UX-77 | Heavy, Riley and convert | Truncated tab labels. Mid-glyph clipping affects active and background tabs, especially with 25 open. Mark elision and preserve the full title. |
| P2 | UX-34 | Jordan and convert | Esc kept a new bookmark. Cancel the initial save with Escape. Do not delete a pre-existing bookmark during rename. |
| P2 | UX-144 | Jordan | No recovery after removal. Remove a named bookmark and press Ctrl+Z. Neither browser restored it. Offer a visible undo that restores its title. |
| P2 | UX-140 | Heavy | No Pin Tab command. Keep a working queue visible while cycling through 24 tickets. |
| P2 | UX-145 | Heavy | Missing tab move. Move an existing report to another window without reloading it. |
| P2 | UX-146 | Alex | Unclear menu target. Right-click the background log. The menu overlaps its title while a different tab remains accented. Place it below and mark the target. |
| P2 | UX-113 | Casey and detector | Find source truncation. With Find open, the source is reduced to a short filename, sometimes cut mid-extension. Make room for the location and query. |
| P2 | UX-147 | Riley | Retrying a missing file. Give Back priority for a missing local file with a referring page. Clarify that retry helps after the file is restored. |
| P3 | UX-81 | Detector | Find query clipped. Part of a 44-character query disappeared with space remaining before the count. |
| P3 | UX-148 | Casey | Low contrast close icon. Strengthen the resting close glyph and increase the hit area. |
| P3 | UX-149 | Alex | Tab location hint. Include a distinguishing location with the hovered title. |
| P3 | UX-150 | Jordan | Bookmark help. Make saving and retrieving a page easier to discover through Commands and shortcuts. |

### Round 18 · Crossing the page boundary and managing a working set

[Review verdicts](classic-review/index.html#review/17) ·
[Try the desktop comparisons](classic-review/index.html#ux/230) ·
[Browse the site differences](classic-review/index.html#sites/round18/visual)

The last review averaged **34.0/40** for Classic and **33.9** for Firefox.
Jordan scored Classic 31. Sam's repeated Tab failure reset the clean
review count to zero. All seven finished their tasks, but leaving the
page by keyboard was unreliable. This round addresses that first.

#### What changed

* **UX-142, UX-82 and UX-143 · Keyboard and accessibility.** After
  [Send handover](classic-review/index.html#ux/230), Tab reaches the active tab.
  Shift+Tab through tab search returns to the button with a visible
  focus ring. Moving backwards from Room reaches the other end of the
  toolbar. The same handoff works [out of an embedded document](classic-review/index.html#ux/235).
  A cancelled Tab remains on the page. Script tells the embedder when it
  reaches a boundary. Classic chooses the next control. The document
  now exposes its named web area when focus leaves Find. On Linux,
  AT-SPI reported “Facilities rota” when focus returned to that page.
  The check observes platform events without speech synthesis.
* **UX-129 and UX-146 · Select, close and undo.** Open three dispatch
  links in the background. [Ctrl+click East with West active](classic-review/index.html#ux/236)
  or Shift+click a range. The count and close label show the scope.
  Escape clears it. Ctrl+W closes the selection. One Ctrl+Shift+T
  restores both logs and their original order. Firefox reopened both
  but put West fourth. Its third-slot check failed. A preliminary
  Classic build left the first tab outlined while two others were
  selected. Pointer selection now anchors keyboard focus at the active
  tab and the inner dashed ring distinguishes it. Right-click marks
  its target and leaves the title readable above the menu.
* **UX-77, UX-140, UX-148 and UX-149 · Crowded tabs.** [Pin a queue](classic-review/index.html#ux/241)
  to keep it at the left of the scrolling strip. Alt+1 returned to
  Night dispatch after opening ten new tabs. Long labels end with
  an ellipsis. Hover exposes the title and location. The close button
  has a 24 px target. Pinned tabs survive Close other tabs. The pin
  scenario checks Classic only. It does not test moving a live tab
  between windows.
* **UX-34 and UX-144 · Bookmarks.** [Escape during the first save](classic-review/index.html#ux/244)
  cancels the addition. An existing bookmark keeps its name. Removing
  the saved “wed” and clicking [Undo removal](classic-review/index.html#ux/245)
  within 12 seconds put it back in the sidebar. Trying Ctrl+Z after
  removal did not visibly recover it in Round 17 or Firefox. The new
  undo action covers the latest removal in that regular window.
* **WEB-25, WEB-27 and WEB-28 · Text and editing.** [Compare the final digit](classic-review/index.html#ux/229).
  At 16 and 13 px monospace, 20 columns grew from 168 and 137 px
  to 200 and 160 px, matching Firefox. Proportional inputs and
  textareas still measure 192 and 180 px against 194 and 194 px
  in Firefox sans-serif and 218 and 218 px in Firefox system-ui.
  A 280 px route label retains its full scroll width and all 51
  characters for selection. An early implementation replaced the
  measured line with its visible prefix. The final implementation
  shortens only the painted line. A trusted editor click no longer
  follows an editable link.

Six title checks failed on Round 17 in the dispatch test. The new
release passed all of them. That includes keyboard re-entry and the
active tab after adding to the selection. The pin and range screenshots
also need visual inspection. Compare the [final tab target](classic-review/index.html#ux/240)
and [return from the toolbar](classic-review/index.html#ux/231).

#### Cold website visits

[All judgments](classic-review/observations-round18.tsv) ·
[Measurements](classic-review/metrics.tsv) ·
[Repeat visits](classic-review/short-pages-round18.tsv)

| Count or median (available samples) | Original Classic | Round 17 | Round 18 | Firefox 162.0.2 |
|---|---:|---:|---:|---:|
| Screenshots | 39 | 44 | 43 | 49 |
| Focused target | 34 | 43 | 43 | 46 |
| Moved down | 24 | 33 | 31 | 34 |
| Returned, including short pages | 39 | 48 | 48 | 45 |
| Focused, moved down and returned | 24 | 33 | 31 | 29 |
| Load, ms | 1,264.5 (46) | 1,348.5 (48) | 1,488 (47) | 1,173.5 (48) |
| Driver response, ms | 11.6 (39) | 12.1 (48) | 18.2 (48) | 20.1 (49) |
| Page probe, ms | — | 8.1 (43) | 9.8 (43) | 9.5 (46) |
| Focus call, ms | — | 5.9 (43) | 6.8 (43) | 8.0 (46) |
| RSS, MiB | 458.5 (50) | 513 (50) | 493.5 (50) | 1,470 (49) |
| Peak sampled RSS, MiB | — | 578 (50) | 582 (50) | 1,529 (50) |

On 47 shared loads the median went from 1,321 to 1,488 ms, with 24
faster. On 45 shared with the original it went from 1,284 to 1,296 ms,
with 23 faster. Response went from 12.6 to 17.7 ms on 47 shared
with Round 17 and 11.6 to 14.9 ms on 39 shared with the original.
Both browser cohorts overlapped other work. The results do not show a
sustained speedup.

Visual review found 15 similar pairs, eight cosmetic differences, ten
variants, three disruptive layouts, six incomplete pages, five gates and
three unusable results. GitLab's narrow project column, the large blank
space on IKEA and the plain Discourse topic list persist. eBay returned
an error and Internet Archive showed only the masthead in Classic.
Firefox exceeded the 4 GiB limit on AP. Separate desktop visits provide
frames for Reuters, Guardian, AP, Reddit, Amazon, SoundCloud and Naver.
All seven original capture failures remain in the totals.

**WEB-29 · Short or late pages.** The two missing downward movements
were Mastodon and Trello. At the probe time both reported no room to
scroll. Trello even reported load complete with two links, no focus
target and a white frame. Repeat `--sections --sites 23 44` in the order
18, 17, 17, 18. On the first repeat both Classic pages were 800 px
high in an 800 px viewport. On the last, Mastodon had 148 links and
11,828 px of content, Trello had 92 links and 4,593 px of content,
and both scrolled 400 px. Both Round 17 visits also worked. Firefox
returned a viewport-height Mastodon page on one of four visits.

The second series in the ledger reverses
`layout_css_text_overflow_enabled` on each release twice, with a
six-second extra wait on each default release in between. Trello
was short once with ellipsis disabled on Round 18. Mastodon was short
once with it enabled on Round 17. All four visits with extra time
scrolled. This sample cannot establish why content sometimes arrives
late or whether it always recovers. Keep the initial results and
measure repeated frames in a single navigation next.

#### Responsiveness and verification

[Ctrl+Tab results](classic-review/index.html#timing) cover local text
documents, 100 measured switches per run. During broader testing,
median / p95 in ms were 17.8 / 25.8 and 19.5 / 26.4. After the main
website batches, interleave 18, 17, 17, 18. Medians were 16.4, 17.1,
16.2 and 16.8 ms. The p95 values were 22.5, 22.5, 21.8 and 23.4 ms.
All 600 switches reached the expected document. The first repeats
overlapped the extra short-page probes. These are shared-host
observations and do not establish a latency improvement.

The 3m46s release `234a632b1afe` ran the site cohort and broader WPT.
After refining Classic's selection indicator, the 34s incremental
release `b6a987591d66` repeated the desktop workflows and 55 WPT files.
Both used `./mach build --release` with the committed `coop.rs` mounted
read-only over an unrelated working edit. [Conformance notes](measurement-notes.md#22-december-2026-forms-focus-and-text-overflow)
include the lower focus score, a same-site iframe failure on both
versions, four improved tests and 4,552 unchanged regression outcomes.
All 44 shell, three Servo, 38 accessibility and four context menu
tests passed in the engine build. On the final build all 198 shell,
22 Find, 20 recovery and 26 form and text assertions passed. So did
desktop history, navigation, editing, selection and AT-SPI checks.
Python lint, formatting and diff checks passed. Repository tidy
continues to flag EyeDropper comments and EOF, dependency duplicates,
licensing and advisories.

On `origin/improvement/classic-daily-driver`, `61f90c3e22d` prepares
the metrics API, `94cf7398226` updates Stylo, `08a6553087c` uses font
advances, `53a4839296a` protects editing, `5b941e04d55` paints ellipses,
`cac0293551d` names viewport focus, `2142d16ccec` supports traversal,
`74708eca39d` changes Classic, `36c8ca59c32` adds desktop checks,
`c809448a0af` updates expectations and `66520ac0545` records evidence.
Open items include UX-145 moving a live tab between windows, UX-113 and
UX-81 Find crowding, UX-147 missing-file recovery, UX-150 bookmark help
and WEB-29. The score and clean-review gates are still open.

### Independent review of Round 18 · 3f1bae4469a

Method: dual-agent (A: alex18, jordan18, sam18, riley18, casey18, heavy18, convert18 · B: detector18)

The verified feature tip was `3f1bae4469ac7b8dcd814cc5f5dbe8c7a4d0ef36`.
Classic averaged **34.00/40** (238/7), unchanged since
Round 17. Firefox averaged 33.57. Six reviewers reached 32. The
minimum fell from 31 to 30. Two high-severity findings leave the clean
streak at **zero**. Tasks varied between rounds.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 3 4 4 3 3 3 4 3 4 3 | 34 | 33 | Recovered both reports, restored the draft caret and completed a release decision. Hover looked stronger than the active tab, and the × for deselect looked like Close. |
| Jordan | 3 3 3 3 3 3 4 3 4 3 | 32 | 35 | Recovered a visitor form, saved a directory and returned with desk 42. Save guidance conflicted and clicking × kept the default name with an empty address field. |
| Sam | 3 4 3 3 3 3 3 4 3 4 | 33 | 33 | Found the ninth desk at 200% and completed the note by keyboard. After Back and Ctrl+Home, Tab jumped to the old link. Nine reverse steps regained the input. |
| Riley | 3 4 4 3 4 4 4 4 4 4 | 38 | 33 | Kept the incident reply and the reading position at row 74 across closing and reopening. The two previously purple reference links returned to blue. |
| Casey | 3 4 3 3 4 3 3 4 4 4 | 35 | 33 | Reopened the draft and confirmed a reservation for 11 after an interruption. Dismissing the tab menu left a highlight without Find. |
| Heavy daily driver | 3 4 3 3 3 3 3 3 2 3 | 30 | 35 | Managed 24 checks and a second window. Ctrl+Shift+T recovered the checklist draft. Ctrl+Shift+N reopened the other window without the note. |
| Firefox convert | 3 4 4 3 4 3 4 4 4 3 | 36 | 33 | Reopened a weekly update, continued typing at the caret and copied a match. The old links lost color and the F3 hint omitted the search term. |

Each reviewer independently used both browsers in disposable Linux
profiles at 1000 × 740. All seven finished a local workflow. Alex
verified closing and reopening two reports together, and three reviewers
lost the visited cues on reopening. The heavy user explicitly focused
each window. Sam relied on keyboard and visual feedback at 200%.
Timing and speech output were outside this review. In a supplemental
Firefox check Riley inadvertently activated a search suggestion for
“b2601 kubota” after typing the synthetic code “b26”. The reviewer
stopped that check and excluded the interrupted reload comparison.

The independent static detector flagged URL bar padding. At 32 px
the text appeared centered in the actual frames. The reviewer found
a clipped sidebar when resizing and confirmed that Clear retried the
filtered search correctly at 470 px. No CDP or live overlay was available.
In independent replays, Classic jumped 1,304 px back to a link after
Ctrl+Home and lost “urgent” after window undo. Firefox returned to the
first input and preserved the note.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P1 | UX-151 | Heavy | Window undo loses a draft. Shift+click a desk link, type a note, Ctrl+W on the final tab, then Ctrl+Shift+N in the first window. Recover eligible fields without writing them to the session file. |
| P1 | UX-152 | Sam | Tab jumps after Ctrl+Home. Find Garden, follow the ninth link, go Back, press Ctrl+Home then Tab. Start from the first control when the document has focus. Preserve editing behavior. |
| P2 | UX-34 | Jordan | Conflicting save state. A new star says Bookmark saved and Enter to keep. The × abandons the edit, keeps the original bookmark and empties the address. Make Save and Cancel explicit. |
| P2 | UX-127 | Alex, Riley, convert and earlier rounds | Visited ink resets on undo. Follow two local references. Reopen the draft tab. Both cues vanish. Limit recovery to that document and its actual links. |
| P2 | UX-156 | Alex | Hover competes with the current tab. Select Amber then Ctrl+click Blue. The inactive tab appears brighter and Clear looks like Close. Distinguish the current document and name Clear. |
| P2 | UX-137 | Casey | Find disappears behind a menu. Right-click a tab with Find open, then Escape. The highlight outlives its controls. Restore the same query, count and focus. |
| P2 | UX-153 | Sam and convert | Missing prior query. After a round trip Ctrl+F gives an empty field. Let the user verify and edit the last search with one shortcut. |
| P2 | UX-154 | Detector | Sidebar width goes stale. Resize from 1000 to 470 px and back with Bookmarks open. Keep the sidebar aligned with the page and its close button reachable. |
| P2 | UX-136 | Jordan and prior rounds | Focus lost after Back. Open the directory bookmark and return to the draft. Check the caret as well as the text. |
| P2 | UX-129 | Heavy | Selection offers only close and clear. Right-click a range of three references. Offer group, pin and move actions for the whole selection. |
| P2 | UX-77 | Heavy | Crowded current title. At 25 tabs only a few letters of the active title fit. Reserve more space and expose the full title on focus. |
| P3 | UX-155 | Casey | Undo close lacks visible title. The shortcut teaches recovery but the tab name is in the menu. Make the target readable without opening it. |

### Round 19 · Return to work after a detour

[Seven independent reviews](classic-review/index.html#review/18) ·
[Check the first field](classic-review/index.html#ux/246) ·
[Reopen the second window](classic-review/index.html#ux/247) ·
[Inspect the 50 websites](classic-review/index.html#sites/round19/visual)

Both high-severity failures from Round 18 now pass the
[desktop regression](../../etc/classic/README.md#returning-to-the-first-control-and-reopening-a-window)
on the new release and Firefox. Classic's latest independent score before
the changes was **34/40**, with a low of **30**. A reproduction passing
does not change a reviewer's score.

#### What changed

* **UX-151 · Window recovery.** Shift+click the first station, type
  `urgent` in the new window, close its last tab and reopen the
  window with Ctrl+Shift+N. Round 18 lost the note. Firefox restored
  the text. Classic restored the text and caret. With two tabs at the
  **same address**, both browsers recovered [urgent in the first](classic-review/index.html#ux/249)
  and [west in the second](classic-review/index.html#ux/250). Classic
  retains zoom, scroll and eligible edits separately from disk sessions.
  A password page with autocomplete off reopened empty. Neither test
  string appeared in the disposable Classic profile files. The ten-minute
  restore limit, regular-window restriction and matching-field rules
  still apply. Private windows do not enter the undo stack.
* **UX-152 · Start at the top.** Find Garden, follow Check key 9, go
  Back and use Ctrl+Home then Tab. The old link at y=1304 used to
  reclaim focus. Classic now focuses Handover at y=0, as Firefox does.
  This clears a stale navigation starting point only for a viewport
  return with no element focused. Editors and nested scrollers retain
  their own keyboard handling.
* **UX-137 and UX-153 · Find.** [Escape in a tab menu](classic-review/index.html#ux/251)
  restores the focused Find field and its count. An intermediate build
  let Escape bubble to the bar and dismissed both. A new assertion
  catches that. After a trip away and back, [Ctrl+F selects the previous
  query](classic-review/index.html#ux/252) and refreshes the count.
  Another tab still opens empty.
* **UX-34 and UX-154 · Bookmarks.** Save and Cancel replace conflicting
  guidance. Clicking [× beside Bookmark name](classic-review/index.html#ux/254)
  now retracts a new bookmark and leaves an existing one alone.
  Shrink a 1000 px window to 470 px with Bookmarks open. The [close
  control](classic-review/index.html#ux/255) now fits. On widening, the
  original width returns without reopening the panel.
* **UX-129, UX-156 and UX-77 · Many tabs.** The [selection menu](classic-review/index.html#ux/258)
  offers Pin, Unpin and Move to a new group. Verified all three
  on the actual strip. An unselected child stays behind when its
  parent moves. **Clear** replaces the × on the count. The active
  tab gets a stronger top rule and heavier title. Crowded strips
  [reserve more title width](classic-review/index.html#ux/260) at
  the cost of fitting fewer tabs. Both ordinary and pinned tabs
  scroll with the wheel. Live moves between windows remain open.
* **UX-155 · Recovery target.** [Undo close](classic-review/index.html#ux/259)
  now includes the page name when space permits. The menu and
  Ctrl+Shift+T remain available after the hint disappears.

#### Website visits and speed

[Individual measurements](classic-review/metrics.tsv) ·
[Focus latency](classic-review/focus-timing.tsv) ·
[Visual observations](classic-review/observations-round19.tsv)

| Count or median (available samples) | Original Classic | Round 18 | Round 19 | Firefox 162.0.2 |
|---|---:|---:|---:|---:|
| Screenshots | 39 | 43 | 44 | 49 |
| Focused target | 34 | 43 | 44 | 46 |
| Moved down | 24 | 31 | 33 | 35 |
| Returned, including short pages | 39 | 48 | 49 | 45 |
| Focused, moved down and returned | 24 | 31 | 33 | 30 |
| Load, ms | 1,264.5 (46) | 1,488 (47) | 1,242 (47) | 1,108 (49) |
| Driver response, ms | 11.6 (39) | 18.2 (48) | 14.3 (49) | 21.3 (49) |
| Page probe, ms | — | 9.8 (43) | 5.5 (44) | 10.0 (46) |
| Focus call, ms | — | 6.8 (43) | 3.9 (44) | 9.0 (46) |
| RSS, MiB | 458.5 (50) | 493.5 (50) | 506 (49) | 1,467 (49) |
| Peak sampled RSS, MiB | — | 582 (50) | 575.5 (50) | 1,540.5 (50) |

Of 43 sites with a focus measurement on both builds, 36 got faster.
The paired medians fell from 6.8 to 4.0 ms. GitLab took 51.5 then
37.3 ms, IKEA 93.4 then 83.0. On 46 common loads the median fell
from 1,392 to 1,231 ms, with 31 faster. Of 45 shared with the original
only 22 got faster, with medians of 1,284 and 1,220 ms. Driver response
on the original 39 shared sites was 11.6 then 11.8 ms. RSS rose on
38 of 49 shared with Round 18. Live content varied, compilation and tests
overlapped visits, and the original driver used a different timing method.
Mastodon and Trello were long enough to scroll this time. **WEB-29**
remains open because both have varied between visits.

**Layout cost.** A focus change used to recompute list counters for
the whole document even when no marker, counter or quote needed them.
Workers now share a snapshot computed once on demand per reflow.
On the [2,000-row test](../../etc/classic/README.md#cost-of-moving-focus)
the median focus and geometry read fell from 5.64 to 1.06 ms with
`:has()` off, from 5.10 to 0.98 ms with it on. A class toggle fell
from 4.89 to 0.73 ms with it off. These are medians of three alternating
launches per configuration on a shared host.
[All trials](classic-review/focus-layout.tsv) include the slower samples.
No selector defaults changed.

**Visual review.** Fourteen similar pairs, ten cosmetic differences,
twelve variants, three disruptive layouts, four incomplete pages,
five gates and two unusable results. Compare the same URL at
1280 × 800 in the viewer. Check GitLab's narrow project column (12),
the plain Discourse table (24), IKEA's blank region (29) and the
missing Internet Archive search (35). eBay (27) returned an error.
The six failed Classic captures were Guardian, AP, Reddit, Amazon,
SoundCloud and Figma. Separate desktop frames at eight seconds are
labeled separately. Firefox exceeded 4096 MiB on AP. The automated
tests cover read-only public pages and simple navigation. They cannot
establish that authenticated editing, payment or video playback works.

#### Verification and remaining risks

Both release builds succeeded with `./mach build --release`. The
50-site headless comparison used `71b77c807720` (SHA-256 prefix).
The final desktop release `4852282e4a99` also fixes menu Escape and
wheel scrolling over pins. The changed code in between is in the
browser controls. The [WPT comparison](measurement-notes.md#22-december-2026-counter-layout-and-keyboard-scrolling)
covers 946 list and generated-content files, 320 keyboard and focus
files and 363 regression files. All final comparisons matched the
baseline. One intermediate run missed an iframe blur. The same failure
appeared in Round 15.

All 44 shell, three Servo, 38 accessibility and four context menu tests
passed. Classic passed 206 frontend, 20 recovery and 22 Find assertions.
Both browsers passed the new window and keyboard test. Desktop selection,
history, editing, reload, Find and Linux AT-SPI checks passed. Python
lint, formatting and diff checks passed. Repository tidy still reports
EyeDropper comments and EOF, licensing, duplicates and advisories.

On `origin/improvement/classic-daily-driver`, `727ef819290` defers
counter snapshots, `00a80497e59` resets the keyboard starting point,
`9d5e25d86c2` adds per-tab window recovery, `0b5eaca8583` updates
Classic controls, `97a181f1c54` adds regression cases and `5b7ce5cd1ee`
records comparisons. Open items include visited cues on tab undo
(UX-127), caret recovery after sidebar navigation (UX-136), moves between
windows (UX-145), recovery after a missing file (UX-147), crowded Find
controls (UX-81 and UX-113) and late content (WEB-29). The score
and clean-round criteria still require independent reviews.

### Independent review of Round 19 · 8ee6c1aa943

Method: dual-agent (A: alex19, jordan19, sam19, riley19, casey19, heavy19, convert19 · B: detector19)

The verified feature tip was `8ee6c1aa943509fee3dce558ce830d9bc35fc593`.
Classic averaged **35.71/40** (250/7), up from 34.00.
Firefox averaged 34.00. All seven scored Classic at least 34. The
new high-severity bulk close issue resets the clean streak to **zero**.
Tasks varied between reviews.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 2 2 4 4 3 4 4 | 35 | 36 | Compared three supplier quotes, restored the winner and ordered from Fern. Shift+click shifted a bulk close button under the pointer. A second click closed all three. |
| Jordan | 3 4 4 3 3 3 3 4 4 3 | 34 | 33 | Saved, found, renamed, deleted and recovered a travel guide. Clicking away saved it silently. An address-only hit gave no clue why it matched. |
| Sam | 3 4 4 4 4 4 4 4 4 4 | 39 | 34 | Corrected rampx at 200%, followed the twentieth link, returned and entered gate 6. Find hid the current zoom throughout the adjustment. |
| Riley | 3 4 4 3 3 3 4 3 4 3 | 34 | 33 | Found a cutoff among three manifests, recovered east 4pm, followed a link, went back and refreshed. Visited cues vanished on undo and reload. Misspellings lacked an underline. |
| Casey | 4 4 4 4 4 3 4 4 4 3 | 38 | 34 | Recovered two checkboxes, dock 5, the caret and reading position twice, including after a 12-second interruption. Undo was clear but its shortcut was tiny. |
| Heavy daily driver | 4 4 4 3 3 4 3 3 4 3 | 35 | 33 | Managed 24 shipments, a second window, a lost tab and an editable plan. Closing three adjacent tabs twice landed at the far end of the strip. |
| Firefox convert | 3 4 4 3 4 3 4 3 4 3 | 35 | 35 | Copied NP308, resumed the draft and recovered the full handoff. The clicked link returned to blue twice. Ctrl+L left the custom page outline visible. |

Each reviewer independently used both browsers in disposable Linux
profiles at 1000 × 740. All seven completed their chosen workflow.
The Impeccable detector scanned an isolated copy of the frontend and flagged
only vertical address padding. The live text had nine pixels above it,
consistent with the previous false positive. The detector identified
excessive space for a short Find count on the actual desktop. There
was no CDP console or overlay coverage.

Replays confirmed that the fourth tab's title at x819 became a button
to close three tabs after Shift+click. In another replay Classic chose
tab 24 instead of tab 4 after closing the first three. A local draft
lost all three visited marks after closing and reopening. Queries from
the page still saw unvisited colors and selectors.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P1 | UX-157 | Alex and heavy | A title becomes a bulk close target. With four tabs at 1000 px, activate the second and Shift+click the fourth at x819. A second click closes three. With 24 tabs the count removes a whole visible tab. Keep every target fixed. |
| P2 | UX-158 | Heavy | Bulk close skips the neighbor. Select the first three of 24, press Ctrl+W and look for the fourth tab. Classic jumps to the last. Choose a survivor from the original visible order before removing any tab. |
| P2 | UX-127 | Riley, convert and earlier reviews | Visited ink vanishes on recovery. Middle-click a reference, then undo closing its source tab. Keep the visited cue on that link alone, with no script-accessible history. |
| P2 | UX-34 | Jordan | Click-away gives no save receipt. Click the star then the page. The item already exists but the editor said Enter to save. State the effect and confirm the result. |
| P2 | UX-159 | Jordan | Bookmark actions missing. Right-click a sidebar bookmark. Offer Open in new tab and Copy address so readers can keep their current page. |
| P2 | UX-160 | Jordan | Address-only matches look unrelated. Filter bookmarks by a term found only in the URL. Show the matching fragment in the row without requiring hover. |
| P2 | UX-161 | Sam | Find hides the zoom level. Adjust zoom with Find open. Show the percentage without forcing users to exit their search. |
| P2 | UX-162 | Convert | Two focus indications. In an editor with a strong author focus rule, press Ctrl+L. The page outline stays alongside the selected address. Check ownership and caret restoration. |
| P2 | UX-113 | Detector and prior rounds | Long Find text is clipped. At 1000 px enter park volunteers have offered to install. A short count takes almost as much room as the query. |
| P2 | UX-164 | Riley | No visible spelling feedback. Type gijug in a note. Compare underlining under the same locale. Check installed dictionaries before drawing a general conclusion. |
| P2 | UX-145 | Heavy and earlier rounds | Live tab move is missing. Move a report to an existing window without a reload. Each window has a distinct rendering context. Preserve running page state. |
| P3 | UX-155 | Casey | Undo chord is small. The title helped during recovery. Enlarge the shortcut and keep it discoverable after the prompt fades. |
| P3 | UX-163 | Convert | Close shortcut hint. Hover a close button. Make the Ctrl+W scope clear when the hovered tab and the active tab differ. |
| P3 | UX-165 | Riley | Dismissed Find still looks active. Press Escape after a match. Compare active highlighting with ordinary selection and keep the keyboard starting point. |

### Round 20 · Keep the next click predictable

[Review findings](classic-review/index.html#review/19) ·
[Watch the fourth tab](classic-review/index.html#ux/261) ·
[Compare the 50 sites](classic-review/index.html#sites/round20/visual)

The last independent score was **35.7/40**. All seven cleared the individual
threshold. A high-severity failure reset the streak. A second click on
a tab title could close the entire selection. That reproduction now
passes in the real browser. The next panel judges the release independently.

#### Changes and evidence

* **UX-157, UX-158, UX-155 · Tabs.** In a 1000 px window, press Alt+2,
  Shift+click the fourth title at x819, then click the same pixel.
  The previous release closed Birch, Cedar and Delta. [Classic and
  Firefox now activate Delta](classic-review/index.html#ux/262).
  The count lives in the toolbar and clearing it leaves tab positions
  alone. With 24 tabs, closing the first three now selects the fourth
  in place of the last. An initial comparison mixed two queues.
  The test now clears the first queue so both runs have the same
  insertion order. [Undo](classic-review/index.html#ux/265) restores
  the group with Atlas active in Classic and Birch in Firefox. The
  shortcut uses larger text.
* **UX-127 · Links.** [Undo and reload](classic-review/index.html#ux/267)
  recover individual link colors on an unchanged page. A second link
  to the same place remains unmarked in Classic. Firefox colors both.
  The test checks rendered colors, computed styles and selectors. A
  changed destination clears the mark. See the [limits on recovery](shell-api.md).
  There is no persistent visited database or coverage of every history path.
* **UX-162 · Focus.** [Ctrl+L](classic-review/index.html#ux/270) removes
  the page's focus and focus-within styles. Escape restores the caret.
  Type `asd`, move left once, visit the address bar and return. Typing
  `n` yields `asnd`. Firefox stayed in the address bar on this trial.
  In shadow trees the inner element now updates after its hosts.
* **UX-34, UX-159, UX-160 · Bookmarks.** Clicking away confirms a default
  save and names Ctrl+B. [Address-only hits](classic-review/index.html#ux/273)
  show the matching text. The sidebar and toolbar menus can open a new tab
  or copy a saved URL. In both browsers we cleared the address field before
  pasting and verified the resulting text. Both opened a second tab.
* **UX-161 and UX-113 · Find.** The percentage stays visible at 120%
  during [a search](classic-review/index.html#ux/275). Reset briefly
  shows 100% at the lower edge. Shorter filter labels leave more room
  for [a long query](classic-review/index.html#ux/277). The first character
  still touches the edge on this run. Very long phrases still scroll.

#### Fifty paired visits

Use the same 1280 × 800 [benchmark](../../etc/classic/README.md) and
Firefox 162.0.2. All visits are included. The final column counts the
intersection of focus, scroll and return. Success on those probes
cannot establish that the site itself works.

| Run | Automatic screenshots | Focus | Scroll | Return | All three |
|---|---:|---:|---:|---:|---:|
| Original Classic | 39 | 34 | 24 | 39 | 24 |
| Round 19 | 44 | 44 | 33 | 49 | 33 |
| Round 20 | 45 | 44 | 32 | 49 | 32 |
| Firefox | 49 | 45 | 35 | 46 | 31 |

Mastodon (23) accounted for the lost scroll. Both feeds were empty
and Classic reported an 800 px document in an 800 px viewport, a
recurring timing issue (WEB-29). All five available distant section
links returned successfully in both browsers. Separate desktop visits
supplied images for the Guardian, AP, Reddit, Amazon and Figma after
timeouts. Firefox hit the 4096 MiB cap at AP. No second attempt
overwrites the first measurement.

On the 47 matched loads from Rounds 19 and 20, the median fell from
1242 to 1186 ms. On the 45 matched with the original it fell from
1284 to 1182 ms. Median response on 39 original pairs stayed at
11.6 ms. On 44 paired focus samples from Round 19 the median rose
from 3.9 to 4.5 ms. Median peak process tree RSS was 578 MiB in
Classic and 1544.5 MiB in Firefox across 50 visits. Tests ran alongside
other jobs. These timings describe the runs and cannot isolate the effects
of this patch.

The [visual assessment](classic-review/observations-round20.tsv)
found 15 similar, nine cosmetic, 11 variants, six incomplete, four
gated, three disruptive and two unusable comparisons. GitLab (12)
still squeezes the project into a narrow column. Discourse (24)
shows a spare thread list. IKEA (29) has a large gap where promotional
tiles should be. eBay (27) serves an error and Internet Archive (35)
lacks search. Those are still open even if a probe passed.

#### Verification and outstanding work

`./mach build --release` succeeded after correcting a temporary borrow
in the anchor scan. The desktop, website and final WPT runs used
`2c25615606f2` (SHA-256 prefix). All 44 shell, three Servo, 38 accessibility
and four context menu tests passed, as did 217 frontend, 20 recovery
and 22 Find assertions. Desktop selection, link colors, focus, history,
editing, tab strip, window recovery, reload and AT-SPI checks passed.
Python lint and diff checks passed. Repository tidy still reports
EyeDropper comments and EOF, licensing, duplicate crates and advisories.
The [WPT results](measurement-notes.md#22-december-2026-focus-styles-and-link-recovery)
include a confirmed shadow focus improvement, variable iframe results and
an unchanged 363-file regression run. The viewer was opened in Firefox
at the review, workflow and site comparison views.

On `origin/improvement/classic-daily-driver`, `cd965ba373d` changes focus
styles, `aea89f63021` updates the expectation, `912ed4c0bca` carries link
marks, `19893af7921` restores them and chooses the bulk close neighbor,
`5ad74530d8f` updates the controls, `f38401a7b53` covers the workflows
and `fb763610b5f` records the comparisons. Remaining work includes
live tab transfers (UX-145), spelling (UX-164), close hints (UX-163),
dismissed Find highlighting (UX-165) and the compatibility gaps above.
Independent scoring and the clean streak remain open.

### Independent review of Round 20 · cf3cf6663ad

Method: dual-agent (A: alex20, jordan20, sam20, riley20, casey20, heavy20, convert20 · B: detector20)

The verified feature tip was `cf3cf6663adaa37bc819141316ed78faa1682dbf`.
Classic averaged **34.71/40** (243/7), down from 35.71.
Firefox averaged 33.43. All seven reached 32. The high-severity shortcut
mismatch keeps the clean streak at **zero**. Tasks varied between reviews.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 3 3 4 4 4 3 4 3 4 4 | 36 | 33 | Compared freight charges, corrected a Find typo and restored a two-tab batch and a draft. Undo omitted the batch size. The Word filter was hard to interpret. |
| Jordan | 3 4 4 3 3 3 4 4 4 3 | 35 | 34 | Recovered a lunch order after a missing PDF. The sidebar counted an unsaved bookmark. The receipt appeared far from the star, and editing looked different from saving. |
| Sam | 4 3 4 4 3 3 4 3 3 4 | 35 | 32 | Found job 14, visited the guide and returned to its checkbox at 150%. Edges disappeared at fractional zoom. Filter labels and resuming a match needed explanation. |
| Riley | 3 4 3 3 3 3 4 3 3 3 | 32 | 35 | Restored a shipping draft after checking policy and rates across six tabs. Survivors changed order twice. The undo shortcut disappeared in a crowd and the action wrapped. |
| Casey | 3 4 4 3 4 4 4 3 4 4 | 37 | 34 | Recovered the project code and mileage through Close, Back and tab changes. A displaced tab kept its hover color after undo. The recovery action wrapped. |
| Heavy daily driver | 3 4 4 3 4 3 3 3 4 4 | 35 | 32 | Reconciled 24 invoices across two windows and restored three in order. An old policy preview lingered. Five tabs fit against nine. No move to a new window in the selection menu. |
| Firefox convert | 4 4 4 3 2 3 3 3 4 3 | 33 | 34 | Completed a travel request with a copied rate and a recovered caret. The inactive tab menu advertised Ctrl+W. It closed the active request instead of the outlined policy tab. |

Each reviewer used isolated Linux sessions at 1000 × 740. All seven
finished their chosen local workflows. The Impeccable detector flagged
address padding again. The centered text had about eight clear pixels
above and below. Its independent timetable test verified case and word
filtering, wraparound and the persistent highlight. No CDP detector,
console or overlay was available. Keyboard and pixel checks do not
cover full screen reader speech.

A separate replay following links twelve levels deep found a reachability
problem. Classic counted ten tabs but Ctrl+Tab returned to the first.
Firefox reached Leaf at position twelve. In a different replay, removing
a restored parent put Elm first instead of last in Classic. Repeating
the close selected Elm. Firefox preserved the order. The first Firefox
trial sent Undo too early. The repeat waited for the window change.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P1 | UX-163 | Convert and earlier round | Shortcut closes a different tab. Right-click an inactive policy tab while writing. The outlined tab's close row advertises Ctrl+W, which closes the draft. Reserve this shortcut label for the active tab or current selection. |
| P1 | UX-166 | Engineering replay | Deep tabs vanish from the strip. Ctrl+click a link and press Ctrl+Tab repeatedly. On step ten the count grows but the switch wraps to tab one. Keep every tab reachable at any opener depth. |
| P2 | UX-167 | Riley twice | Surviving tabs reorder. Reopen a parent, open three more children and close the parent. A prior child jumps ahead of the newer group. Preserve visible order through close and undo. |
| P2 | UX-155 | Alex, Casey, Riley and convert | Undo scope and wrapping. Close two quotes together. Show the number recoverable. Keep the action on one line, trim the title first and expose the shortcut when space allows. |
| P2 | UX-168 | Sam and replay | Borders vanish at fractional zoom. Magnify checklists to 150% and 170%. Right and bottom edges disappear on both boxes and controls. Preserve a pixel of paint on thin borders. |
| P2 | UX-169 | Heavy twice | Stale link preview. Shift-click a link into another window and return via the tab picker. A preview for the previous window can linger. Clear obsolete hover when a window loses focus. |
| P2 | UX-170 | Casey twice | Stale tab hover on recovery. Close the first tab, right-click its neighbor, Escape and reopen without moving the pointer. The displaced tab keeps its fill. Reevaluate the pointer target after reordering. |
| P2 | UX-34 | Jordan and earlier rounds | Ambiguous bookmark progress. Save from Bookmarks. The list counts a pending entry before confirmation. Label that state and provide a visible route to the saved entry. |
| P2 | UX-81 | Sam and Alex | Abbreviated Find filters. At 1000 pixels Aa and Word require interpretation. Show full labels when the query leaves room. |
| P2 | UX-171 | Sam | Unlocated search result. Clear the selection then return to Find. The count alone gives no indication of how to reach the match. Explain the Enter action. |
| P2 | UX-77 | Heavy and earlier rounds | Few tabs fit. Compare 24 invoices in both browsers. Classic shows five against Firefox's nine. Provide a denser layout without moving adjacent close targets. |
| P2 | UX-145 | Heavy and earlier rounds | Move selected tabs to a window. Transfer selected pages intact between windows, preserving running scripts and history. Each window currently uses a separate graphics context. |
| P3 | UX-165 | Detector and earlier rounds | Highlight survives dismissal. After Escape, the same yellow match remains visible during address editing. Distinguish ongoing search from ordinary text selection. |

### Round 21 · Keep every tab in reach

Open [the viewer](../../etc/classic/README.md) at `#ux/280`. Step through
the 21 new cases or use **Site results** and choose `round21`. Compare
`round20`, `round20-has` and `round21` on sites 12, 29 and 32.
The last two use relational selectors. The first two use the same binary.

#### Everyday use

| Severity | Finding | Result on the release desktop |
|---|---|---|
| High | UX-163 · Issuing a shortcut for the wrong tab | The [inactive menu](classic-review/workflows/280-r21.png) omits Ctrl+W. It remains on the active tab or a selection. Ctrl+W still acts on the active tab or selection. |
| High | UX-166 · Missing nested tabs | Twelve consecutive linked pages are now reachable, including [Jet at ten](classic-review/workflows/288-r21.png). The [previous build](classic-review/workflows/288-r20.png) wrapped to Atlas. |
| Medium | UX-167 · A surviving tab changes position | The first build still selected Elm after a second close. Preserving the positions of promoted children put [Birch first](classic-review/workflows/287-r21.png) through both cycles, as in Firefox. |
| Medium | UX-168 · Missing edges | The three rows of [boxes at 150%](classic-review/workflows/291-r21.png) went from 0 to 36 enclosed interiors, and 32 to 36 at 170%. The desktop check passed on both browsers. |
| Medium | UX-77, UX-155 · Crowded tabs | Seven titles fit at 1000 px, up from five, against nine in Firefox. The next pointer target stays fixed when a range is selected. Undo shows a batch count, a one-line action and a shortcut when space permits. |
| Medium | UX-34 · Save feedback | The sidebar no longer lists a pending bookmark as saved. The menu can still obscure part of the pending label. Clicking View bookmarks beside the star opened the saved entry. |
| Medium | UX-81, UX-171 · Find | Short queries show both filter names. A [cleared selection](classic-review/workflows/297-r21.png) offers Show match. Click and Enter both reached 1/1. Long queries still abbreviate the filters and clip the query. |

UX-169 remains under observation. Losing window focus clears the hover
target. A two-window picker replay returned to Atlas without an obsolete
preview on either version. UX-170 remains open. Birch kept its earlier
fill until pointer motion after undo. Test switching windows under a
real window manager as well as isolated XWayland.

#### Selectors, page layout and latency

The desktop web shell now enables `:has()`. In the
[grid fixture](../../etc/classic/relational-grid.html), removing and
replacing Hall gave 5, 4 and 5 separate positions on each of three trials
with the switch on, compared with 1, 1 and 1 when off. Both builds showed
this difference. The [Round 20 experiment](classic-review/observations-round20-has.tsv)
restored five IKEA tiles, the available width of GitLab's project panel
and the height of Vimeo's opening section. The 50 visits with this
switch had 47 driver captures, 45 focus, 31 scroll and 50 return
successes. On 48 paired loads the median fell from 1219.5 to 1068.5 ms.
The later run did not sustain that speed.

On a [2,000-row list](classic-review/selector-classes.tsv) unrelated
class changes now skip work on unchanged classes. The median of six
trial medians fell from 6.36 to 0.645 ms. Changing the matching sibling
class rose from 5.98 to 6.98 ms (WEB-30). Selecting an item took 0.635
then 0.625 ms. All 12 trials passed the style checks, including exact
class attribute order. Both binaries used the preference. Shared load
and separate desktop visits limit timing comparisons.

| 50 visits | Driver images | Focus | Scroll | Return | All three |
|---|---:|---:|---:|---:|---:|
| Original Classic | 39 | 34 | 24 | 39 | 24 |
| Round 20 | 45 | 44 | 32 | 49 | 32 |
| Round 21 | 45 | 45 | 31 | 49 | 31 |
| Firefox | 49 | 46 | 31 | 44 | 27 |

The 50 pairs used release `fa05d46965d6`. Only Classic tab ordering
changed afterward. npm received a verification page with no scrolling.
Reuters, Guardian, Reddit, Figma and Naver required separate desktop
captures. Firefox exceeded the memory limit at Guardian and AP.
Section and Back worked on 5/5 available Classic and 4/4 Firefox links.

Across 43 matched loads against Round 20 the median went from 1182
to 1207 ms. Response stayed at 14.4 ms on 48 pairs. Focus went from
4.5 to 4.1 ms on 44. Median peak process tree RSS across 50 visits
was 576 MiB for Classic and 1513.5 MiB for Firefox. Against the original,
paired load times fell from 1245 to 1170 ms (43 pairs) but driver
response rose from 11.6 to 12.6 ms (39) and reported RSS from 458.5
to 504.5 MiB (50). Responsiveness remains an open goal.

The [full visual ledger](classic-review/observations-round21.tsv)
records 18 similar, seven cosmetic, nine variants, seven gated, five
incomplete, two disruptive and two unusable comparisons. GitLab (12)
still puts the files below the fold and Discourse (24) serves a sparse
list. eBay (27) returned an error in Classic. Neither browser displayed
the Internet Archive search (35) or the Naver news grid (47). IKEA
(29) restored its tile layout but lacked a complete load timing.

#### Verification and revision

The final `./mach build --release` produced SHA-256 prefix `f9bcc3f4c2d4`.
Library tests passed 44 shell and three Servo cases. Four context
menu checks passed. Of 38 isolated accessibility tests, 37 returned
cleanly. The basic attribute role test printed PASS then exited 139.
All 12 fresh processes passed. Keep monitoring the shutdown crash.
The frontend, recovery and Find runs passed 229, 20 and 22 checks.
Desktop order, border pixels, selection, strip navigation, history,
editing, focus, links, reload, keyboard boundaries and AT-SPI passed.
[WPT results](measurement-notes.md#22-december-2026-borders-and-selector-changes)
show stable border and selector runs and variable iframe results.
Python lint and diff checks passed. Tidy still reports the existing
EyeDropper comments and EOF, licenses, duplicate crates and advisories.
Firefox displayed the review, workflow and website views.

On `origin/improvement/classic-daily-driver`, `8f6169fca4b` limits selector
work, `4a34b18a4fb` preserves edges, `d68ed9a5b08` updates the desktop
preference, `31d1f7619e0` changes Classic, `1203442d7eb` adds checks and
`bfac283f697` records the comparison. Live transfers (UX-145), spelling
(UX-164), hover, dismissed Find highlights (UX-165), the site gaps and
independent scoring remain open.

### Independent review of Round 21 · 1c3856d060c

Method: dual-agent (A: alex21, jordan21, sam21, riley21, casey21, heavy21, convert21 · B: detector21)

Verified `1c3856d060cf0880b2678f1f269cf44d0f028a98` on the feature branch.
Classic averaged **35.29/40** (247/7), up from 34.71.
Firefox averaged 34.00. All seven reached 32. This is the first
consecutive round with no new critical or major issue. The mean remains
below 36. All seven completed their own local workflows in fresh profiles
at 1000 × 740. The samples do not cover a full day or screen reader speech.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 3 4 4 3 3 3 4 4 4 3 | 35 | 34 | Reopened a report, recorded three builds and restored four tabs. Closing a group left the draft intact but its focus style disappeared. Ctrl+L and Escape restored it. |
| Jordan | 3 3 4 3 3 3 4 3 4 3 | 33 | 33 | Recovered an agenda after following a broken link, saved the room list and reopened it through a corrected search. Searching commands for save omitted bookmarking. The star filled before confirmation. |
| Sam | 3 4 3 3 3 4 3 4 3 3 | 33 | 34 | At 200% followed the third link, went Back and confirmed a bay by keyboard. Tab restarted at link one. Firefox continued at the checkbox. |
| Riley | 3 4 4 3 4 3 4 3 4 3 | 35 | 34 | Recovered the draft and caret after an inventory check and a failed link. The two tab titles made sense together, but Undo and the remaining tab hid their distinguishing words. |
| Casey | 4 4 4 4 4 4 4 3 4 4 | 39 | 36 | Restored a worksheet and its scroll position, forward history and answer by keyboard and pointer. The Undo title and shortcut ran too close together. |
| Heavy daily driver | 4 4 4 3 3 3 3 3 4 3 | 34 | 34 | Kept York checked while reviewing 24 surveys and pricing in another window. Seven titles looked alike. The picker lacked a visible scroll cue in this run. Moving a selection to another window remains unavailable. |
| Firefox convert | 4 4 4 4 4 3 4 3 4 4 | 38 | 33 | Compared two quotes, recorded the cheaper option and reopened the draft with the caret intact. Undo omitted the title after closing the first of three tabs. Inactive labels were harder to scan. |

The Impeccable detector flagged the 32 px address field again. The text
and controls had visible clearance. Its independent desktop test at
400–1000 px found that an unsuccessful filter moved the other filter
under the pointer at 1000 px. The first click produced zero matches
and the next enabled a second filter. No CDP or overlay was available.

Replays confirmed that Back kept the document but dropped link focus,
and that the bulk-close survivor retained its selection while
`document.hasFocus()` was false. Keyboard workarounds exist for both.
These are frequent, moderate problems. The 25-tab replay displayed
the missing scroll cue. The original captured frame still lacks it.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P2 | UX-170 | Casey R20 and engineering replay | Hover stays on a displaced row. Keep a pointer over a row and reorder the list without moving it. Update the hover state and the destination preview as the page moves. |
| P2 | UX-176 | Sam and replay | Back loses the link. Tab to link three, Enter, Alt+Left, then Tab. Resume at the next field and keep Ctrl+Home working. |
| P2 | UX-177 | Alex twice and replay | Batch close leaves focus in chrome. Type in tab one. Click tab two, Shift-click tab four and press Ctrl+W. Restore keyboard ownership to the surviving draft. |
| P2 | UX-178 | Detector | Find buttons move on a miss. Type a long phrase and toggle case twice at the same coordinate. The second click can toggle Whole words. Keep the filters and arrows fixed. |
| P2 | UX-172 | Heavy, Riley, convert and Casey | Tabs and Undo lose the useful word. Compare two reports with a common title and close one. Preserve the distinguishing ends. For a dense strip with a short shared prefix such as Site survey, expose the city name. Make the title and shortcut easier to scan. |
| P2 | UX-34 | Jordan and earlier rounds | Bookmark appears complete too early. Avoid a filled star before Save. Distinguish confirming and leaving the editor. Mark the open page in the filtered sidebar. |
| P2 | UX-173 | Jordan | Save misses bookmarks. Search commands for save. Show Bookmark this page as well as file download. |
| P2 | UX-145 | Heavy and earlier rounds | Move selected tabs to a window. Keep unsaved state and history when moving a set to another window. Each window currently paints its tabs in a separate graphics context. |
| P3 | UX-174 | Heavy once | Overflow cue can disappear. In the picker with 25 surveys the reviewer saw no indication of earlier tabs. The engineering repeat displayed More above. Update the cue after positioning the current row. |
| P3 | UX-175 | Riley | Redundant Find prompt. The empty field repeats Find next to Find in page. Use the space for a useful hint. |

### Round 22 · Return to the work in progress

Start at [Back and Tab](classic-review/index.html#ux/301). Use the
arrow keys for 27 new steps. **F** compares the same step with Firefox
where available. Choose `round22` in **Site results** for all 50 pairs.

#### Everyday use

| Priority | Finding | Desktop result |
|---|---|---|
| P2 | UX-176 · Back loses keyboard position | Follow Supplies, the third link. Back used to return focus to the document, and Tab went to [Office rent](classic-review/workflows/302-r21.png). Now it resumes at [Reviewed](classic-review/workflows/302-r22.png) as in Firefox. Ctrl+Home on the link still starts Tab at the top. This covers a live document. |
| P2 | UX-177 · Closing a selection strands the keyboard | The surviving [draft](classic-review/workflows/305-r22.png) owns focus. Inserting n at position two changed asd to asnd. Ctrl+Shift+T restored the three other tabs in order. The old build required Ctrl+L and Escape to type again. |
| P2 | UX-178 · Moving Find controls | On a 1000 px window, switching on Match case caused a miss. Clicking the same point again used to [enable Whole words](classic-review/workflows/322-r21.png). It now [restores four matches](classic-review/workflows/322-r22.png). Match case starts at a different coordinate in each build. Neither click pair moved. |
| P2 | UX-170 · The wrong row stays highlighted | Reverse two rows with the pointer still. The [old engine](classic-review/workflows/309-r21.png) marked the lower link. The [new engine](classic-review/workflows/309-r22.png) marks the upper one and reverses on undo. The Birch tab no longer looks selected after leaving the strip. |
| P2 | UX-172 · Similar titles obscure what closed | The [survivor and Undo](classic-review/workflows/316-r22.png) keep Warehouse and Handoff visible. In [25 surveys](classic-review/workflows/313-r22.png) the city precedes the shared suffix. Some cities still truncate. |
| P2 | UX-34 and UX-173 · Saving a page | Searching commands for save finds both bookmarks and HTML download. [The outline star](classic-review/workflows/324-r22.png) remains pending until confirmation. The sidebar highlights the current page. Firefox fills its star while its dialog is open. |
| P3 | UX-174 and UX-175 · Prompts | Tab search checks the first row's position as well as the scroll offset. Both replays displayed More above. The initial missing cue remains intermittent. Empty Find now suggests searching the page or repeating the last search. |

#### What changed under the pointer

A layout refresh now compares the target under the last mouse position
with the previous one. It updates the hover chain before listeners run
and stops it at a top-layer dialog or popover. Removing the target leaves
the nearest remaining ancestor in place. Neither F2 nor F4 caused a
movement event in either browser. Classic interleaves mouse exit before
pointer entry. Firefox sends both pointer events first.

The first two pointer runs exposed an ordering regression. Removing a
capturing element during gotpointercapture allowed a refresh to deliver
pointerout and pointerover ahead of lostpointercapture. A disconnected
capture now keeps its place until the input handler releases it.

#### Website results

| 50 visits | Driver images | Focus | Scroll | Return | All three |
|---|---:|---:|---:|---:|---:|
| Original Classic | 39 | 34 | 24 | 39 | 24 |
| Round 21 | 45 | 45 | 31 | 49 | 31 |
| Round 22 | 46 | 42 | 28 | 47 | 28 |
| Firefox | 49 | 43 | 32 | 45 | 27 |

The [visual ledger](classic-review/observations-round22.tsv) records
18 similar, seven cosmetic, seven variants, eight gated, seven incomplete,
one disruptive and two unusable pairs. Compare GitLab (12) for the
stacked file table, eBay (27) for the error response and the Internet
Archive (35) for missing search and collections. Naver (47) displayed
news in both browsers this time. Firefox was blank at Python and Baidu
and exceeded 4096 MiB at AP. On each browser all five available section
links scrolled and returned. No account, checkout or video playback was tested.

Classic release `810a15aa0b32` supplied the full pass. It preceded the
disconnected capture fix and two changes preserving Chromeless labels
and sidebar behavior. Separate desktop images for Python, the Guardian,
Reddit and Amazon leave the original driver failures intact. The three
lost task completions from Round 21 were Python (navigation timeout),
the Guardian (crash) and Amazon (focus timeout).

On 42 common loads with Round 21 the median changed from 1188.5 to
1206 ms. Driver response went from 13.3 to 16.5 ms (46). In-page work
remained 7.5 ms and focus alone went from 4.0 to 3.9 ms (42). Median
peak process tree RSS for 50 visits was 556 MiB in Classic and 1504.5
in Firefox. Compared with the original on matched visits, load took
1245 then 1195 ms (43), response 11.4 then 15.1 ms (38) and reported
RSS 458.5 then 491.5 MiB (48). These are shared-machine measurements
of changing content. Driver response still falls short of the goal.

**WEB-31 · Guardian crash during the first pass.** Site 19 stopped
in `document.rs` at the check for script or layout on an unstable DOM,
then received signal 11. Run site 19 with `RUST_BACKTRACE=1` and
`--sections --memory-limit-mib 4096`. The crash did not recur in
two driver captures per build, two visits without capture or the new
release replay. The original log has no stack. Attribution is open.

**WEB-32 · The driver can queue focus behind a screenshot.** The
[separate replays](classic-review/round22-replays.tsv) of site 19
record 4029.6–4067.8 ms for the next command after four six-second
capture timeouts, including 15.9–22.7 ms measured inside the page.
The driver waits up to ten seconds for capture. Omitting the screenshot
in fresh profiles gave 31.7 and 38.3 ms respectively. The [reproduction
steps](../../etc/classic/README.md) keep this separate from scoring.
All three sites passed focus, scroll and return on the final release
replay. The Guardian and Amazon still missed the screenshot deadline.

#### Time to switch tabs

Open `#timing` and look for **replay 22**. Each release switched 100
times then repeated the run in reverse build order. The initial Classic
binary was `b33dd26be210`, distinct from the older website reference.

| Build | Median ms, first and second | p95 ms | Slowest ms |
|---|---:|---:|---:|
| Initial Classic | 16.06 / 15.85 | 20.29 / 20.50 | 27.45 |
| Round 21 | 17.02 / 17.34 | 23.20 / 23.47 | 26.48 |
| Round 22 | 16.86 / 16.95 | 21.84 / 23.53 | 48.87 |
| Firefox | 31.98 / 32.08 | 40.20 / 40.56 | 45.04 |

All 800 switches reached the expected page. Round 22 was a little
quicker at the median than Round 21, slower than the first Classic
build, and had the slowest single switch. The [measurements](classic-review/tab-switch.tsv)
include four untimed warm-ups per run. Build and regression jobs
overlapped part of the replay. Do not interpret sub-millisecond
differences as a reliable improvement.

#### Verification and revision

The final `./mach build --release` took 3m53s and produced SHA-256
prefix `97c3f1d39c19`. All 44 shell and three Servo library tests,
38 isolated accessibility and four context menu tests passed. The
frontend, recovery and Find suites passed 236, 20 and 22 checks.
All 12 desktop runs passed, including both new checks, and the separate
AT-SPI run confirmed paragraph reading, insertion events and activation.
The [conformance run](measurement-notes.md#22-december-2026-stationary-hover-and-history-focus)
improved 32 of 371 hover and pointer outcomes. The Back test passed
four times. One variable iframe outcome improved in the 320-file run.
All 4,552 outcomes of the 363-file regression selection matched, including
the existing unexpected `scrollTo-zoom.html` result. The harness reported
three leaked semaphores at shutdown. Firefox displayed the review,
new workflows and site comparison. Python lint and diff checks passed.
Tidy still reports existing EyeDropper comments, a WebIDL file ending,
dependency licenses, duplicate crates and advisories. Builds mounted
the committed copy of `components/script/coop.rs` to keep an unrelated
local edit out of the binary and the branch.

On `origin/improvement/classic-daily-driver`, `26b295e1208` changes
history and mouse behavior, `6543f5275cd` changes Classic, `af243e3be18`
adds checks, `d5d72b62603` updates expectations and `b5401609a53` adds
the comparisons. Remaining work includes transfers between windows
(UX-145), spelling (UX-164), recovery after clearing Find (UX-165),
the site failures and the next independent review.

### Independent review of Round 22 · 71c6e41f058

Method: dual-agent (A: alex22, jordan22, sam22, riley22, casey22, heavy22, convert22 · B: detector22)

Verified `71c6e41f058c394ae7b7356e8c735be7e71ad7db` on the feature branch.
Classic averaged **35.00/40** (245/7) after 35.29.
Firefox averaged 33.86. All seven reached 32. The Firefox convert found a new major issue twice. The clean streak returns to zero.
The mean is still below 36. The reviewers used separate 1000 × 740
Linux desktop sessions, local tasks and fresh profiles. They did not
assess a full working day, network forms or screen reader speech.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 3 4 3 3 3 4 4 4 3 3 | 34 | 35 | Read two job records in background tabs and entered 714. Closing the completed form and undoing restored 714 and focus twice. The input-driven Ready for dispatch message vanished. Firefox restored it. |
| Jordan | 3 4 4 3 3 3 4 3 4 3 | 34 | 34 | Recovered an obsolete link, bookmarked the new guide, corrected a typo, recovered the deadline and went Back. The tooltip hid the deadline after opening the bookmark. Sidebar Edit opened a menu at the far side of the screen, and View bookmarks silently kept the edited name. |
| Sam | 4 4 4 3 3 3 4 3 3 4 | 35 | 31 | Corrected docks to dock at 150%, read the deadline, resumed at a nearby link and confirmed the shipment with the keyboard. Back restored focus and zoom. Tabbing into the sidebar button at 180% dismissed Find. Controls remained small even at 200%. |
| Riley | 3 4 4 3 4 4 4 3 4 4 | 37 | 34 | Compared similar reports, corrected a typo, recovered from a broken link, finished and reopened a draft. Scroll and caret survived. The North tab tooltip kept showing its address above the memo after Ctrl+1. |
| Casey | 3 4 4 3 3 4 4 3 4 3 | 35 | 34 | Recovered a travel request by keyboard and pointer. Both browsers kept values, checkbox and scroll. Classic retained focus. A parked tab tooltip obscured the selected address twice after Ctrl+L. A 22 px checkbox looked closer to 14 px. |
| Heavy daily driver | 4 4 4 4 4 3 3 3 4 4 | 37 | 33 | Reviewed 24 changes with the duty roster in a second window, searched for Logs, closed three tabs and recovered them in order. Selecting Logs hid the description behind the close button. There was no move-to-window action. |
| Firefox convert | 3 4 3 3 2 4 4 4 2 4 | 33 | 36 | Compared two printer quotes, returned to the purchase note and entered the qualifying amount. Both keyboard and pointer undo returned the right tab but reset the input to its initial value. Firefox retained the note. Retyped it to finish. |

The Impeccable detector's single padding warning again concerned
the 32 px address field. The screenshot showed eight clear pixels
on each side vertically. The independent visual check found that the
new Find controls stayed still on a filtered miss and the Save row
hid the end of a long filename. No CDP, live overlay or console
inspection was available. Three separate workflows exposed the same
obstruction. A tooltip can outlive the action that made it useful.

| Priority | ID | Reports | Action |
|---|---|---|---|
| P1 | UX-188 | Firefox convert twice | Undo silently loses changes to the purchase note. Edit the purchase note with two quote tabs open. Close it with Ctrl+W or middle-click. Reopen it with the shortcut or Undo. Both recoveries show the original text. Firefox kept the edits. |
| P2 | UX-179 | Jordan, Casey twice, Riley and replay | Hints cover the next task. Dismiss a tooltip after opening a bookmark, switching tabs or focusing the address bar. Keep it hidden until new pointer movement or a deliberate keyboard focus change. |
| P2 | UX-185 | Alex twice | Validation goes missing on undo. After reopening a dispatch form the correct value and caret came back. The text driven by its input handler did not. Check the restoration events without causing duplicate side effects. |
| P2 | UX-182 | Sam at 180% and replay at 150% | Find closes on Tab. Keep a search in progress when moving beyond its filters through the toolbar. At 150% Tab seven focused the sidebar button and discarded the visible search. |
| P2 | UX-180 | Jordan and replay | Editing a bookmark moves across the window. Anchor the Edit menu by the sidebar button that opened it. Keep the star menu at the star. |
| P2 | UX-181 | Jordan | Viewing bookmarks commits the edit. Make View bookmarks describe the save when it also confirms a changed title. |
| P2 | UX-184 | Heavy | The active tab loses its subject. At 25 tabs the close control crowds out Logs in 721 · Logs. Keep the first useful word in view without moving close targets. |
| P2 | UX-145 | Heavy and earlier rounds | Send live tabs to another window. Preserve unsaved work and running scripts across the two windows' separate rendering contexts. |
| P2 | UX-183 | Sam | Small controls at high page zoom. At 200% the search count and controls still have their original size. Make browser controls independently scalable. |
| P3 | UX-186 | Detector | The end of the filename disappears. Keep the distinguishing filename suffix in the Save bookmark row before the Enter hint. |
| P3 | UX-187 | Sam | No matches offers little guidance. Offer a way to shorten a search or revisit active filters. Clear filters already appears on a filtered miss. |
| P3 | WEB-34 | Casey | Checkbox size needs verification. Measure the painted size of a 22 px checkbox inside an input rule with 6 px padding and compare with Firefox. |

The post-push `./mach build --release` was byte-identical to the reviewed
build (`97c3f1d39c19`). A fresh combined run on three workers included
all 363 regression IDs, 82 pointer and hover IDs and the history focus
test. All 4,925 outcomes matched the separate runs. The warnings from
`pointerevent_click_during_parent_capture.html` reflect mismatches
with the stored expectations. Repeating all five variants eight times
per build produced 432 passing subtests of 544 on each. On the mouse
path pointerup can go to the parent while mouseup and click still go to
the original child (WEB-33). A canceled pointerdown can still produce
a compatibility mouse event. These are older failures.

The [post-push 50-site comparison](classic-review/observations-round22-post.tsv)
uses `round22-post` in the viewer. It records 20 similar, seven cosmetic,
eight variants, eight gated, four incomplete, one disruptive and two
unusable pairs. The Guardian crash did not recur. Python, the Guardian,
Mastodon and Amazon completed all three probes this time. The sites
varied between visits, including empty Firefox captures. Five Classic
screenshots timed out. See the separate desktop frames for sites 19,
21, 26, 34 and 43. Firefox exceeded 4096 MiB on AP.

| 50 visits | Driver images | Focus | Scroll | Return | All three | Median peak MiB |
|---|---:|---:|---:|---:|---:|---:|
| Classic | 45 | 45 | 32 | 50 | 32 | 572.5 |
| Firefox | 49 | 44 | 31 | 45 | 27 | 1492.5 |

Section navigation and Back succeeded at all five available links in
each browser. Against the original 24 full tasks, Classic reached 32.
On matched sites the median load went from 1245 to 1238 ms (45 pairs)
with only 20 individual sites faster. Response went from 11.6 to 12.0 ms
(39) and reported memory from 458.5 to 491 MiB (50). Compared with
the first Round 22 pass, matched loads went from 1217 to 1269 ms (45)
and response from 16.4 to 12.0 ms (47). The timing changes across these
two passes illustrate why a single run cannot establish a speedup.

### Round 23 · Keep edits through Undo

Open [the purchase note](classic-review/index.html#ux/328) to compare
the same request just after Ctrl+Shift+T. The left field has the default.
The right field contains the edited quote, with the caret before the last
digit. Use **F** to compare Firefox. The next 22 steps cover the draft,
pointer capture, Find, bookmarks and tabs. The [site comparison](classic-review/index.html#sites/round23/visual)
opens the list of visible problems.

#### What changed for the reviewer

| Priority | ID | Observed result |
|---|---|---|
| P1 | UX-188 · Edited text lost on Undo | Enter elm 270 after Office printer. Open two quotes in the background. Close the draft with Ctrl+W, undo, middle-click it closed and undo again. Both recoveries and reload kept the edited value and position 21. Typing a produced 27a0. The original build lost the edit. Firefox kept the value without that caret. |
| P2 | UX-185 · Missing feedback | Still open. [Before closing](classic-review/workflows/329-r23.png) the purchase form says Within budget. Firefox fired one trusted input event on Undo and the message came back. Classic restored the value without dispatching an edit. A new keystroke refreshed the validation. No automatic form submission or synthetic input was added. |
| P2 | UX-179 · Hints over the next task | A [hover](classic-review/workflows/345-r23.png) still reveals the destination. After [opening the bookmark](classic-review/workflows/346-r23.png) no stale label covers the page. Ctrl+L also [dismisses a tab hint](classic-review/workflows/350-r23.png) with the pointer still. Keyboard focus continues to show hints. |
| P2 | UX-182 and UX-165 · Leaving Find | At 150% page zoom [Tab seven](classic-review/index.html#ux/339) reached the sidebar button with the same query and count. Tab eight reached Menu. Escape leaves a [normal selection](classic-review/index.html#ux/334), ready to copy. A second Escape clears it. Reopening inspects it without moving the page. Enter advances with the active yellow highlight. Browser UI scaling remains open (UX-183). |
| P2 | UX-180 and UX-181 · Editing from Bookmarks | Edit bookmark now [opens beside the row](classic-review/index.html#ux/344) in the sidebar. The second action explicitly says Save and view bookmarks for new or changed names. Unchanged saved titles still offer View bookmarks. |
| P2 | UX-184 · Losing the title | [Alt+9](classic-review/index.html#ux/347) selects the last of 13 tabs. The active tab reads 721 · Logs in full. Only the generic page outline drops out on the tiled strip. Close controls retain their positions and size. |
| P3 | UX-186 and UX-187 · Recovery cues | [A long path](classic-review/index.html#ux/343) keeps the filename suffix. After [a miss](classic-review/index.html#ux/342), Edit search selects the failed query. Clear filters still takes priority for filtered misses. |

The prior eligibility check skipped all prefilled single-line editors.
Identified text and search controls can now retain changes and deliberate
deletions within the existing shared 16,384-code-unit budget. Restoration
checks the URL, identity, original default, new value, opt-outs and focus.
Anonymous prefilled inputs stay excluded. Dynamic forms can still lose
state. See the [field policy](shell-api.md) and [desktop reproduction](../../etc/classic/README.md).

#### Clicks on controls inside controls

WEB-33 is fixed for the measured mouse cases. [Click Compare](classic-review/index.html#ux/332).
The outer row takes capture on pointerdown. During release the old engine
sent pointerup to the row but mouseup and click to the inner button.
It also dispatched mouse events after a cancelled pointerdown. The
new engine retains the capture target until the click and suppresses
compatibility events through the last button release. A subsequent click
again delivers the complete sequence. The five parent capture variants
improved from 54 to 62 of 68 assertions. All six remaining failures
involve touch. The separate sibling and chorded-button cases still
have gaps.

#### Fifty websites

| Browser | Driver images | Focus | Scroll down | Return check | All three | Median peak RSS |
|---|---:|---:|---:|---:|---:|---:|
| Classic | 45 | 45 | 31 | 49 | 31 | 558 MiB |
| Firefox | 49 | 46 | 35 | 45 | 30 | 1531.5 MiB |

Both browsers followed and returned from all five distant section links
found by the probe. The [visual ledger](classic-review/observations-round23.tsv)
has 18 similar pairs, seven cosmetic differences, ten content variants,
six gates, four incomplete pages, two disruptive differences and three
unusable pages. GitLab (12) stacks project details over files. Discourse
(24) lacks its sidebar and category layout. Internet Archive (35) lacks
search and collections. Mastodon (23) showed a connection error and
spinner. eBay (27) returned an error. AP (20) exceeded 4096 MiB in
Firefox. Separate Classic desktop captures for Reuters, the Guardian,
Reddit, Amazon and Figma leave driver results untouched. No login,
checkout or video playback was attempted.

Classic gained seven completed tasks from the original 24. Relative
to the previous 32, Reuters gained a completion and the Guardian and
Mastodon lost one each. Matched median loads changed from 1264.5 to
1176.5 ms against the original (46 sites, 21 faster), response from
11.6 to 11.2 ms (39, 23 faster) and reported RSS from 457 to 477 MiB
(49, six lower). Compared with Round 22 after push, loads went from
1269 to 1191 ms (47), response from 12.0 to 12.5 ms (49), in-page work
stayed at 6.7 ms (44), focus went from 4.4 to 4.0 ms (44) and RSS from
490 to 477 MiB (49). Traffic, changing pages and concurrent jobs affect
these medians. The response and memory targets still need work.

**WEB-31 and WEB-32 remain open.** The Guardian stopped on the
unstable DOM assertion at `components/script/dom/document/document.rs:4922`,
then received signal 11. The same fault occurred in Round 22.
[Four extra trials](classic-review/round23-replays.tsv) with
`RUST_BACKTRACE=full` alternating the two builds reached focus, scroll
and return. None reproduced the crash. All four screenshot requests
timed out around six seconds and the following command took another
4037–4070 ms, including 17–27 ms of in-page work. Keep the original
crash in the cohort. The root cause is still unknown.

#### Verification and revision

Two release builds produced SHA-256 prefix `c96303a395bc` in 3m47s and
18.64s. All 44 shell and three Servo tests, 38 isolated accessibility
and four context menu tests passed. The frontend, field recovery and
Find suites passed 241, 29 and 22 checks. Fourteen desktop modes and
the separate AT-SPI run passed. The [WPT measurements](measurement-notes.md#22-december-2026-mouse-release-and-pointer-capture)
include 11 repeatable gains, one variable iframe improvement and
no new failing outcomes. Existing failures and three leaked semaphores
at regression harness shutdown remain. Firefox opened the review, the
portable comparison of purchase notes and the live site ledger.
Python lint, formatting and diff checks passed. Tidy still reports
existing EyeDropper comments and file ending, dependency licenses,
duplicates and advisories. The release and library builds mounted the
committed `components/script/coop.rs` to exclude an unrelated local edit.

On `origin/improvement/classic-daily-driver`, `814296ca9fb` changes
pointer dispatch and Find selection, `d6bef4dbc09` changes the shell,
`76fb2fff0bb` adds tests, `3dade3d5164` removes resolved expectations
and `dba0202a64f` adds the graphical comparison. UX-145, UX-183,
UX-185, WEB-31, WEB-32, touch capture and several site gaps remain.

### Independent review of Round 23 · cc7c473d791

Method: dual-agent (A: alex23, jordan23, sam23, riley23, casey23, heavy23, convert23 · B: detector23)

Verified `cc7c473d791748cf070c8f71c392a321ae92a41a` on the feature branch.
Classic averaged **35.57/40** (249/7) after 35.00.
Firefox averaged 33.43. All seven reached 32. The average improved by 0.57 and remains below 36. No new critical or major issue surfaced. This is the first clean round since Round 22. Reviewers used isolated 1000 × 740 Linux desktops and local data. This does not establish restart persistence, speech output or full-day use.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 3 3 3 4 4 4 3 | 36 | 33 | Compared two price lists, found the 500-card Mint quote, recorded Elm’s $124 bid against Oak’s $144 and recovered the draft and caret. Shift-clicking another tab selected the address and Page Down stopped working three times. Firefox kept page focus. |
| Jordan | 3 4 4 3 3 3 4 3 4 3 | 34 | 33 | Recovered a broken guide, found room 403, renamed and retrieved a bookmark and returned to the checked task. Clicking a link while saving hid the confirmation. The field resembled an address. Firefox auto-saved during reading. |
| Sam | 3 4 4 3 3 4 3 3 4 4 | 35 | 32 | At 200% used the keyboard to correct marx to mark, read room 23, go Back, enter 23 and check Ready. Both restored link focus. Classic kept zoom. Space on Match case lost the focus ring and changed the next Tab stop. |
| Riley | 4 3 4 3 3 3 4 3 4 4 | 35 | 34 | Recovered a missing attachment, opened the valid proof in a new tab and preserved hold proof 8 through undo and reload. Classic restored the caret. The address and hover label were encoded. Both failed and working links appeared visited. |
| Casey | 4 4 4 3 4 3 4 3 4 4 | 37 | 34 | Recovered door 7 and Packed twice, added 1345 and reached Ready for handoff. Undo restored the caret. Both reset temporary validation. Firefox previewed the draft. Classic used different labels for the same action. |
| Heavy daily driver | 3 4 4 4 3 3 4 3 4 4 | 36 | 34 | Opened 24 stories, searched for rail, compared a style guide in a second window and recovered the article and caret. Classic listed all 26 tabs by window. Scrolling hid the active tab without a cue, and the close button cut into similar titles. |
| Firefox convert | 4 4 4 3 4 3 4 3 4 3 | 36 | 34 | Found the £450 weekend rate, copied its URL to the draft and recovered the text and caret twice. Filtering Commands still offered Backspace to go back, omitted Find next and showed two highlighted commands. |

The independent static detector flagged the vertical padding in the address field at line 721. Running Classic showed centered text clear of both edges in the address, Find and naming modes. A separate visual check found identical truncated month names in the bookmark list. Hints disclosed the titles. A February search still hid the suffix. The detector had no CDP connection, console or overlay.

#### Next priorities

| Priority | ID | Reported by | Problem and action |
|---|---|---|---|
| P2 | UX-189 | Alex three times and replay | Selecting tabs takes the keyboard. Shift-click a tab after searching a price list. Page Down leaves the page at 506 px. Preserve content focus while keeping explicit address edits and selected-tab shortcuts. |
| P2 | UX-190 | Sam twice and replay | Space leaves Match case. Reach Match case with Tab. Space returns focus to the query, where a second Space edits the text. Keep focus on the toggle so Tab advances to Whole words. |
| P2 | UX-191 | Jordan and replay | A save receipt vanishes on navigation. Click a link while confirming a bookmark. Identify the saved page briefly after navigation in the same tab. |
| P2 | UX-192 | Jordan | Naming looks like changing the address. Distinguish the name field and expose more of the destination while naming a bookmark. |
| P2 | UX-193 | Jordan | Help is hard to find. Offer an explicit route to everyday instructions in the main menu. |
| P2 | UX-201 | Firefox convert | Backspace hint is wrong. After typing find into Commands, Backspace removes the last letter. Reserve the back hint for an empty query. |
| P2 | UX-202 | Firefox convert | Find next is missing in Commands. Search for find. Show Find next and previous with their working shortcuts. |
| P2 | UX-203 | Detector | Two bookmarks look identical. Keep January and February visible when long bookmark titles share the same prefix. Filtering should expose the text matched. |
| P2 | UX-194 | Heavy | The active tab disappears off the edge. Scroll the strip to the far end with the first tab active. Show which arrow leads back to it. |
| P2 | UX-184 | Heavy | Similar titles still truncate. The short numeric titles fit. In 25 longer Review titles the topic still disappears when the close button shows. |
| P2 | UX-195 | Riley and replay | Encoded filenames are hard to recognize. Review São Vicente in the hover cue, address and error page. Keep delimiters and unsafe characters unambiguous and preserve the actual URL. |
| P2 | UX-196 | Riley and replay | A broken link looks visited. A missing local proof and a successfully opened one have the same cue. Verify completion without exposing history to the page. |
| P2 | WEB-34 | Casey in Round 22 and replay | Checkbox width is clamped to 14 px. On the shipping form, compare widths of 11, 22 and 32 px. Classic sizes all three at 14. Radio rings stay 14 px inside enlarged controls. |
| P2 | UX-197 | Casey | Hover gives no preview of a draft. Consider an optional preview of the tab on sustained hover. Account for sensitive content, screen space and capture cost. |
| P3 | UX-198 | Riley and Casey | Close recovery labels disagree. The strip offers Undo close. The menu offers Reopen closed tab. Separate the action from the title and unify the wording. |
| P3 | UX-199 | Jordan | Duplicate bookmark instructions. Keep the click-away explanation in the footer and avoid repeating Enter and Esc on the rows. |
| P3 | UX-200 | Casey | Back is too faint. Compare Back with disabled Forward after jumping to another section. |
| P3 | UX-204 | Firefox convert | Commands has two highlights. Opening the panel under a stationary pointer should leave one selected action. Group related commands for scanning. |

The second release build after the push produced the same SHA-256
prefix `c96303a395bc`. All 502 pointer and hover outcomes matched
the first run. No changes to expectations followed this verification.

The [second comparison](classic-review/observations-round23-post.tsv)
covers all 50 sites again on the pushed release. Choose `round23-post`
in the viewer. I found 19 similar pairs, six cosmetic differences, 11
variants, six incomplete pages, four gates, two disruptive differences
and two unusable pages. The Guardian remained up but the screenshot
timed out. Sites 19, 20, 21, 26, 32, 34 and 43 have separate desktop
frames. Classic also timed out on AP focus. Firefox exceeded the memory
ceiling at AP. All five available section links scrolled and returned
in both browsers.

| Browser | Driver images | Focus | Scroll | Return | All three | Median peak MiB |
|---|---:|---:|---:|---:|---:|---:|
| Classic | 43 | 44 | 33 | 49 | 33 | 566 |
| Firefox | 49 | 46 | 35 | 46 | 31 | 1550.5 |

npm, the Guardian and Mastodon gained full tasks. Reuters returned
to a gate. Against the first Round 23 pass the common median load
increased from 1176.5 to 1350 ms (44) and response from 12.8 to 13.5 ms
(48). In-page work fell from 7.3 to 6.2 ms and focus from 4.1 to
3.8 ms (43 each). Compared with the original, Classic completed nine
more tasks. On matched sites load went from 1231.5 to 1276 ms (42),
response from 11.6 to 12.1 ms (39) and RSS from 458.5 to 500 MiB (50).
The two passes disagree on the direction of the timing change. Faster
browsing across the whole cohort remains unverified.

### Round 24 · Keep the keyboard with the task

Compare the [customer name field](classic-review/index.html#ux/351),
[delivery choices](classic-review/index.html#ux/353) and
[selecting tabs](classic-review/index.html#ux/359). The starting point
was the seven independent reviews of `cc7c473d791`. They found 18
remaining concerns. Checking those reports uncovered a more serious
failure on forms. The 16 label tests gave both releases full marks,
yet Classic left the field blank when someone clicked its label before
typing. We treated that as a P1 and kept the earlier scores intact.

#### Priorities and evidence

Ranked by how severely a failure interrupts a task, how often the
action comes up and how many workflows it affects.

| Priority | Issue | Reproduction and result |
|---|---|---|
| P1 | WEB-35 · Focus after activating a label | Click **Customer name**, then type `elm`. The old build kept focus on the page. The field now receives all three letters. Click **Paper copy** and press Space to clear it. Disabled and canceled controls stayed unchecked and the link inside the final label reached its fragment. |
| P2 | UX-189 · Keyboard after selecting tabs | [Find Mint in Oak](classic-review/index.html#ux/358), then Shift-click Elm. Page Down previously stayed at 506 px. It now advances to 1,012 with focus still in Oak. Ctrl+W closes both selected tabs and leaves the index. Firefox also advanced and closed both. |
| P2 | UX-190 · Find filters | [Press Space twice](classic-review/index.html#ux/362) on Match case. The query stays `west`. Four matches return and Tab reaches Whole words. Firefox’s toolbar has a different tab order. |
| P2 | WEB-36 · Radio navigation | Select the first label, then press Down twice across a long list. The clipped radio now scrolls into view. The second choice stayed visible without scrolling. Down and Up wrapped both ways. Firefox reached the same four states. |
| P2 | WEB-34 · Control sizes | [Compare six columns](classic-review/index.html#ux/355). An 11 px checkbox, 22 px control with padding and 32 px control used to be 14 px wide. Each now has its specified size. Clicking near the edge and pressing Space toggled the same checkbox. The Office option cleared Home. |
| P2 | UX-191, 192 and 199 · Bookmark confirmation | [Click Oak while naming the index](classic-review/index.html#ux/365). The brief receipt identifies “Business cards” on the next page. A different tab clears it. The name field is labeled, the destination is shown alongside Save and the footer explains click-away saving. |
| P2 | UX-203 · Identical bookmark rows | [Search for feb](classic-review/index.html#ux/368). January and February are visible before filtering. February stays visible afterward. Hover and the accessible name keep the full committee title. In this Firefox replay Ctrl+B opened the folder tree and the same keystrokes did not filter it. |
| P2 | UX-184 and 194 · Crowded tabs | [Open 24 background stories](classic-review/index.html#ux/369). Classic shows the topics and marks the arrow toward the active tab. Firefox showed repeated “Review” prefixes. The cue is directional, with no preview. |
| P2 | UX-193, 201, 202 and 204 · Shortcut discovery | [Open Help and shortcuts](classic-review/index.html#ux/378), type `find`, press Backspace and restore the last letter. The hint now describes Escape. Find next and previous show their shortcuts. Down then Enter advanced from stop one to stop two. The panel offers grouped actions, with limited guidance for new users. |
| P2 | UX-195 · Local names | [Open the missing proof](classic-review/index.html#ux/374). The hover and resting address now read São Vicente 1.html. Ctrl+L selects the exact URL. Tests cover escaped delimiters, invisible characters and malformed bytes. |
| P3 | UX-198 and 200 · Navigation cues | [Close a story](classic-review/index.html#ux/372). The strip and menu use Reopen. The shortcut stays visible and the title appears when there is room. Enabled Back and Forward use stronger strokes. |

**Still open.** WEB-37 covers custom checkbox and radio paint. Compare the
last columns of Shipping choices with Firefox. The rectangular check
stretches and author-styled controls retain marks. Accent colors also
differ. UX-196 remains visible in [the second proof](classic-review/index.html#ux/376).
The missing link and the successful one both look visited. Classic marks
the activated anchor before the navigation result arrives. Any correction
must stay local to that source link and preserve the privacy checks.
UX-197 needs a design for previews that protects private content. The
recovery limitation in UX-185 and the six touch-capture failures from
WEB-33 remain. Chromeless has no new layout or interaction model.

#### Websites and responsiveness

[Compare all 50 visits](classic-review/index.html#sites/round24/visual)
or [open the timings without screenshots](classic-review/index.html#response).
These are desktop software-rendering samples with other work on the
machine. Each column includes failures. The probes check for a focusable
element, scrolling and a history return. Short documents, different
feeds and gates affect those counts. They do not establish that a human
could complete a purchase or watch a video.

| Visual pass | Focus | Scroll | Return | All three | Driver images | Median load | Median response | Median peak tree RSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Original Classic | 34 | 24 | 39 | 24 | 39 | 1265 ms | 11.6 ms | — |
| Round 23 after push | 44 | 33 | 49 | 33 | 43 | 1403 ms | 14.8 ms | 566 MiB |
| Round 24 | 44 | 33 | 49 | 33 | 45 | 1276 ms | 13.8 ms | 574 MiB |
| Firefox 162.0.2 alongside Round 24 | 45 | 32 | 45 | 28 | 49 | 1048 ms | 18.6 ms | 1523 MiB |

Across sites with a measurement in both the original and Round 24,
median load fell from 1,284 to 1,181 ms (45 sites). Response rose
from 11.6 to 12.9 ms (39) and current RSS rose from 460 to 512 MiB
(49). Against Round 23 the median measured page work fell from 6.8
to 5.5 ms across 44 sites and focus from 4.0 to 3.0 ms. Neither
comparison establishes a general speedup.

A second experiment omitted the screenshot command on the initial
Classic release (`b33dd26be210`, distinct from the original website
binary `1fb5bacbba72`) and the new build. It ran Firefox alongside
each. [All 200 visits](classic-review/interaction.tsv) retain errors.
Classic went from 41 to 44 sites with focus, 30 to 33 with scroll
and 47 to 49 successful returns. On matched sites its median response
rose from 5.7 to 10.4 ms (47). Firefox also slowed from 10.1 to
17.3 ms (49). Classic load rose from 959 to 1,101 ms (41), Firefox
from 884 to 1,046 ms (48). Scripts can run sooner without capture.
Treat the unfavorable changes as a reason to repeat under controlled
load.

**Rendering and stalls.** Reviewing all 50 pairs yielded 18 similar,
12 variants, six cosmetic differences, five gates, five incomplete,
two disruptive and two unusable cases. Five Classic images are labeled
separate desktop visits. AP exceeded Firefox's 4,096 MiB limit and
again exceeded 6,144 MiB on a separate diagnostic. Classic timed out
getting the document state both times. [Keep both failures](classic-review/round24-replays.tsv).
The Guardian did not reproduce the WEB-31 crash in four alternating
replays or the new pass. WEB-32 persisted. A six-second capture timeout
was followed by a four-second response even though the page probe
itself took 17 ms. Twelve local cases with animation, frames and
loading variations did not reproduce this. A fetch or an image added
after load did not stall capture when its response took 25 seconds.
An image requested during parsing timed out in navigation. Firefox
captured that page in 126 ms at the interactive state. A separate
positive control with the `reftest-wait` class reproduced the queue
in Classic. The screenshot call waited 6,007 ms. The next command
waited 3,998 ms despite only 1.3 ms in the page. The driver waits
up to ten seconds for a stable screenshot. This explains the split
in times without identifying the resource blocking the live page.

**WEB-08.** [Compare these project pages](classic-review/index.html#ux/380)
with [GitLab](classic-review/index.html#web/12/round24-armature/round24-firefox).
The local test uses identical widths. Classic stacks both sections.
Enabling container queries allows the second section to use two
columns, while the first still stacks. Only the first uses the
`container` shorthand. Firefox shows two columns in both. This
isolates a real difference to investigate before changing defaults.

**Tab switching.** [Two 100-switch runs per build](classic-review/index.html#timing)
in opposite order reached the expected tab 800 times in 800 measured
attempts. Four warmups preceded each run. Median time until the visible
content changed was 15.4 and 14.5 ms initially, 16.2 and 14.6 in
Round 23, 15.5 and 15.9 in Round 24 and 32.1 and 32.9 in Firefox.
Round 24's 95th percentiles were 22.3 and 21.6 ms. This shows a
consistent result for a local task, with no clear gain over the
initial release.

#### Verification and revision

Release builds took 35 seconds and 2m16s. The second binary has SHA-256
prefix `f785f0f30df1`. Release and test builds mounted the committed
`components/script/coop.rs` over a local edit. All 18 desktop modes
and the AT-SPI check passed. The Classic frontend, recovery and Find
checks passed 270, 29 and 22 cases. All 44 shell, three
Servo, 38 isolated accessibility and four context menu tests passed.
The [WPT results](measurement-notes.md#22-december-2026-checkbox-sizing-and-radio-navigation)
show eight repeatable gains on six pages. The wider regression and
focus runs had one gain in 4,552 and no change in 1,320 outcomes
respectively. The existing failures remain visible. Python lint,
formatting and diff checks passed. Project tidy still fails on existing
EyeDropper comments and file ending, licenses, duplicates and advisories.
Firefox opened the response comparison, review, portable label
comparison and site list.

On `origin/improvement/classic-daily-driver`, `d7ced2fc1a0` updates
control sizing, `9d98cf89377` fixes focus and navigation, `17dbd5f4f62`
changes Classic, `572018648a4` adds task checks, `2f3e847a354` updates
expectations and `3be9a1b6aa6` adds the graphical comparison.

### Independent review of Round 24 · 0244d733058

Method: dual-agent (A: alex24, jordan24, sam24, riley24, casey24, heavy24, convert24 · B: detector24)

Verified `0244d7330581647a43fcacba33f78ae4e5cce987` on the feature branch.
Classic averaged **34.29/40** (240/7) after 35.57.
Firefox averaged 33.71. All seven reached 32. Three major issues reset the count of consecutive clean reviews to zero. Reviewers used fresh 1000 × 740 software-rendered desktops and local files. They did not test authenticated pages, restart persistence or a full day’s use.
| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 3 4 3 3 2 4 4 4 2 3 | 32 | 35 | Copied a failed QA result to the handoff, closed and reopened two report tabs in place. Ctrl+L then Esc returned to the draft. Undoing closure of the handoff lost the pasted verdict and, on a fresh attempt, a typed edit. Firefox kept both. |
| Jordan | 4 3 4 3 3 3 4 3 3 2 | 32 | 33 | Kept a reminder through a broken warehouse map. Saved and retrieved the replacement guide after a typo. Missed the first click when the bookmark moved. Help could not answer “how to save”. |
| Sam | 3 3 4 3 4 4 3 3 4 4 | 35 | 31 | Corrected a search for a booking at 200%, opened the room details and returned to the right link and zoom. Firefox reset both. The active match appeared gray when reopening the search. |
| Riley | 3 4 3 3 4 4 3 4 4 4 | 36 | 32 | Compared nine reports, reopened a handover, refreshed and found Tallinn after mistyping the name. City names distinguished the tabs. Moving the strip lost the draft’s focus outline. |
| Casey | 3 4 4 3 3 4 3 4 3 4 | 35 | 34 | Kept the travel expense memo, review flag and position through tab switches and keyboard undo. Clicking Reopen returned the draft and outline, then typing failed twice. |
| Heavy daily driver | 4 4 4 4 4 3 3 3 4 4 | 37 | 35 | Searched 26 tabs across two windows, recovered a Fargo draft, restored four selected reports in order with Fargo active and returned to the inbox. Had to set X input focus after window transitions. Firefox focused Durham after the bulk undo. |
| Firefox convert | 3 4 3 3 2 4 4 4 3 3 | 33 | 36 | Checked three receipts and went Back from a missing one. Ctrl+W then Ctrl+Shift+T cleared all checks twice. Firefox restored them. A new receipt opened after earlier background tabs even after switching away and back. |

The independent detector found one padding warning in the address bar at line 729. The text in the running bar and in Find clears both borders. Separate desktop tests found problems with bookmark removal at 390 px and clearing filters at 320 px. No CDP session, overlay or console scan was available.

#### Next priorities

| Priority | ID | Reported by | Problem and action |
|---|---|---|---|
| P1 | UX-205 | Alex twice and three controls | Undo loses the handoff. Reopen a prefilled textarea with a wrapping label and “both checks pass” in the starting text. The sensitive field check reads the starting text as part of the label. Separating the label or substituting “succeed” restores the edit. |
| P1 | UX-206 | Casey twice and replay | Reopen shows focus but drops typing. Click the active tab’s close button, then Reopen. Continue typing without clicking the field again. Keyboard undo works. The pointer path needs to route keys to the restored editor. |
| P1 | UX-217 | Firefox convert twice | Reopening clears the checklist. Check two or three receipt rows. Undo closing the tab resets them. The anonymous checkboxes need an unambiguous row identity that rejects replaced or ambiguous entries. |
| P2 | UX-207 | Riley and replay | Moving the strip interrupts typing. Click the right scroll arrow while editing. The page stays visible, loses focus and receives no further letters. Return to the prior keyboard destination after using the pointer. |
| P2 | UX-208 | Sam | Reopening Find shows a gray result. Search, dismiss, open a link, go Back, reset zoom and reopen Find. Restore the active color only if the selection is still the search result. Preserve the reading position. |
| P2 | UX-209 | Jordan | Help is hard to search. Help and shortcuts opens All commands. Typing “how to save” finds nothing and still offers Enter to run. Give examples, handle ordinary wording and hide unavailable hints. |
| P2 | UX-210 | Jordan | Bookmark rows jump. Filter a bookmark by its first letters. The page action disappears and a pointer aimed at the result misses. Keep the first result at a fixed height. |
| P2 | UX-211 | Sam | Find cannot highlight every match. Compare 20 adjacent bookings. Consider an optional Highlight All control that keeps the current match distinct. |
| P2 | UX-212 | Sam | Toolbar remains small at 200%. Page zoom preserves a compact toolbar. Assess larger browser text and controls independently of page zoom. Desktop scaling was untested. |
| P2 | UX-213 | Heavy daily driver | No window destination in tab menu. Select several tabs. Offer a way to move them together to a new or existing window. Dragging was untested. |
| P2 | UX-218 | Firefox convert | A new receipt lands after the old group. Return to the parent tab, open a new background link, then Ctrl+Tab. Start a fresh group next to the parent after switching tabs. |
| P2 | UX-219 | Visual detector | Undo pushes Menu offscreen. Remove a bookmark at 390 px. Keep Menu and the recovery action reachable during the 12-second interval. |
| P2 | UX-220 | Visual detector | Undo persists after a new save. Remove and then re-save a page under a new title. Retire the obsolete action without disturbing the new bookmark. |
| P3 | UX-214 | Riley | Active tab stays offscreen. Pan the strip while the first tab is active. Repeat Alt+1 or Ctrl+1 to bring its label back into view. Firefox also left it hidden. |
| P3 | UX-215 | Sam | Find says Wrap. At the first or last result explain which direction the search wrapped. |
| P3 | UX-216 | Heavy daily driver | Repeated ellipses clutter the strip. With 25 reports compare the repeated ellipses with Firefox’s fading titles. Preserve distinguishing suffixes and the active outline. |
| P3 | UX-221 | Visual detector | Clear filters disappears at 320 px. Individual filters remain available. Keep the shortcut to clear both reachable when the result count is zero. |

The post-push build in 1.41 s produced the identical release binary
(`f785f0f30df1`). All 139 outcomes in four repeats of the six changed
tests matched the pre-push run. **Correction to Rounds 23 and 24.**
All 29 closure checks printed PASS, but the runner still expected
20 checks and returned failure. The corrected runner counts top-level
checks from its fixture. It returned zero against both unmodified
pushed releases with 29 passes each. The three new problems involve
interactions outside that original coverage.

**WEB-32.** In a local article, insert an iframe on load. Delay the
frame response by 25 seconds, or make its first image wait that long.
Classic reported complete in 152 and 129 ms respectively. The two
screenshots timed out at 6,007 and 6,006 ms. The next commands waited
3,999 ms each despite 1.8 and 1.4 ms in the page. Firefox captured
both frames in 48 and 153 ms. This reproduces the instrumentation delay
without a special wait marker. The relevant resource on live sites
remains unknown.

The [post-push 50-site review](classic-review/observations-round24-post.tsv)
had 19 similar pairs, ten variants, six cosmetic discrepancies,
five incomplete pages, five gates, three disruptive differences and
two unusable pages. npm appeared unstyled in Classic. A request for
package provenance returned HTTP 429. We cannot attribute the missing
styles to that particular response. eBay returned a storefront in
Firefox only. The Guardian had no crash in this sample but its capture
timed out again. Sites 19, 20, 21, 26, 34 and 43 have separate
desktop images. Firefox exceeded its memory limit at AP, where
Classic also timed out on focus.

| Pushed build | Driver images | Focus | Scroll | Return | All three | Median peak RSS |
|---|---:|---:|---:|---:|---:|---:|
| Classic | 44 | 44 | 33 | 49 | 33 | 569 MiB |
| Firefox | 49 | 46 | 34 | 45 | 30 | 1,533.5 MiB |

Versus the first Round 24 run, matched medians for Classic changed
from 1228.5 to 1234.5 ms for load (46 sites) and 13.8 to 12.4 ms
for response (49). On the shared original sites load went from
1264.5 to 1229 ms (44), response from 11.6 to 10.9 ms (39)
and RSS from 458.5 to 503.5 MiB (50). Only 18 individual response
times improved. The same release returned a slower median than the
original on the first pass. These runs do not establish an overall
responsiveness improvement.

### Round 25 · Resume a task without losing work

Start with [the restored checklist](classic-review/index.html#ux/382),
[the expense claim](classic-review/index.html#ux/385) and
[the GitLab project](classic-review/index.html#web/12/round24-post-armature/round25-armature).
The seven Round 24 reviews of `0244d733058` scored 34.29/40. Three
repeatable failures could lose work. They came first, followed by
interruptions to keyboard input, frequently repeated navigation and
recovery, then smaller clarity problems. The three P1 reports reset
the clean review count. No scores have been revised in light of these changes.

#### Returning to a tab

| Priority | Issue | What changed and how to check it |
|---|---|---|
| P1 | UX-205 · Handoff draft | [Append a note](classic-review/index.html#ux/381) after “Ready if both checks pass.” The default text was included in the surrounding label, so the word “pass” disqualified the note. Only the label outside the editor is now checked. Sensitive wording on either side still blocks recovery. |
| P1 | UX-217 · Anonymous checklist | Check three rows, close the tab and press Ctrl+Shift+T. [All three checks and the note return](classic-review/index.html#ux/382), as in Firefox. A unique list or table row with one control can supply a missing label. The row, position, value and default must match. Duplicate, changed, disabled, sensitive and ambiguous controls stay excluded. |
| P1 | UX-206 · Reopen button | Close a tab with the pointer, click Reopen tab and keep typing. The page used to draw the caret while the browser still consumed the keystrokes. [The expense memo](classic-review/index.html#ux/385) now reads “parking 12 lunch 32.50”. [The handoff](classic-review/index.html#ux/383) keeps its three checks and accepts “2h”. |
| P2 | UX-222 · Text boundaries | The first replay inserted “hold” into “checks pass” because Ctrl+End had no text editing action. Ctrl+Home and Ctrl+End now reach the ends of the field on non-macOS desktops. Shift extends the selection. [Select and replace](classic-review/index.html#ux/384) the entire note after undo. Plain Home and End also move past a partial selection to the line boundary. |
| P2 | UX-207 · Tab strip arrows | [Look past twelve reports](classic-review/index.html#ux/386) with the pointer. [Keep typing](classic-review/index.html#ux/387) without clicking the editor. The note ends with “hold 2h” in Classic and Firefox. Keyboard activation can still keep focus on the strip control. |
| P2 | UX-218 · New background tabs | [Open reports 1 and 2](classic-review/index.html#ux/403), switch to the first, return to the index and open 3 and 4. The order is now 3, 4, 1, 2 as in Firefox. [Alt+2](classic-review/index.html#ux/404) reaches report 3. |
| P3 | UX-214 · Finding the active tab | After panning away from tab one, [repeat Alt+1](classic-review/index.html#ux/388). Classic reveals the active tab without changing the page or its note. In this Firefox run the label stayed offscreen. |

These are short-lived closed-tab snapshots. They still skip a document
with a password, honor autocomplete restrictions and reject changed
default text. The checklist fallback examines at most 256 inputs
and textareas. It never guesses between identical rows. Reloading an
unchanged file is different from recovering an arbitrary web application
whose data or user identity changed.

#### Find, Help and bookmarks

* **UX-208 and UX-215.** [Reopen Find](classic-review/index.html#ux/389)
  on “Mint”. The retained match turns gold again. An ordinary selection
  does not acquire that status. If the user has scrolled away, [the page
  stays put](classic-review/index.html#ux/390) until [the next request](classic-review/index.html#ux/391).
  At the boundary the count now says [Top](classic-review/index.html#ux/392)
  or [End](classic-review/index.html#ux/400). Long counts can use arrows.
* **UX-209.** [Type “how to save”](classic-review/index.html#ux/393)
  in Help and shortcuts. Both bookmarking and saving HTML appear.
  [An unmatched phrase](classic-review/index.html#ux/394) now offers a
  shorter example and a shortcut. The hint to run a command disappears.
* **UX-210.** [Filter for Field notes](classic-review/index.html#ux/395)
  and [clear the query](classic-review/index.html#ux/396). The result
  stays at the same height. The current page's bookmark action sits
  below the results and no longer competes with the first match.
* **UX-219 and UX-220.** Remove a bookmark at [390 px](classic-review/index.html#ux/397)
  or [320 px](classic-review/index.html#ux/398). Undo and Menu remain
  reachable. At 320 px the sidebar shortcut temporarily gives way
  to Undo. [Save the page again](classic-review/index.html#ux/399)
  and the obsolete Undo disappears immediately.

* **UX-221.** [Find “riv”](classic-review/index.html#ux/401) and turn on
  both filters at 320 px. [Clear](classic-review/index.html#ux/402)
  now removes both at once and restores 100 matches. The first test
  used “river”, which still matched and never exercised recovery.

**Remaining work.** UX-211 still needs an optional way to highlight
all matches. UX-212 covers scaling the browser UI. UX-213 covers
moving a selection to another window, including ownership of live
documents. UX-216 covers fading crowded titles without obscuring
their distinguishing suffixes. The tab strip and bookmark panel work
here is scoped to Classic. The page engine and its shutdown path are shared.

#### Project layouts and missing icons

**WEB-40 · P2, responsive layout.** [The project fixture](classic-review/index.html#ux/380)
declares an inline-size container two ways. The shorthand had a
separate parser gate. AS-546 enables it with container queries.
The desktop now enables both by default. At 1,000 × 740 both
declarations produce tracks of 584 and 290 px with a 16 px gap.
Explicitly disabling queries produces two stacked 890 px tracks.
[GitLab](classic-review/index.html#ux/406) puts project information
beside the file list. More than one file is visible without scrolling.
The [320-test area](measurement-notes.md#22-december-2026-container-shorthand-and-project-columns)
rose from 72.39% to 73.74% against 76.65% in Firefox on the same IDs.

**WEB-39 · P2, external icons.** All 44 onscreen references to the
shared icon file on GitLab had empty boxes in Classic. Firefox gave all
44 nonempty bounds. This is a distinct problem from the columns.
On [a local page](classic-review/index.html#ux/405), identical
symbols appear in a document and in a separate file. Both browsers
rendered the two inline symbols. Only Firefox requested the second
file and drew its two symbols. Compare `svg/struct/reftests/use-same-origin.svg`.
In a six-site check, IKEA used local references. Startpage, MDN,
GitHub and BBC had no SVG use elements in the sampled documents.
Do not infer the same cause for every missing image.

#### All 50 websites

[Website results and pictures](classic-review/index.html#sites/round25/visual)
· [visual notes](classic-review/observations-round25.tsv)
· [visit details](classic-review/round25-visits.tsv).

| Browser | Driver captures | Focus | Scroll | Return | All three | Median peak RSS |
|---|---:|---:|---:|---:|---:|---:|
| Classic | 44 | 42 | 32 | 49 | 31 | 576.5 MiB |
| Firefox | 49 | 46 | 35 | 45 | 30 | 1,536.5 MiB |

The original Classic completed all three probes on 24 sites and the
previous post-push run completed 33. A short page can lack a scroll
opportunity. Even a gate can pass these probes. Reviewing the 50 pairs
gave 18 similar, ten variants, seven cosmetic, six incomplete, five
gated, one disruptive and three unusable. Separate eight-second desktop
visits supplied the missing Classic images on 18, 19, 20, 21, 26 and 43.
The original timeouts stand. Firefox exceeded the 4,096 MiB process tree
limit on AP (20). The empty side in that comparison is intentional.

* **[Bluesky](classic-review/index.html#ux/407).** The first focus
  target was absent on the scored visit and the first retry. It appeared
  on the second retry and after a six-second wait. The delayed page
  showed a dialog over the feed. The initial miss is still unresolved.
* **[Trello](classic-review/index.html#ux/408).** The white page had two
  links and no scroll opportunity. All five follow-ups showed the headline,
  92–94 links and a working first target. Both sites completed all three
  probes with queries disabled and on the prior build. The enabled
  build could also succeed. These samples do not isolate a preference
  regression. Both sites passed again on the shutdown fix.
* **Other gaps.** Discourse (24) still has a plain link list. eBay
  (27) returned an error. The Internet Archive (35) had a blank body
  in both. npm (14) loaded the package but reported a provenance error.
  Inspect Best Buy (30) for the cropped gift and NHK (46) for missing
  channel badges.

On paired sites against the installed Classic, median load changed from
1,284 to 1,254 ms (45), first response from 11.6 to 13.3 ms (39)
and RSS from 460 to 504 MiB (49). Against Round 24 post-push, load was
1,230 then 1,254 ms (45), response 12.4 then 15.5 ms (49) and RSS
502 then 504 MiB (49). Do not read these shared-machine results as a
consistent speedup. The following test separates focus work from the
driver and the screenshot queue.

#### How much work does moving focus cause?

[Open the interactive link comparison](classic-review/index.html#links).
The [150 visits](classic-review/transitions.tsv) compare installed
Classic `1fb5bacbba72`, Round 24 `f785f0f30df1` and Firefox. They
precede the Round 25 changes. Each page ran without a screenshot.
The script alternated between two visible links 14 times without
activating them. The first two samples warmed up layout. Each retained
sample ends after reading the new link's bounding box. This measures
synchronous work, excluding painting and physical input.

* **Coverage.** All 14 focus attempts succeeded on 37, 38 and 41 of
  50 sites respectively. A gate may still supply two links. The
  comparison requires matching host, path and text for both targets.
* **Installed vs Round 24.** On the 34 matched pairs, the median of
  per-site means fell from 1.655 to 0.820 ms. 26 improved and eight
  slowed. Including all 36 completed pairs gives 1.836 and 0.838 ms.
  The separate first focus command including the driver took 11.9 and
  11.2 ms on 49 pairs. None of these statistics measures page load.
* **Round 24 vs Firefox.** On their 26 matched pairs the medians were
  0.842 and 0.417 ms. Firefox was faster on 22. Timer precision limits
  comparisons below a millisecond. The matched cohorts differ.
* **WEB-38 · P2, slow focus on complex pages.** On GitHub (11), moving
  between Homepage and Pricing initially cost 28.26 and 83.90 ms.
  The [follow-up trials](classic-review/round25-replays.tsv) include
  every attempted case, even visits without measurements. In an
  installed–current–current–installed sequence the per-visit medians
  were 34.9, 77.9, 80.0 and 52.4 ms. On another pass, Round 0 already
  took 73.0 ms. Changing native SVG or `:has()` did not reliably remove
  the cost. Two SVG trials timed out.

To reproduce the `parts25` diagnostic, use the same two links, execute
24 focus-and-read operations and discard the first four. Alternate
two ordinary focuses with two calls to `focus({preventScroll:true})`.
Read the clock before focus, immediately afterwards and after the
bounding box query. On the second Round 24 visit the median ordinary
total was 70.25 ms, including a 0.03 ms read. Preventing scroll yielded
75.30 ms, including a 74.18 ms read. The two installed controls in this
pass took 76.51 and 59.75 ms with normal focus. The cost moves to
the next layout read. A slower branch-specific change has not been
isolated. Profile invalidation and layout on a fixed document before
changing scrolling behavior. Avoid inferring a speedup from the first
method returning early.

#### Shutdown regression and release verification

**WEB-41 · P1, exit during network initialization.** One of 38 isolated
accessibility processes returned 139 after its assertions passed. The
same test, `test_basic_accessibility_update`, crashed six more times
in 40 fresh processes. All six repeat dumps showed
`net::connector::prewarm_tls_impl` executing during process exit.
The worker previously outlived its owner. The browser now keeps its
join handle and waits after draining the event loop. Initialization
still runs on a background thread. The initial failed process remains in the measurements.
Its first appearance during testing does
not establish which revision introduced the race.

The checked release ran all 38 accessibility tests twice in isolated
processes, with clean exits. All 100 additional runs of the original
failure passed. Forty short headless browser processes each exited
cleanly before and after the change. The full browser did not reproduce
the failure in that sample.

| Check | Result |
|---|---|
| Release | `./mach build --release -j 8` succeeded in 3m39s for the visual run (`42ace5eb25c3`) and 29s after the shutdown fix (`789045bf2442`). The build used the committed version of the unrelated local `coop.rs` edit. |
| WPT | 1,784 outcomes across 320 container query pages matched the corrected parser build. All 4,552 outcomes on 363 desktop-related tests and 1,320 on 320 focus and input tests matched Round 24. Existing mismatches, including `scrollTo-zoom.html`, remain. The shutdown change preserved all 63 outcomes on ten request, HTTPS and SVG tests. |
| Desktop | 18 existing sequences and the two new handoff and tab strip sequences passed. The editor checks and AT-SPI traversal, paragraph reading, typing and activation passed again on the shutdown fix. Both Firefox sequences passed under their own controls. |
| Libraries and shell | 44 shell, three embedding, 32 text input, four context menu, 278 frontend, 37 recovery and 22 Find checks passed. Select `-p script_tests -p servoshell -p servo` together to reuse the desktop JavaScript features. |
| Repository | Ruff formatting and lint passed for changed Python files. `git diff --check` passed. Tidy still reports the existing EyeDropper documentation and newline issues and Cargo.lock and deny.toml checks. |

Branch `origin/improvement/classic-daily-driver` continues from
`0244d733058`. Commits include `57830fa374a` (shorthand),
`0e475e8614e` (shutdown), `766af6dbaae` (editing),
`b24ebff52d1` (Find and recovery), `a22ff1564e4` (Classic),
`c6341dda33f` (desktop preference), `6a1f9dbc577` (expectations)
and `793b867910e` (viewer, tests and measurements).

### Independent review of Round 25 · 833b6b875d0

Method: dual-agent (A: alex25, jordan25, sam25, riley25, casey25, heavy25, convert25 · B: detector25)

Verified `833b6b875d05761950627e80ac59cd684a43e1c0` on the feature branch.
Classic averaged **36.14/40** (253/7) after 34.29.
Firefox averaged 33.14. Both score targets were met. Two new high-severity findings reset the clean review count to zero. Each reviewer used separate temporary profiles on 1000 × 740 software desktops. These short local workflows did not evaluate a full working day, accounts or restart persistence. All seven worked from the same release bytes as the pushed rebuild (789045bf2442).
| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 3 4 4 3 4 4 4 4 4 4 | 38 | 32 | Opened two build reports, reused a search across tabs with F3, closed and reopened both and resumed the draft. Classic reported the single match inside a textarea but did not paint it while Find was open. Reproduced twice. Firefox marked it straight away. |
| Jordan | 3 4 4 3 3 3 4 3 4 4 | 35 | 34 | Checked off badge pickup, recovered a missing office map and bookmarked the replacement as cedar. Both browsers kept the checklist but an outside dismissal click also toggled a row. Classic made both maps look visited. The named bookmark receipt was far from the star. |
| Sam | 4 4 3 3 3 4 3 3 3 4 | 34 | 30 | Entered 31 hours, read a handbook at 200%, corrected a typo in Find and marked the timesheet ready by keyboard. Both browsers kept the form and link focus. Reopening the handbook restored scroll but Tab jumped to Overview. Both local pages needed separate zoom. |
| Riley | 3 4 4 4 4 3 4 3 4 4 | 37 | 32 | Recovered a February expense note after a broken link, new tab, accidental close and reload. Both kept the note. Classic restored editing focus. The two tabs had distinct short titles, but searching for Austin hid the matching word in both result rows. A path ran into the title on hover. |
| Casey | 4 4 4 3 4 3 3 4 4 4 | 37 | 35 | Drafted a lunch note, checked two background tabs, found a room among 40, switched tasks and saved after reopening and Back. Both preserved the note. Classic also restored the caret and showed a named undo. Reopening a search lost the highlight in both. Only Firefox preselected the query on Ctrl+F. |
| Heavy daily driver | 3 4 4 3 3 3 4 3 4 4 | 35 | 33 | Compared 24 quotes and a budget in another window. Classic restored the checklist and four closed tabs in order. The list cut off the end of each filename. Twice the new Shift+click window covered a still-focused quote. Ctrl+L selected the hidden address. Firefox focused the budget. |
| Firefox convert | 4 4 4 3 3 4 3 4 4 4 | 37 | 36 | Reopened a taxi receipt at 120% after a broken link, then entered $26 in the expense form. Both kept the position, zoom and draft. Classic also returned the caret on undo. Closing an inactive tab by middle-click or × took focus from the expense field. Firefox preserved focus. |

The isolated detector returned one padding warning at line 743. The 14 px address text and 26 px tools clear the borders of the 32 px row in four states. The reviewer confirmed the cut-off filename in the tab list. Classic lacks a CDP connection for the overlay and live scan.

#### Next priorities

| Priority | ID | Reported by | Problem and action |
|---|---|---|---|
| P1 | UX-223 | Heavy daily driver twice and replay | A new window covers the keyboard target. Open a budget with Shift+click, then Ctrl+L. On standalone XWayland the quote behind it receives the shortcut. The managed Sway control and Firefox focus the budget. Transfer only while the source still owns focus and no window manager is present. |
| P1 | UX-224 | Firefox convert and replay | Closing another tab drops typing. Edit a field, close a background tab by middle-click or × and type q. Both paths lose the character. The reviewer saw missing focus and rated P2. The lost input in the replay raises this to P1. |
| P2 | UX-225 | Alex and replay | Find counts an invisible match in a field. Find shared in a textarea or audio in an input. Paint the selected range while Find owns the keyboard, without selecting the placeholder or password. |
| P2 | UX-226 | Riley, heavy daily driver and detector | Tab search hides the reason for the match. Search Austin in two expense reports with the same long prefix. Keep the found fragment alongside the distinguishing suffix. Preserve filenames at the end of long paths. |
| P2 | UX-227 | Sam | Undo loses the next keyboard stop. Find the exceptions link deep in the handbook. After undo, Tab moves to Overview. Keep a reliable keyboard starting point when the same document is restored. Both browsers affected. |
| P2 | UX-196 | Jordan | Failed navigation paints a visited link. Follow two local map links, one missing. Back leaves both marked as visited. Preserve the success cue only for completed visits. Also UX-128. |
| P2 | UX-228 | Jordan | An outside click checks a row. Click a checkbox while dismissing the menu or bookmark editor. Both browsers also change the row. Investigate accidental edits without breaking deliberate navigation during a save. |
| P2 | UX-229 | Sam | Enlargement does not carry to the next local file. At 200%, open a local reference in a new tab. Each file needs separate zoom. Consider a default zoom independent of per-site choices. |
| P3 | UX-230 | Casey | Reopening a closed tab loses its Find query. Close the bookings tab with lunch highlighted. Both lose the highlighted result. Ctrl+F in Classic starts empty while Firefox offers the query. |
| P3 | UX-231 | Riley | The path reads like another line of title. Give the path in a long title hover card a little more space and less emphasis. |
| P3 | UX-232 | Jordan | The named save receipt appears far from the star. Check a renamed bookmark after navigation. Keep the confirmation near the initiating control when space allows. |
| P2 | WEB-42 | 50-site repeat | The package page can lose its stylesheet. The second npm visit shows a large logo and unstyled links. The first has a styled package summary. Distinguish delivery from layout and keep both samples. |

#### Checks on the pushed revision

The release rebuild matched the reviewed executable byte for byte.
All 278 frontend, 37 recovery and 22 Find checks, handoff and tab strip
interaction checks passed. The container and browser WPT groups matched
all 1,784 and 4,552 earlier outcomes respectively. One of 1,320 input and
focus outcomes changed from pass to fail. Five isolated repetitions of
`focus/iframe-activeelement-after-focusing-out-iframes.html` yielded
four passes in ten subtests here and seven in ten on Round 24. The logs
vary in focus events. This remains intermittent on both builds.

[Repeat all 50 visits](classic-review/index.html#sites/round25-post/visual).
Classic completed focus on 43 pages, scrolling on 31 and Back on 49.
31 completed all three, versus 24 originally. Firefox completed 47, 33
and 45 respectively, with 29 completing all three. The probes can fail
on short or gated pages. Neither a successful probe nor a similar image
establishes a working application. Classic gave 45 automated screenshots
plus five separate desktop captures (19–21, 26, 43). Firefox gave 49.
AP exceeded its 4 GiB cap again. The visual review counted 19 similar,
six cosmetic, ten variants, five gated, five incomplete, two disruptive
and three unusable. npm looked much worse, Trello stayed blank, and
Bluesky and Mastodon traded places in the three-probe results.

Across the 45 matching load observations Classic moved from 1,284 to
1,135 ms, lower on 36 sites. The response probe on 39 pairs changed
from 11.6 to 11.5 ms. Resident memory on 49 pairs rose from 460 to
505 MiB. Median observed peak across the 50 visits was 573 MiB for
Classic and 1,517.5 MiB for Firefox. These shared-machine snapshots
include variation in content, timing and which resources completed.

[Repeated link traversal](classic-review/index.html#links) preserves
150 new visits alongside the preceding 150. The original Classic, Round
25 and Firefox completed all 14 moves on 38, 39 and 39 pages respectively.
On 36 matching link pairs, the median of each page's mean time after
two warmups changed from 0.929 to 0.449 ms per move. Classic improved
on 25 sites and slowed on 11. On 24 pairs shared with Firefox, Classic
took 0.512 ms to Firefox's 0.167 ms and was slower on 18. These times
cover synchronous focus and a layout read. They exclude presentation.
Original Classic timed out scrolling AP and exceeded 4 GiB on Twitch.
Firefox returned an HTTP 500 on the reference article and exceeded the
memory cap on AP. The individual outcomes, link identities and full
sample arrays are in [the table](classic-review/transitions.tsv).

### Round 26 · Keep the keyboard with the task

[Open the window comparison](classic-review/index.html#ux/409) and
press the right arrow for the typing, Find and tab-search examples.
The two high-severity findings came from different tasks. Both involved
a mismatch between what the user could see and where the keys went.

| Priority | ID | Action and evidence |
|---|---|---|
| P1 | UX-223 | Shift+click **Review budget** and press Ctrl+L. The budget now receives the shortcut. Closing it gives focus back to the surviving window. Ctrl+Shift+N [restores the note and caret](classic-review/index.html#ux/419). Ctrl+N and a new private window request address focus. |
| P1 | UX-224 | Type e in the quote, [middle-click the budget tab](classic-review/index.html#ux/410), then type q. Repeat with [the close button](classic-review/index.html#ux/411). The field now ends in eqeq in both browsers. The prior Classic field ended in ee. The field value confirms that keystrokes were lost. |
| P2 | UX-225 | Look for [shared in a textarea](classic-review/index.html#ux/412) and [audio in an input](classic-review/index.html#ux/414). The Find counter and the field now agree. Escape returns to normal selection colors. [Reopening Find](classic-review/index.html#ux/413) restores the match. [Clearing it](classic-review/index.html#ux/415) removes the highlight. The live value stays intact. |
| P2 | UX-226 | [Search for Austin](classic-review/index.html#ux/416). Both results show the matching word and the distinguishing suffix. The path now gives space to [the filename](classic-review/index.html#ux/417) before the directory. A second screenshot check caught the title-only case, where filenames were still clipped. |
| P3 | UX-231 | [Hover over a shared title](classic-review/index.html#ux/418). The path sits below the title in lighter text with a gap. |

**Limits of window activation.** The regression affected standalone
XWayland. The private test display has no window manager. Earlier tests
set X focus themselves after each switch. The revised check requires
Classic to change focus. Firefox needed help returning to the surviving
window after close. [Under Sway](classic-review/index.html#ux/420),
both browsers focused Budget without help before and after the patch.
The fallback checks for the absence of a window manager and requires the
source window to own the keyboard at the point of transfer. It never
takes focus from another application. Normal window management remains
with the desktop. Native Wayland, Windows and macOS were not tested.

**Regression during development, UX-233 · P1.** A first implementation
read the active editor on each reflow. A drag already holds the editor
while asking layout where the pointer landed. The input WPT crashed
during that nested read. The corrected version retains only the control
and its value node as paint targets on the document selection. Moving
the selection independently or changing controls clears the target.
Reflow no longer borrows the editor. The desktop check now also drags
across both kinds of editor after clearing Find.

#### Website follow-up

The [16-site sample](classic-review/index.html#web/14/round25-post-armature/round26-armature)
repeats the search, reference, development and application pages numbered
1, 4, 6, 7, 9, 11, 12, 14, 15, 16, 24, 44, 45, 46, 48 and 50. Both browsers
produced 16 screenshots. Classic completed focus and Back on all 16 and
all three actions on ten, the same combined count as the last run.
Firefox completed focus on 16, Back on 14 and all three on nine.
Classic's median load was 1,048 ms against 1,047 ms on the same pages
in the preceding round. Firefox measured 980 ms. Classic's median response
was 11.6 ms after 11.7. Its median peak RSS was 487 MiB against 1,431 MiB
for Firefox. These small timing differences do not establish a speedup.
The sample used `ea1da995871b` before the drag repair.

Trello (#44) recovered the headline, phone and controls. On npm (#14),
Classic received a verification page after earlier styled and unstyled
responses. The three states make it unsafe to attribute the earlier loss
of styles to CSS alone. The Discourse layout and GitLab icons remain open.
The [50-site results](classic-review/index.html#sites/round25-post/visual)
remain available separately. Test results from a subset do not replace
a complete comparison.

[Repeat after the drag fix](classic-review/index.html#web/14/round26-armature/round26-replay-armature).
All 16 screenshots and the same action counts came back on each browser.
Baidu (#48) lacked a Classic load event. First ready was 8,638 ms.
Among the other 15 Classic pairs, median load moved from 998 to 731 ms.
Only seven were faster. Median response on all 16 moved from 11.6 to
11.2 ms (ten faster), median focus from 3.0 to 2.8 ms (eleven faster).
Median peak RSS was 491 MiB against Firefox's 1,436. Trello again showed
the phone, npm the check and Discourse the topic list. GitLab icons
were still missing. These are live visits on a shared computer.

#### Release and checks

On `improvement/classic-daily-driver`, `6a77f39896c` covers script,
`70abc6743d5` Classic and desktop tests, and `a63e6f685e2` the viewer
and evidence. The Linux release built with `./mach build --release -j 8`
in 2m49s (SHA-256 prefix `2b5ee367984b`). A read-only mount of the committed
`coop.rs` kept an unrelated local edit outside this build.

* All 35,427 selection, 1,320 focus and 4,552 navigation, painting and
  input outcomes matched Round 25 by ID. This includes existing failures,
  timeouts and a crash. See [measurement details](measurement-notes.md#22-december-2026-selection-in-text-controls).
  After the fix all four runs of the three drag files passed (24 subtests).
  Inspect the [input](classic-review/index.html#ux/422) and
  [textarea](classic-review/index.html#ux/423) drags. The Firefox entry
  starts slightly lower, so both drags start inside their own text.
* Passed 32 editor, 44 shell, three embedding, 38 accessibility and
  four context-menu checks. Passed 282 workflow, 37 recovery and 23 Find
  checks in the web frontend. The desktop suite passed 18 checks, plus
  fields, handoff and tab-strip panning. AT-SPI verified focus,
  paragraph reading, insertion and click. This covers the accessibility
  API, not a full screen-reader session.
* Python format and lint and `git diff --check` passed.
  Repository tidy still reports earlier EyeDropper spec comments and
  WebIDL line ending, duplicate dependencies and advisory findings in
  Cargo.lock and deny.toml.

**Next.** Recheck focus after reopening a tab (UX-227), carrying the
last Find query (UX-230) and the scope of zoom (UX-229). The false
visited cue on failure (UX-196), dismissing a panel over a checkbox
(UX-228) and the save receipt position (UX-232) remain on the list.
Start the next cycle with seven independent reviews of the pushed revision.

### Independent review of Round 26 · 1451258724c

Method: dual-agent (A: alex26, jordan26, sam26, riley26, casey26, heavy26, convert26 · B: detector26)

Verified `1451258724cc8fb6983228f3dc06db7575eae52d` on the feature branch.
Classic averaged **35.57/40** (249/7) after 36.14.
Firefox averaged 34.14. Each reviewer scored 32 or higher. The mean fell below 36. Two new P1 problems keep the clean sequence at zero. All seven independently used local pages in temporary profiles. Sam also read the AT-SPI tree, without checking speech. Heavy supplied X focus on window transitions. These short workflows do not establish all-day reliability or recovery after restart.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 3 4 3 3 2 4 4 4 2 3 | 32 | 34 | Two dispatch logs, a Find typo and F3. The compact counter and named undo helped. Reopening twice returned just Lines, losing both hold codes. Firefox recovered them. |
| Jordan | 4 3 4 3 3 3 4 3 4 3 | 34 | 33 | Recovered from a broken plan, saved a workshop and returned to room 425. Help omitted Ctrl+D and did not distinguish saving a link from downloading a copy. Undo moved the star. |
| Sam | 4 4 4 3 3 3 4 3 3 4 | 35 | 33 | At 200%, corrected a typo, read directions, returned and checked the right box. Focus and AT-SPI worked. Reopening a failed query selected white text on pale blue, measured at 1.44 to 1. |
| Riley | 4 4 4 4 3 4 4 3 4 4 | 38 | 35 | Three long titles stayed distinct. After updating the agenda on disk, the edited note survived both undo and reload. No spelling cue on rqqm. The airplane glyph was missing. |
| Casey | 4 4 4 4 3 3 4 3 4 4 | 37 | 35 | Completed a pickup preview after looking up an agenda and a map. Text, caret and focus recovered. The tab-search chevron and close marks were easy to overlook. |
| Heavy daily driver | 4 4 4 4 4 3 3 3 4 3 | 36 | 34 | 25 tabs and two windows. Reopening three restored order, Denver and the draft. The tab list hides its opening shortcut. Repeated paths distract and moving a group to a new window is missing. |
| Firefox convert | 4 4 4 3 4 4 3 3 4 4 | 37 | 35 | The $58 reference, history and edited note survived undo. Tab focused the note without selecting it. Hovering Reopen repeated the title and shortcut over the address. |

The Impeccable detector returned one padding warning on #urlbar at line 748. Text stayed centered in the 32 px row in address, Find and bookmark views at 1,000, 620 and 420 px. Screenshots confirmed a cut-off bookmark action and Undo disappearing during Find. Classic lacks CDP for a live scan or overlay.

#### Next priorities

| Priority | ID | Reported by | Problem and action |
|---|---|---|---|
| P1 | UX-234 | Alex twice and local replay | Undo discards a prefilled shift note. A visible prompt in a separate paragraph does not identify the field to the recovery script. Reopen the tab after typing e44 w38. Keep the edited text and selection only if a unique prompt, default and field still agree. |
| P1 | UX-235 | Sam and three local controls | Selected text is nearly unreadable. In Daylight, search for liftx, Escape and press Ctrl+F. White on pale blue measured 1.44 to 1. Ordinary selected text and editors also ignore the declared foreground. Fix the shared paint operation. |
| P2 | UX-150 | Jordan twice | Help omits Ctrl+D. The star teaches Ctrl+D but Help cannot find it. Show search results for the same shortcuts the toolbar offers. |
| P2 | UX-236 | Jordan | Save a link or download a copy. Search for save in Help. Explain what each command keeps next to its name. |
| P2 | UX-164 | Riley | No spelling feedback. Type rqqm in notes. Firefox underlines it, Classic leaves it unmarked. Review language and dictionary support. |
| P2 | UX-237 | Casey and heavy daily driver | Tab search looks like a menu. The chevron needs a hover to reveal search. Include a search cue and Ctrl+Shift+A beside the other keyboard hints. |
| P2 | UX-145 | Heavy daily driver | Move selected tabs to a new window. Shift-select three quotes and right-click. Offer transfer of live tabs without losing order, drafts and current selection. |
| P2 | UX-241 | Detector at 420 px | Find hides a timed undo action. Remove a bookmark then search for longer than twelve seconds. Give the visible Undo button its full duration, including during keyboard focus and hover. |
| P2 | UX-243 | Firefox convert | Tab into a note leaves the text unselected. Return with Alt+1 then Tab to a single-line field. Firefox selects its contents. Check conventions and preserve deliberate caret positions. |
| P3 | UX-148 | Casey | Close symbols are easy to overlook. Inspect the resting × on a tab and in the list. Improve contrast and size inside the existing target. |
| P3 | UX-238 | Jordan | Bookmark removal moves the star. Keep the star in place while offering to undo removal. |
| P3 | UX-239 | Riley and pointer repeat | Missing airplane in a tab title. Map followed by U+2708 shows a missing glyph in both the strip and the tooltip. Check font fallback on Linux. |
| P3 | UX-240 | Heavy daily driver | Redundant paths in the tab list. Inspect 25 similar quotes. Keep distinguishing filenames, reduce repeated directories and show full paths on focus. |
| P3 | UX-242 | Detector at 420 px | A narrow sidebar cuts the save label. At 420 px, keep the bookmark action readable beside Ctrl+D. Compact Find also switches its checkboxes to Aa and Word. |
| P3 | UX-244 | Firefox convert | Reopen tooltip duplicates the whole action. Suppress the tooltip when the title and shortcut both fit. Check the compact button separately. |

#### Checks on the pushed revision

The release rebuild matched the reviewed executable byte for byte
(SHA-256 prefix `2b5ee367984b`). All 282 frontend, 37 recovery and 23 Find
checks passed, alongside desktop checks for field editing, Find, window
activation and restoring a closed window. Two of 1,320 focus outcomes
changed from fail to pass. Both are subtests of
`focus/iframe-activeelement-after-focusing-out-iframes.html`. This file
remains intermittent on identical binaries. The three unmodified test
collections in the preceding release section remain the reference.

[All 50 visits](classic-review/index.html#sites/round26-post/visual) ·
[Visual review](classic-review/observations-round26-post.tsv).

| Browser | Driver captures | Focus | Scroll | Return | All three | Median peak RSS |
|---|---:|---:|---:|---:|---:|---:|
| Classic | 45 | 44 | 32 | 49 | 32 | 571 MiB |
| Firefox | 49 | 46 | 35 | 45 | 30 | 1,533 MiB |

Trello accounts for the one extra Classic completion over Round 25.
The separate desktop visits to 19, 20, 21, 26 and 43 yielded all five
missing Classic pictures. On AP, Classic navigation timed out and Firefox
exceeded 4 GiB. Neither a probe nor a fallback screenshot establishes a
working application. Visual review found 19 similar, six cosmetic, 11
variants, five gated, five incomplete, two disruptive and two unusable.
The npm styles were missing again and the Internet Archive lacked both
the search and article body. Trello displayed the phone lower down.

Across 45 matched Classic load observations against the original,
the median went from 1,284 to 1,140 ms, faster on 25. Across 39 response
pairs, the median went from 11.6 to 11.9 ms, faster on 24. Resident
memory on 49 comparable pages rose from 460 to 509 MiB. Against the last
pushed release, the 48 matched load medians were both 1,185.5 ms,
response went from 11.9 to 12.7 ms on 49, and RSS from 505 to 509 MiB.
The machine was shared, sites changed and missing cases stayed in the
ledger. This provides no evidence for a general improvement in latency.
### Round 27 · Recover a draft and continue reading

[Open the dispatch handoff](classic-review/index.html#ux/424).
Look for the codes at the end of the first field. Press right once to see
the state before closing. Press F for Firefox.

| Priority | ID | Result |
|---|---|---|
| P1 | UX-234 | Alex's handoff had a short paragraph followed by one prefilled field. The edit was missing on two independent attempts and the local replay. The same prompt and unchanged default now recover Lines e44 w38 and the caret. A hidden or sensitive prompt, second editor, changed wording, new default or more recent edit blocks the match. |
| P1 | UX-235 | [Reopen an unsuccessful Find](classic-review/index.html#ux/426). In Daylight the selection was white on pale blue at 1.44 to 1. It now uses dark text at 11.1 to 1. [Slate](classic-review/index.html#ux/428) measured 6.6 to 1. The same engine change fixes [single-line fields](classic-review/index.html#ux/429), [textarea selections](classic-review/index.html#ux/430) and [partial paragraph selections](classic-review/index.html#ux/431). All three honor the requested dark text on yellow at 13.5 to 1. Measurements use solid pixels, excluding antialiasing. |
| P1 | UX-245 | The first selection patch regressed two link reftests. Previously even the references omitted the requested color. A link resolving exactly to the current document now uses the visited paint path. A different fragment stays separate. Both tests pass again. |
| P2 | UX-227 | [Close the handbook on See exceptions](classic-review/index.html#ux/432), undo and press Tab. Firefox and the last build jump back to Overview. Classic now reaches [Contact payroll](classic-review/index.html#ux/434). The same URL, link ordinal, ID and destination are required. Skip a hidden page, a changed destination, a newer focused control and manual restoration. |
| P3 | UX-230 | [Open Find after undo](classic-review/index.html#ux/435). An explicit Ctrl+F selects payroll, ready to replace. The query hint lasts up to ten minutes in the same regular window. It belongs to the recovered tab and exact URL. No search runs as a consequence of undo alone. No stored match index is trusted. |
| P2 | UX-150, UX-236 | [Look for Ctrl+D](classic-review/index.html#ux/436) in Help and shortcuts. The result matches the star. Looking for [save](classic-review/index.html#ux/437) shows what each action keeps. |
| P2 | UX-237, UX-148 | The [tab search button](classic-review/index.html#ux/438) uses a magnifier. Wide search fields also teach Ctrl+Shift+A. The close symbols are larger in the list and on the strip. |
| P2 | UX-241, UX-238 | The [bookmark star](classic-review/index.html#ux/440) stays put after removal. Open Find for thirteen seconds and press Escape. [Undo removal](classic-review/index.html#ux/441) remains available. Its timer pauses during hover, focus and while the action is hidden. The first retest caught a contradictory Saved confirmation. Removing the bookmark now retires that message too. |
| P3 | UX-242, UX-244 | The [420 px sidebar](classic-review/index.html#ux/444) fits Bookmark page and Ctrl+D. The Reopen button omits its duplicate tooltip when the full title and shortcut are already in view. |

The [current document example](classic-review/index.html#ux/442)
shows two untouched purple links and one untouched blue link at the
bottom. Their destinations are an empty href, the current filename and
an empty fragment. The page's own checks see ordinary links, even
[after restoring the tab](classic-review/index.html#ux/443).
Firefox can also paint the second link to a previously opened address.
Classic limits that cue to the particular anchor.

#### Website follow-up

[See the 16-page repeat](classic-review/index.html#web/14/round26-post-armature/round27-armature).
The two engines produced 16 pictures each. Classic completed focus,
scroll and Back on 16, 11 and 16 pages, Firefox on 16, 11 and 14.
Eleven and nine respectively completed all three, unchanged from Round
26. Classic's load median on the 15 matched observations dropped from
1,078 to 918 ms. Only seven were faster. Baidu lacked a load event.
Median response rose from 9.9 to 11.1 ms with five faster responses.
Median focus rose from 2.5 to 3.5 ms with four faster. Peak RSS medians
were 504 MiB in Classic and 1,436 MiB in Firefox. The sample ran on
a shared machine during other testing. It does not establish a speedup.
npm still lacked styles, Discourse showed plain links without the
sidebar, and GitLab icons were missing. Trello again showed its phone
and headline. The [full preceding run](classic-review/index.html#sites/round26-post/visual)
remains available. A complete new run follows the push.

#### Release and checks

On `improvement/classic-daily-driver`, `2b225400a01` covers ink and
self-links, `2f52a284185` the four expectation removals,
`bc87f1d2249` Classic and its regression tests, and `782678f7ee6`
the visual comparisons. The unrelated local `coop.rs` change stayed
outside the builds and commits.

* `./mach build --release -j 8` succeeded for the engine and shell
  (`76203dfca0e0`, 2m55s) and for the final bookmark and tooltip changes
  (`a005cfddf878`, 12s incremental). The report viewer and the portable
  copy both opened in a temporary Firefox profile.
* [Conformance](measurement-notes.md#22-december-2026-selected-text-and-current-document-links)
  improved from 53.63% to 54.48% on 354 CSS pseudo-element IDs, and
  from eight to nine of the nine visited selector tests. Four incorrect
  FAIL expectations were removed after three successful repeats.
  The selection records were identical. One intermittent iframe check
  changed to pass in the focus run.
* The engine build passed 32 editor, 44 shell, three embedding,
  38 accessibility and four context-menu tests. All 18 general desktop
  checks passed, plus two window workflows and AT-SPI focus, reading,
  insertion and click. New Find tests originally changed the tab order
  used by the close-button check. Isolating the scenario restored the
  original test conditions. The final frontend passed 289 workflow,
  50 recovery and 23 Find checks. Desktop checks passed for contrast
  in both themes, dispatch, reading, field Find and drags, a closed
  window, link privacy, handoff and strip movement. A separate pointer
  replay restored the deleted bookmark and verified its sidebar entry.
* Python formatting, lint and Git whitespace checks passed.
  Tidy still reports two missing EyeDropper spec comments, a WebIDL
  line ending, duplicate dependencies and existing advisory findings.

**Open work.** Live transfers across windows (UX-145), spelling (UX-164),
font fallback (UX-239), the length of tab paths (UX-240) and Tab selection
versus preserving a caret (UX-243) still need work. The failed-navigation
cue (UX-196) is independent of current-document matching. A user-set zoom
default (UX-229) remains open. The two new P1 symptoms from Round 26 now
have passing reproductions. Two fresh reviews without a new major issue
are still required.

### Independent review of Round 27 · 142c6ffe56d

Method: dual-agent (A: alex27, jordan27, sam27, riley27, casey27, heavy27, convert27 · B: detector27)

Verified `142c6ffe56dc471b65791b5583ce67bbdb3ab4d6` on the feature branch.
Classic averaged **36.86/40** (258/7) after 35.57.
Firefox averaged 33.43. This is the first consecutive review without a new critical or high-severity issue. All seven independently used local pages and temporary desktop profiles. The heavy user explicitly activated the second X window. The low-vision workflow tested visual contrast and keyboard use. Speech output, persistence across restarts and all-day use remain outside this sample.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 3 4 3 4 3 4 3 | 36 | 35 | Compared two reports, pasted the address, cancelled a bulk close and restored both reports. The selection in the address bar disappeared across switches. A menu covered half the selected-tab count. |
| Jordan | 4 4 4 4 3 3 4 3 3 4 | 36 | 34 | Recovered a travel note from a broken link, renamed a bookmark, reopened it through the menu and searched Help. Retry led to the same missing file. The cancel hint covered Save. |
| Sam | 3 4 4 4 4 4 4 3 4 4 | 38 | 30 | At 200% corrected a miss, followed the Tucson link and returned to the next team with Tab. Small Find labels and a whole-row outline obscured input focus. |
| Riley | 3 4 4 3 3 3 4 4 4 4 | 36 | 33 | Recovered the meeting note and caret across a broken link and a mistaken close. Archive and updated lists looked the same on the strip. The amber error indicator was missing on Forward. |
| Casey | 4 4 4 4 4 3 4 4 4 4 | 39 | 35 | Recovered a badge request twice including both fields and Escort. After an interruption had to discover Reopen in the context menu. Both browsers reached local confirmation. |
| Heavy daily driver | 4 4 4 3 4 4 4 3 4 4 | 38 | 33 | Opened 24 budgets and a second window. Found Singapore across windows, closed and recovered 24 reports including the queue selection and sampled reading position. Undo changed rows. |
| Firefox convert | 4 4 4 3 3 3 4 3 4 3 | 35 | 34 | Recovered a payment note and its focus after consulting an invoice and terms. Ctrl+D used two different surfaces. Help started with seven choices, including group actions on a lone tab. |

The independent Impeccable detector flagged padding at #urlbar, line 754. Desktop measurements left 8 px above and below the address and 7 px around Find text. The useful findings came from the live 500 px window. Two searches for canal could show 2/5 and No bookmark matches together, with the Find label hidden. The resting address cut off a filename at 110% zoom. No CDP scan or overlay was available.

#### Next priorities

| Priority | ID | Reported by | Problem and action |
|---|---|---|---|
| P2 | UX-243 | Firefox convert in Round 26 and keyboard replay | Tab leaves the caret before a prefilled value. Tab into a populated text or search field. Classic prepends typed text. Firefox selects the value before firing focus, then honors the page’s handler. Leave multiline notes alone. |
| P2 | UX-246 | Alex | Switching loses the selected address. Select the address with Ctrl+L, copy it and switch away and back. Keep the selection for this tab while the address is unchanged. |
| P2 | UX-247 | Sam | Find focus spans unrelated controls. At 200% the outline surrounds the whole row. Show which part takes typing. |
| P2 | UX-212 | Sam | Small controls alongside large text. At 200% toolbar text stays small. Assess a separate interface scale and preserve room for the page. |
| P2 | UX-147 | Jordan | Retry dominates a missing file. Return to the referring page first when a file is missing. Keep retry available if the file was restored. |
| P2 | UX-248 | Jordan | A tooltip covers Save bookmark. Hover over the cancel control in the name editor. Keep action labels clear. |
| P2 | UX-10 | Riley | Identical tab labels hide different files. Open archive and current lists with identical titles. Show a distinguishing part of the filename without hover. |
| P2 | UX-252 | Heavy daily driver | Reopen changes rows. Compare closing one of 25 tabs with closing the other 24. The same control changes rows and narrows the address field. |
| P2 | UX-81 | Detector | Compact Find loses its name. At 500 px type canal in both the sidebar and Find. One control says 2/5, the other No bookmark matches. Identify the search even at narrow widths. |
| P2 | UX-34 | Firefox convert | Ctrl+D changes surfaces. New bookmarks open in the address row, saved bookmarks at the star. Identify the destination of both. |
| P3 | UX-249 | Alex | Tab menu covers part of Clear. Select two tabs and right-click one. Keep the selection count and its Clear action together. |
| P3 | UX-250 | Jordan and Firefox convert | The first Help group is crowded. Open Help before typing. Three group actions share the section with the everyday tab commands. |
| P3 | UX-251 | Riley | Error icon loses its warning on Forward. Go Back from a missing file and return with Alt+Right. Check the address icon against the page. |
| P3 | UX-253 | Casey | Reopen expires during an interruption. Leave the window idle for twelve seconds. A compact affordance could remain until further use. |
| P3 | UX-254 | Detector | Local filenames get cut off. At 500 px and 110%, the resting address shows the parent path without the filename. Preserve the end without changing copy or edit behavior. |
| P3 | UX-255 | Firefox convert | Saving on outside click is easy to overlook. The footer warns about a click outside, then confirmation appears across the window. Put the consequence near Save. |

#### Checks on the pushed revision

The release rebuild matched the reviewed binary (SHA-256 prefix
`a005cfddf878`). All 289 shell, 50 recovery and 23 Find checks passed.
Six desktop replays covered text entry, selection colors, link paint,
reading position, Find and window recovery. The 1,215 pseudo-element,
258 link and 4,552 regression outcomes matched the pre-push runs exactly.
Those totals include existing failures.

[All 50 sites](classic-review/index.html#sites/round27-post/visual) ·
[Observations](classic-review/observations-round27-post.tsv)

| Browser | Driver captures | Focus | Scroll | Return | All three | Median peak RSS |
|---|---:|---:|---:|---:|---:|---:|
| Classic | 43 | 44 | 33 | 49 | 33 | 585.5 MiB |
| Firefox | 49 | 46 | 34 | 45 | 29 | 1,532 MiB |

Reuters and Mastodon gained a successful probe. Trello lost one. A
separate desktop visit supplied a picture for 18, 19, 20, 21, 26, 33 and
47. Reuters returned a gate on that visit. AP timed out in Classic and
exceeded the Firefox process limit of 4 GiB. The tally is 19 similar, six
cosmetic, ten variants, five gated, six incomplete, one disruptive and
three unusable. Trello was blank again (WEB-09). npm had its styles back
but showed a provenance warning (WEB-42). Internet Archive was empty in
Classic with only a masthead and search in Firefox. Discourse lacked the
sidebar and main heading. An interaction probe cannot measure these gaps.

Across 44 matched Classic loads against the original, median load fell
from 1,264.5 to 1,224.5 ms, faster on 30. Response rose from 11.6 to
12.2 ms on 39 pairs, faster on 22. RSS rose from 460 to 523 MiB on 49
pairs. Against Round 26 the median load rose from 1,156.5 to 1,233.5 ms
on 46 pairs. Median response rose from 12.7 to 15.6 ms and RSS from 509
to 523 MiB on 49. Median page time fell from 7.2 to 6.4 ms on 43.
Live pages, differing load states and a shared host limit attribution.
### Round 28 · Edit a field, switch tasks and get back to work

[Open the invoice](classic-review/index.html#ux/446) and use the arrow
keys to step through 18 comparisons. Select Show Firefox to put the
reference beside the latest Classic. [The recovery example](classic-review/index.html#ux/463)
keeps a failed development run alongside the fix.

The first clean review left several common tasks a keystroke away from
the wrong result. This round prioritized replacing prefilled values,
copying an address, distinguishing local tabs and recovering from a bad
link. A lost draft during testing took priority over additional polish.

| Priority | ID | Observed change |
|---|---|---|
| P1 | UX-134 | Type west and a temporary code, open a log in the background and follow a missing archive link. Close the error tab, reopen it and go Back. The [note](classic-review/index.html#ux/463) was empty in one candidate run. Three immediate repeats recovered it. Firefox also lost it on this visit. Classic now queues the capture before approving top-level navigation. All six dedicated repeats and the broader desktop run recovered west and omitted the temporary code. |
| P2 | UX-243 | [Type r](classic-review/index.html#ux/446) after Shift+Tab to the company field. Classic now keeps r instead of rWest Street Studio. Tab selects the [order number](classic-review/index.html#ux/448), leaves the [multiline note](classic-review/index.html#ux/449) alone and lets a focus listener select [only the account digits](classic-review/index.html#ux/450). The earlier release failed six checks on this task. Firefox and the new release passed. |
| P2 | UX-147 | [Go back](classic-review/index.html#ux/452) takes priority for a missing local file when a previous page is available. With Retry still available, Enter can now [return to the invoice](classic-review/index.html#ux/453) with the edited name in place. |
| P2 | UX-10, UX-246 | [Current and archive](classic-review/index.html#ux/454) appear before the common title. The strip can use a parent directory for matching basenames. Copy the address, switch tabs twice and [the selection returns](classic-review/index.html#ux/455) with its range and direction. A changed address invalidates it. |
| P2 | UX-247, UX-81 | The [Find outline](classic-review/index.html#ux/457) surrounds the query. The label stays visible next to a second search box at [500 px](classic-review/index.html#ux/458). At [420 px](classic-review/index.html#ux/459) Find still uses the close icon without its label. |
| P2 | UX-248 | Hover Cancel and [Save bookmark stays visible](classic-review/index.html#ux/460). The message about clicking outside has stronger contrast. The different editing surfaces for existing and new bookmarks remain. |
| P3 | UX-249, UX-250 | The menu for selected tabs sits below the count. [Help](classic-review/index.html#ux/461) starts with four everyday tab and window commands in this profile. Group actions have their own section. |

#### Measurements and limitations

[16-site comparison](classic-review/index.html#sites/round28/visual) ·
[Repeat after the recovery change](classic-review/index.html#sites/round28-replay/visual) ·
[Link timings](classic-review/index.html#links)

Both visits captured all 32 pictures. Classic went from 15 focus, ten
scroll and 16 return successes in the preceding Round 27 sample to
16, 11 and 16 in both Round 28 visits. Firefox had 16, 11 and 14.
Trello was visible again. The first npm visit lacked styles. In the
second it was styled with a provenance warning. GitLab still lacked
external icons and Discourse still showed a plain list.

The first Classic candidate had a 950 ms median load and 10.7 ms
response. On the repeat, 15 common loads took 1,002 ms in Round 27
and 1,048 ms here. Baidu supplied no load measurement in Classic.
Across 16 response pairs, 10.4 ms became 12.1 ms, lower on five.
RSS fell from 482 to 462.5 MiB but remained above the original 414.
Compared with the original over 14 matched pages the load medians
were 1,029 and 965 ms, response 10.9 and 11.3 ms. These shared-host
observations include delivery differences. They do not show a
consistent reduction in page latency.

The [150 link visits](classic-review/transitions.tsv) used original
Classic, the candidate `ff242d413c9d` before the recovery change and
Firefox 162.0.2. They completed 14 changes of focus on 37, 39 and 42
pages respectively. On 36 matching pairs the median per move fell
from 1.877 to 0.945 ms, faster on 28. On 26 pairs shared with Firefox,
Classic took 1.002 ms against 0.417 and was slower on 25. These measure
synchronous focus and layout after two warmups, excluding presentation.
AP timed out in both Classic versions and exceeded the 4 GiB process
limit in Firefox. Original Classic also exceeded that limit on Twitch.

#### Release and checks

Branch `origin/improvement/classic-daily-driver`. Commits
`9c41d5bdf7a` keyboard selection, `4faecb6b819` navigation targets,
`8b11985c4a9` recovery and Classic, `fd296776f11` viewer evidence.
The local edit in `components/script/coop.rs` stayed out of builds,
tests and commits.

* The three release builds with `./mach build --release -j 8` succeeded
  in 2m39s, 14s and 27s. The last binary begins `03f2b6dc392b`.
* [Conformance and repeats](measurement-notes.md#22-december-2026-keyboard-entry-and-navigation-approval)
  cover 320 focus and input IDs, 212 selection IDs and 363 regression
  IDs. One intermittent iframe outcome changed on the final build.
* Passed 32 text editing, 44 shell, three embedding library, one
  navigation target, 38 accessibility and four context menu tests.
  The new target test denies both requests after checking their frame.
* The three frontend suites passed 298, 50 and 23 checks. The release
  passed all 18 general desktop cases, six additional workflows, tab
  search, two window replays and AT-SPI focus, text, insertion and click.
  Firefox opened the regular and portable reports. The larger file
  took longer to populate the first comparison.
* Formatting, Python lint and whitespace checks passed. Repository tidy
  still flags EyeDropper spec comments, its WebIDL line ending, FFmpeg
  license checks, duplicate dependencies and advisories.

**Remaining work.** Repeat the full 50-site run and the seven independent
reviews on the pushed release. Larger toolbar text, compact paths,
discovery of Reopen after an interruption, consistent bookmark editing,
spelling feedback and live tab transfers still have limitations. The
draft fix addresses a timing hazard. Recovery remains best effort when
a document refuses script, the application replaces its state, a
navigation is superseded or the window is private.


### Independent review of Round 28 · 14587a5b96a

Method: dual-agent (A: alex28, jordan28, sam28, riley28, casey28, heavy28, convert28 · B: detector28)

Verified `14587a5b96a2219f1d910faec23ebb326a9f3710` on the feature branch.
Classic averaged **35.43/40** (248/7) after 36.86.
Firefox averaged 34.14. The clean-review count returns to zero. Casey lost two choices on the same checklist in two attempts. All seven used independent local fixtures and temporary desktop profiles. The heavy user explicitly activated new windows. Actual screen reader speech, restart persistence and a full working day were outside this sample.

| Persona | Classic H1–10 | Classic | Firefox | Task and friction |
|---|---|---:|---:|---|
| Alex | 4 4 4 3 4 3 3 4 4 3 | 36 | 35 | Compared report totals using background tabs and recovered both scroll positions and a draft after bulk undo. Confirming two untouched tabs added a click. |
| Jordan | 4 3 4 3 3 3 4 3 4 4 | 35 | 34 | Recovered a lunch note from a missing page and returned through a bookmark. The broken link looked visited and save feedback was scattered. |
| Sam | 3 4 4 4 3 4 3 3 4 3 | 35 | 32 | Used the keyboard at 200% to save a pickup draft and reopen a notice. Zoom reset on a new local file in both browsers. Two toolbar outlines competed. |
| Riley | 4 4 4 3 4 3 4 3 4 4 | 37 | 34 | Kept hold 11 and focus after a broken archive, undo, reload and history traversal. A bulletin’s distinguishing date disappeared after the other tab closed. |
| Casey | 3 4 3 3 2 4 4 4 2 4 | 33 | 36 | Switched to a gate reference, returned and closed the checklist. Keyboard and pointer undo kept the first box but lost another check and South gate. Firefox kept all three. |
| Heavy daily driver | 3 4 4 3 4 3 4 3 4 4 | 36 | 34 | Compared venues across 26 tabs and two windows. Tab search and undo returned to York. Ctrl+9 and Ctrl+1 left the current row outside the sidebar viewport. |
| Firefox convert | 4 4 4 4 3 3 4 3 4 3 | 36 | 34 | Returned to a shift handover with Alt+1 and finished Mary 8 after undo and Back. A tab tooltip covered Reload and cut off its own local path. |

The independent Impeccable detector flagged vertical padding in #urlbar at line 760. The text looked centered in the running browser. At 110% the last letter of december.html disappeared and Undo removal covered more of the path. Find correctly narrowed six matches to four whole words and three exact-case words. No CDP scan or overlay was available.

#### Next priorities

| Priority | ID | Reported by | Problem and action |
|---|---|---|---|
| P1 | UX-258 | Casey twice and desktop replay | Partial recovery of a delivery checklist. Choose two checkboxes and South gate, close and reopen. One box and the gate silently reset on both keyboard and pointer undo. The earlier anonymous-row fix did not cover either case. |
| P2 | UX-196 | Jordan and earlier reviews | A failed link still looks visited. Follow a missing menu link and one that works. Both turn purple after Back. A failed file should keep its original color. |
| P2 | UX-255 | Jordan and previous Firefox convert | Clicking outside creates the bookmark. Press Ctrl+D and then click a blank part of the page. Provide Undo with the receipt and keep the action near the star. |
| P2 | UX-229 | Sam and earlier reviews | Local zoom must be set for each file. Follow a new local link at 200%. Both browsers start at 100%. Explore an optional default for all pages. |
| P2 | UX-256 | Alex | Closing two untouched tabs needs confirmation. From a checklist choose Close other tabs. Investigate one-step undo for small batches while protecting modified pages. |
| P2 | UX-259 | Heavy daily driver | Sidebar leaves the active tab out of view. With 25 tabs open use Ctrl+9 and then Ctrl+1 in the Tabs sidebar. Reveal the new selection without undoing a manual scroll on unrelated updates. |
| P2 | UX-254 | Detector in two rounds | Controls hide the end of a resting address. At 110% a filename loses its final letter. Undo removal cuts off most of the path. Signal truncation and keep the filename available. |
| P3 | UX-257 | Sam | Two bright outlines in keyboard navigation. At 200% press F6 and Tab to Reset zoom. The address outline competes with the button. Emphasize the actual focus target. |
| P3 | UX-249 | Alex | Selected tab menu opens lower. Right-click one tab, then two selected tabs. Retain a consistent anchor while keeping Clear visible. Explain Shift+click in Help. |
| P3 | UX-10 | Riley | The distinguishing date vanishes. Open bulletins with long matching prefixes. Close one. The survivor changes from a date to a truncated prefix. |
| P3 | UX-260 | Firefox convert | Hover covers navigation. Hover the first tab. The tooltip covers Reload while cutting off the file path. |

#### Checks on the pushed revision

The release rebuild matched the reviewed binary (SHA-256 prefix
`03f2b6dc392b`). All 298 shell, 50 recovery and 23 Find checks passed.
Ten desktop workflows covered keyboard replacement, both missing-file
cases, temporary codes, reading position, painted selections, visited
links, field editing, window recovery and tab overflow. The 35,427
selection and 4,552 regression outcomes matched the pre-push run.
Two of 1,320 focus and input outcomes changed from fail to pass, both
known to vary. They were padding clicks and focusing across iframe
origins. The other failures, including scrollTo-zoom, remained.

[All 50 sites](classic-review/index.html#sites/round28-post/visual) ·
[Observations](classic-review/observations-round28-post.tsv)

| Browser | Driver captures | Focus | Scroll | Return | All three | Median peak RSS |
|---|---:|---:|---:|---:|---:|---:|
| Classic | 44 | 42 | 31 | 47 | 31 | 572 MiB |
| Firefox | 49 | 47 | 35 | 45 | 31 | 1,540.5 MiB |

Trello regained a full probe. Reuters, Mastodon and Reddit lost one.
Separate desktop visits supplied Classic pictures for 19, 20, 21, 26,
33 and 43 without altering the timing or interaction results. AP
exceeded 4 GiB in Firefox. Of 50 comparisons, 22 looked similar, five
had cosmetic differences and seven served variants. Eight were
incomplete, four gated, two disruptive and two unusable. npm lost
styles again and Discourse still showed a plain list.

[GitLab](classic-review/index.html#web/12/original-armature/round28-post-armature)
now uses the available width for the repository list and an adjacent
project summary. The sidebar still lacks icons (WEB-39). On
[IKEA](classic-review/index.html#web/29/original-armature/round28-post-armature)
five product tiles occupy five positions instead of overlapping in one
cell. The headline still wraps differently. Compare the
[reduced grid test](classic-review/index.html#ux/82) to isolate the
selector change from live page variation.

On 43 matched loads Classic took a median 1,361 ms against 1,284
originally, faster on 17. Over 38 shared response probes 11.6 ms became
12.4, faster on 19. RSS rose from 457 to 506 MiB on 49 pairs.
Against the preceding full visit the load median rose from 1,225 to
1,361 ms across 43 sites, faster on nine. Over 47 shared probes median
response rose from 12.9 to 13.5 ms. RSS fell from 518.5 to 501 MiB on
48 pairs. Live delivery differences and background load complicate
attribution. The 14-move link timing test above isolates another part
of the experience and does not imply faster overall page loads.

### Round 29 · Finish a delivery checklist after an interruption

Start with the [reopened checklist](classic-review/index.html#ux/464).
Choose Show Firefox to see the reference. Use the right arrow to step
through the pre-close state, address editing and sidebar. Ten new cases
bring the historical comparison to 473.

| Priority | ID | Task and result |
|---|---|---|
| P1 | UX-258 | On the [new desktop fixture](../../etc/classic/README.md#recover-choices-in-a-delivery-checklist) the old build returned 1000. The new build and Firefox returned 1101. In Casey’s original task, Check handoff displayed Checklist complete after undo. |
| P2 | UX-259 | Open the sidebar with the last of 24 tabs active, press Ctrl+1 and then [Ctrl+9](classic-review/index.html#ux/472). Report 23 appears at the bottom of the list. [Reopen](classic-review/index.html#ux/473) the sidebar to reveal it again. Changing a title preserves manual scrolling. |
| P2 | UX-254 | At 110% the [resting address](classic-review/index.html#ux/466) leaves space for loading-schedule.html. The input still contains the complete value. [F6](classic-review/index.html#ux/467) selects the exact URL. A very long filename can itself be truncated. Only local files get this presentation. |
| P3 | UX-257 | From F6 press Tab to [Reset zoom](classic-review/index.html#ux/468). One ring identifies the button. Focusing the field still outlines the address. |

#### What recovery covers

Radio buttons are mutually exclusive. Classic had skipped them. The
checkbox filter also interpreted “loading pass” as a credential. A
standalone word in a longer checkbox caption can now qualify. The
stricter checks still apply to text, control names, values and credential
terms. Verify the [snapshot rules](shell-api.md) with the recovery suite.
A radio group is checked in full, including form owner, option position,
defaults, labels and values. A new choice takes precedence. No synthetic
input or change events are sent. Anonymous or duplicate options,
ineligible siblings and large groups can still prevent recovery. There
is no general warning when a page supplies too little information to
recover a field.

#### Limitations and comparisons

**UX-261 · P2.** On the repeated test both releases showed
[empty space](classic-review/index.html#ux/469) in the sidebar at the
first capture, about 850 ms after the pointer action. The
[next picture](classic-review/index.html#ux/470) showed the list. On
the first run the older version had rows at both samples. Measure first
paint separately from selection. The sidebar sequence compares Classic
versions. The Firefox replay used a horizontal strip and did not switch
tabs with Ctrl+1 and Ctrl+9 on this Linux session.

[16 sites](classic-review/index.html#sites/round29/visual) ·
[Visual observations](classic-review/observations-round29.tsv)

All 32 screenshots were captured. Focus, scroll and return stayed at
16, 11 and 16 in Classic and 16, 11 and 14 in Firefox. npm had styles
and a provenance warning. The crates.io description loaded again.
Discourse still showed a plain list. The preceding 50-site run includes
these pages. On 15 matched Classic loads the median moved from 1,009 ms
to 1,111 ms despite lower times on 11 pages. Baidu had no load time in
Classic. On 16 shared response probes the median fell from 12.8 to
12.4 ms, faster on six. Resident memory fell from 488 to 468 MiB, lower
on 15, still above the original 414 MiB. This shell change makes no
general performance claim.

#### Verification

Branch `origin/improvement/classic-daily-driver`. Commits
`3fe4ad82b60` checklist recovery, `8c1539cb7e5` sidebar and toolbar,
`eebf8b14560` comparisons. The release built in 17 seconds using
`./mach build --release -j 8` (SHA-256 prefix `53d26caeccc1`).
The unrelated local change in `components/script/coop.rs` was excluded.

* All 306 shell, 61 snapshot and 23 Find checks passed. The new tests
  also protect page choices, hidden and disabled siblings and private
  data. The release passed 32 text editing, 44 shell and three embedding
  unit tests, one navigation target, 38 accessibility and four context
  menu checks.
* All 4,552 WPT outcomes across 363 files matched the last pushed
  release, including existing failures. The scrollTo-zoom reference
  still failed. There was no engine change or new conformance score.
* The 18 general desktop cases, receiving, invoice, history, handoff,
  overflow, tab search, two window replays and the AT-SPI test passed.
  Firefox opened the regular and portable comparisons.
* Python lint, formatting and whitespace checks passed. Tidy still
  flags EyeDropper spec comments and WebIDL line endings, FFmpeg
  license checks, duplicate dependencies and advisories.

The next review should assess normal workflows independently. Outstanding
limitations include failed links that look visited, bookmark confirmation
away from the star, zoom per local document, interface scale, spelling
and live tab transfer across windows.

## Earlier investigation

20 December 2026 · Desktop review at `66a630e6e20`

## 21 December · Bulk close recovery

Classic separates **Close other tabs** from **Close tab** and shows the number affected. The
confirmation puts Cancel first. Closing a tab group uses the same flow. **Undo close** appears
on the strip for ten seconds and stays while hovered or focused. The menu and Ctrl+Shift+T can
still restore the last close after the button disappears.

In an isolated desktop window, closing two of three local HTTP pages and undoing restored
their order and the active page. Back reached the previous page in the restored tab. Both
the shortcut and the pointer button passed this sequence. The 26 fixture checks also exercise
group names, colors, folding, parent links, and a rename in a surviving group.

Recovery reloads eligible pages. Form edits and running page state can be lost. Private windows
skip recovery. Closing the last group leaves a new tab open.

## First implementation pass

The local release passed 16 simulated shell checks. In a separate desktop run under Xwayland,
Ctrl+T followed by Ctrl+Shift+A, typing “lines” and pressing Enter selected the existing
`lines.html` tab. The previous build searched the web. Ctrl+L, typing a draft and pressing
Ctrl+Tab switched to the new tab with a cleared field. The first new-tab capture briefly
showed an empty surface. Measure time to a usable home view under load in Phase 2.

I recaptured all five pilot pages with the new release and desktop preferences. CSS masking
restored the MDN icons. Rust’s introduction used a block-styled line break that created an
extra line. The reduced two-line example now measures 64 px, down from 96 px. The slant of
Rust’s section headings still differs. See the [focused test results](measurement-notes.md#20-december-2026-line-breaks-and-image-masks).

The review below records the original behavior. Classic now keeps the selected title visible when its group folds, retains tab titles in crowded windows and provides a searchable tab list. A title-only update edits the existing tab in place. The bookmark overflow menu includes entries beyond the old 40-item limit. Keyboard users can open the tab menu with Shift+F10 and dismiss it back to the originating tab. Reload honors the tab under the pointer. Switching tabs dismisses an unfinished address edit. Recovering that draft on return remains open.

The first regression probe uses 14 tabs and 45 bookmarks in a 720 px window. Check that a background title change preserves all tab nodes and scroll position, filtering to a single title emits the correct selection, zero matches plus Enter emits no navigation, Escape clears the combobox state, switching tabs clears the old query, and bookmark 41 is reachable. The next headed checks are click retention during load, screen-reader output and recovery from a bulk close.

Start with the moment a person has several pages open, one is slow, and they need to get back to work. Can they identify the right tab, interrupt a load, edit a URL, and return to the page with one predictable action each? Make that sequence the first release test. In parallel, establish a repeatable Firefox comparison so the next engine changes follow visible breakage.

Classic already has useful foundations. The two-row frame leaves room for content, the menu groups related actions and shows shortcuts, and a strong focus ring is visible on its first keyboard-selected entry. Keep those. Give the existing tab switcher and menu familiar, visible entry points. Preserve Chromeless as an independent design space. Shared engine and shell API changes need a smoke test in both layouts.

## What the evidence covers

- Reviewed current [Classic HTML](../../ports/servoshell/desktop/chrome.html), [shell bridge](../../ports/servoshell/desktop/chrome.rs), [desktop input](../../ports/servoshell/desktop/headed_window.rs), [product brief](../../PRODUCT.md) and [design system](../../DESIGN.md).
- Rendered current HTML in the installed Armature engine `10255f234dc` with synthetic browser messages at 1280, 720 and 420 × 720, light theme. These fixtures exercise real layout and JavaScript. Window input routing, assistive technology and compositor timing require a headed build. The installed engine predates the checkout.
- Captured five public pages in Firefox 162.0.1 and Armature at 1280 × 800 with fresh profiles. The images show a single moment per configuration. Capture triggers differ. No load times, current-build site scores or human task success rates can be inferred.
- The persona walks use Impeccable’s critique rubric and Armature’s two audiences. They are expert predictions to test with people.

## Phase 1 · Make navigation predictable

**Check for wrong-tab navigation before changing the strip.** In the 720 px fixture, focus the address of Issue 1, replace it with “proposed destination”, dispatch input, and deliver a tab update selecting Issue 2. The field stayed focused with the first tab’s draft. A synthetic Enter emitted `navigate` with the draft and no tab ID. [The bridge](../../ports/servoshell/desktop/chrome.rs#L1450) queues Go, which [uses the active WebView](../../ports/servoshell/window.rs#L359). A physical pointer press can close the field earlier. Verify Ctrl+Tab, pointer switching and an externally selected tab separately in the headed browser. If reachable, prioritize this over cosmetic changes. Restore the destination tab’s own field and reject stale submissions. Switching back should recover the original draft.

**Check focus after dismissal.** In the same fixture, focusing the menu button, sending the summon event and dispatching Escape on the first item hid the menu and emitted `focusPage`. The DOM still reported a div as active immediately afterward. Verify the next Tab and screen-reader announcement after the shell responds. Returning to the page makes sense for a shortcut invoked from content. A toolbar invocation should return to its button.

**First patch — keep tabs identifiable.** In the 720 px fixture the strip showed New tab and 13 identical G icons for different GitHub issues. At 420 px it showed seven identical G icons beside the current tab. The first lost title matters more than the overall number of tabs.

- `renderStrip` switches the entire strip to narrow mode when 64 × tab count exceeds window width minus 60. That happens at 11 tabs at 720 px and 20 at 1280 px. The rule ignores group chip widths. CSS hides all titles, including the active title. The strip clips overflow and handles wheel input.
- Measure remaining strip width after fixed controls and groups. Keep a readable active title and a minimum title width for neighbors. Scroll excess tabs, show overflow affordances, and expose the existing searchable switcher beside + with its Ctrl+Shift+A hint. Keep a visible active indicator when folding a group. Preserve manual scroll position on background updates.
- Test 1, 8, 14 and 40 tabs, repeated hosts, long RTL titles, groups, keyboard traversal and middle-click close. Pass when the selected page stays identifiable and every offscreen tab can be reached by pointer and keyboard without memorizing a shortcut.

**Second patch — give typing a dependable destination.** The home search field is a button that moves focus to the toolbar. Home also intercepts single printable keys and manually copies the first one. The address field collapses selections on press to work around engine behavior. A user trying to paste into the apparent field or compose text has several paths to the same operation.

- Give Ctrl+T a focused, editable address field immediately. Try removing the duplicate home field in a prototype. Compare against a genuinely editable home field with one shared query model. Test right-click paste, Ctrl+V, first character, drag selection, double-click word selection, IME composition and Escape. Pick the simpler version that passes all paths.
- Specify focus ownership for page, field, menu, sidebar and dialog. Escape dismisses one layer and restores its invoker. A page click places the caret on the first click. Background changes preserve the draft, caret and selection. Bind drafts to their originating tab and test redirects and tab switches mid-edit.
- The address combobox declares expanded even at rest. The 720 px probe returned expanded=true with no surface open. Bind expanded and active descendant to the visible list and clear stale references on close. Verify the spoken result, selected tab and focus return with a screen reader. Test page shortcuts separately from shell shortcuts.

**Third patch — make interruption and recovery obvious.** The @ mark opens the menu and also appears as branding and a loading motif. Use a conventional menu glyph with the existing accessible label. Keep the mark on home. Give Reload a distinct Stop state while loading, route cancellation through the shell API and document it. Expose Retry on failure and retain the requested address for correction. Verify cancellation during redirects, stale completion after a tab switch and Escape with suggestions open.

**Fourth patch — preserve access to saved work.** At 720 px five of twelve bookmark buttons fit. Focusing the sixth in an isolated probe scrolled the toolbar by 31.5 px, silently replacing the visible row. The single clipped row wraps extra items and `renderBookbar` limits construction to 40. Reserve an overflow button, list the remainder in order and keep clipped controls out of keyboard traversal. Reuse the sidebar for the full collection. Test items 6 and 41, resizing while focused and returning from the sidebar. Expose undo after closing a group, with its count and a way to restore order and selection.

Method: dual-agent (A: /root/design · B: /root/evidence)

### Independent Classic review

The empty view has a clear starting point. The 420 px menu groups 12 actions into five sections and highlights the keyboard selection. The hardest transition is returning to a specific page as the strip fills. A mistaken bulk close then forces repeated recovery actions. Preserve readable titles and make bulk close reversible as a unit.

The design reviewer scored Classic **26/40 (Acceptable)**. This is a heuristic judgment. The evidence reviewer verified tab and bookmark behavior in fixtures. The source detector identified three minor corner-radius exceptions. The narrow-screen occlusion warnings correspond to an open menu intentionally covering home content.

| Heuristic | Score out of 4 | Findings to address for the next point |
|---|---:|---|
| Status visibility | 3 | F4 |
| Real-world match | 3 | F12 |
| Control and freedom | 2 | F3, F6 |
| Consistency | 3 | F8 |
| Error prevention | 2 | F2, F3 |
| Recognition | 2 | F1, F7 |
| Efficiency | 3 | F5 |
| Minimalism | 3 | F11 |
| Error recovery | 3 | F10 |
| Help | 2 | F9 |

### All Findings

| ID | P | H | Where | What | Fix |
|---|---|---|---|---|---|
| F1 | P1 | 6 | Tab strip | 13 identical inactive icons at 720 px | Keep active title and expose tab search |
| F2 | P1 | 5 | Tab menu | Close other tabs sits beside Close tab with the same icon | Separate, show count and undo together |
| F3 | P1 | 3 | Group row | One action closes a group | Restore name, order and selection in one undo |
| F4 | P2 | 1 | Strip edges | Hidden overflow lacks a cue | Show scroll controls when needed |
| F5 | P2 | 7 | Tab context menu | Custom menu depends on secondary mouse down | Handle Menu and Shift+F10 |
| F6 | P2 | 3 | Main menu | Escape loses the invoking control | Restore keyboard focus to opener |
| F7 | P2 | 6 | Bookmark bar | Focus silently scrolls clipped rows | Offer explicit overflow |
| F8 | P2 | 4 | History and Bookmarks | Menu opens sidebar while commands open a temporary panel | Name the persistent action explicitly |
| F9 | P2 | 10 | Toolbar | Brand mark obscures the menu entry point | Use a familiar menu glyph and Alt hint |
| F10 | P2 | 9 | Downloads | Failure cause relegated to hint | Show cause alongside Retry |
| F11 | P3 | 8 | New tab menu | Find and Save have ambiguous targets | Gate on meaningful content |
| F12 | P3 | 2 | Menu arrows | Downloads and All commands imply submenus | Use a consistent destination cue |

Jordan’s first hurdle is locating Settings. Sam needs a keyboard path to the tab menu. Alex needs one-step recovery of a closed group. The maintainer needs consistent sidebar behavior when alternating shortcuts and pointer actions. Test whether keeping the active title saves more time than showing additional icons.

### Persona walkthroughs

| Person and starting condition | Where the task gets difficult | Acceptance test |
|---|---|---|
| Jordan, first launch with a copied address | Two search prompts look editable. The larger one moves input elsewhere. The @ button gives little clue where Settings lives. | Paste through the pointer menu, navigate, then find Settings without coaching. Record wrong clicks and time to first successful navigation. |
| Alex, keyboard-heavy user comparing issues | Identical icons erase the distinction between issues. Selecting another tab may move the strip. | Find issue 10 among 14, open a link in the background, close and reopen it. Record wrong tabs and lost scroll position. |
| Sam, keyboard and screen reader | The field can announce a list while closed. A keyboard-opened menu can hand focus to the page on dismissal. | Open suggestions, dismiss, open menu, dismiss, return to page. Speak the correct state at every step and keep focus visible. |
| Armature maintainer, alternating mouse and keys in a tiled window | A background load changes the strip while a click or URL edit is in progress. Switching to History also consumes page width. | At 720 px, press a tab, update another title before release, then edit a URL while downloads update. Exactly one intended action, intact draft and stable caret. |
| New evaluator testing a slow site | A spinner shows activity but the toolbar still offers Reload. Repeated clicks may restart the wait. | Interrupt one slow load, recover the address and navigate elsewhere without closing the tab. |

Recruit five fresh testers for a first formative round plus the maintainer for a week of everyday use. Start each task from a prepared profile, give a goal without naming controls, and alternate browser order. Log completion, assistance, misclicks, focus losses and the first sentence describing confusion. Use four of five unaided completions per task as a provisional redesign trigger. Any data loss, wrong-tab action or keyboard trap blocks release even if rare.

## Phase 2 · Measure the wait and keep Classic responsive

Begin instrumentation alongside Phase 1. Separate the time until the browser acknowledges an action from the time until the site becomes usable.

**Reproduced work amplification.** In the 720 px fixture, save references to the 14 tab elements and 27 SVGs in Classic and home. Call `updateChrome` with only tab 11’s title changed. All 14 tab elements and 27 SVGs became disconnected. This measures replaced nodes. Its contribution to latency remains open.

1. Instrument input receipt, command dispatch, state delivery, DOM update, layout and first presented frame using a shared action ID. Count replaced nodes, forced geometry reads, message bytes, persistence time and frames missed. Repeat with 1, 14 and 40 tabs, idle and during loading.
2. In `renderStrip`, update by stable tab ID. On a title-only change update one text node and accessible name. Preserve focus, hover, pressed targets and scroll. Test pointer down → background title change → pointer up. Require zero unrelated tab replacements.
3. `reportClassic` calls `refreshIcons`, which clones non-hovered SVGs to work around stale hover. Reduce the hover bug to an engine test, then narrow the workaround. Batch geometry reads after writes. Verify hover clears and clicks survive. Measure before removing any workaround.
4. `update_browser` builds a state object containing history, downloads and bookmarks and compares it before delivery. Measure construction, saving and serialization independently. Split high-frequency updates only if traces show material cost. Preserve ordering across navigation and profile changes.
5. For sites, trace DNS, connect, first byte, blocking CSS/scripts, font and image completion, script execution, layout, paint and presentation. Compare fresh and warm visits. A late first byte calls for a network investigation. An early response and late text call for resource and main-thread traces. A usable page with sticky browser controls points back to the shell.

**Suggested budgets to calibrate on reference hardware.** For 100 repeated local actions per condition, target p95 under 100 ms to visible feedback for Ctrl+L, opening a menu and switching to a resident tab. Track stalls over 250 ms, peak process-tree memory, idle CPU and scroll frame intervals. Require zero lost actions. For sites rank by absolute delay and paired ratio, flag a median gap over 500 ms and 1.5× Firefox. Repeat flagged cases before scheduling fixes. Record machine load and run timing trials in quiet reserved windows.

## Phase 3 · Compare 50 real sites

### Pilot observations and first debugging queue

| Page | What the paired images show | Next discriminating check |
|---|---|---|
| MDN CSS | Armature shows solid black squares at navigation arrows and sidebar controls. Some inline text is fragmented near the lower edge. | Inspect one icon’s pseudo-element, computed mask, asset response and painted bounds. Reduce to a local case. Investigate inline wrapping separately. |
| Rust homepage | Extra vertical space splits the two-line introduction and shifts the green section down. Section headings differ in slant. | Compare loaded font faces, weight/style, line boxes and break markup. Repeat with a fixed local font and explicit line height. |
| Wikipedia portal | Main globe and search align closely. Armature exposes a language list below search. Firefox shows project links and a campaign overlay. | Match campaign and toggle state, inspect visibility and initialization, then expand and collapse the selector in both browsers. |
| GitHub Servo repository | File tree structure is similar. Commit metadata is populated in one capture and placeholders remain in the other. | Wait for the same row to populate, open a directory and navigate back. Record errors and time to action separately. |
| Hacker News | Similar header, story order and density. | Use as a simple control for link activation, scrolling and back-position restoration. |

**Harness correction.** Default headless Armature logged “IntersectionObserver is not defined” on GitHub. [Desktop preferences](../../ports/servoshell/prefs.rs#L141) enable adopted stylesheets, IntersectionObserver and popovers. Repeating with those flags removed that error. The first pass saved PNGs but hit the process timeout without `-x`. The second used `-x` and all five exited successfully. Track screenshot success and process exit independently. Derive preferences from the tested build and confirm failures in a real Classic window.

### Proposed fixed cohort

Each row has five distinct sites. These are candidate journeys chosen for coverage. Freeze exact URLs, expected landmarks and action outcomes in a versioned manifest after checking availability. The first five pilot pages are included. Use public pages and owned test fixtures for any sign-in or editing work.

| Workload | Sites | Task and observable result |
|---|---|---|
| Search | Google, Bing, DuckDuckGo, Brave Search, Startpage | Search for “Rust language”, open a result, return to the same query. |
| Reference | Wikipedia, MDN, Rust, Python docs, Can I Use | Find a topic, follow a section link, verify target and back position. |
| Developer tools | GitHub, GitLab, Stack Overflow, npm, crates.io | Open a project or question, change a view and follow a nested link. |
| News | Hacker News, BBC, Reuters, The Guardian, AP | Open an article, scroll past media and return to the same list position. |
| Community | Reddit, Bluesky, Mastodon.social, Discourse Meta, Lobsters | Open a thread and reveal replies. Record sign-in gates separately. |
| Shopping | Amazon, eBay, Etsy, IKEA, Best Buy | Search, filter, open a product and change its image. |
| Media | YouTube, Vimeo, Twitch, SoundCloud, Internet Archive | Start public media, observe progress, pause and seek where supported. |
| Maps and graphics | OpenStreetMap, Google Maps, Mapillary, Wikimedia Commons, Photopea | Pan or zoom a map or image and verify a changed viewport. |
| Productivity | Google Docs, Notion, Figma, Trello, Excalidraw | Open a prepared public example, navigate or select content, test editing on disposable copies. |
| International text | NHK, Naver, Baidu, Al Jazeera Arabic, Hindi Wikipedia | Open a story or article and check shaping, direction, selection and wrapping. |

### Capture and scoring protocol

1. Pin release revision, Firefox version, executable hashes, flags, locale, timezone, font inventory, graphics backend, scale, color scheme, network region and profile state. Use equal **content** viewports at 1280 × 800 and 720 × 800, DPR 1. Test the full Classic window separately. The privileged chrome WebView is hidden from WebDriver per the [shell API](shell-api.md). Drive page tasks via WebDriver and shell tasks via desktop input or a dedicated test harness.
2. Alternate Firefox-first and Armature-first pairs. Run five cold pairs per site and one immediate warm revisit per cold visit. Use independent fresh profiles for cold trials. Keep startup and in-process navigation separate. Validate that automation itself does not change served content.
3. Capture at 1 s, 3 s, landmark ready, after the action and on a 30 s timeout. Check that the landmark is visible, unobstructed and actionable. Record final URL, redirects, errors, response status, failed resources, viewport, timestamps and exit reason. Use an external monotonic clock and presented frames to cross-check in-page timing.
4. Preserve raw pairs. Align by landmark and compare text bounds, line breaks, missing assets, clipping, occlusion and screenshot differences. Mask only documented dynamic regions after reviewing raw captures. Label divergent content, consent, challenges, outages and automation failures separately. Keep every attempted site in the ledger.
5. Give each journey one functional outcome (pass, impaired, blocked, unassessable) and one visual grade (matched, cosmetic, disruptive, unusable). Publish counts out of 50, paired sample size and reasons for exclusions. Report median cold and warm times for successful matched journeys with failure counts adjacent. Never let a fast error page improve the speed figure.
6. Reproduce the highest-impact failures on the current release build. Cluster by shared cause and affected journeys. Prioritize lost work and blocked tasks, then widespread disruptive visuals, then cosmetic differences. Reduce each confirmed cause to a deterministic regression case. Use the targeted WPT and measurement workflow for conformance-affecting fixes.

## Phase 4 · Keep improvements measurable

Run local focus, overflow, cancellation and background-update fixtures on every shell change. Run the five pilot journeys plus one search, shopping, community, media and map journey nightly. Run the full cohort weekly and before releases. Keep a previous-build comparison so a Firefox change or site rollout can be investigated.

Publish a separate usability table alongside WPT with build IDs, task completion, blocked sites, disruptive visuals, paired timing coverage, shell p95 and links to evidence. Start with a baseline. Require reproducible new blockers to be resolved before release. Recheck the persona tasks after each interaction change and review the maintainer’s top three recurring interruptions weekly.

**First milestone:** a person can open a new tab, paste or compose a query, identify one of many similar tabs, stop a stalled load and recover a closed tab without assistance. Demonstrate it in a headed Classic build while a background page updates. Attach the input trace, the five matched site pairs and the first reduced rendering case.
