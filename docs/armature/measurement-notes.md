# Armature: how the conformance numbers were measured

Notes on the table in the [README](../../README.md).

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

## SVG rerun history

On 30 November 2026, two headless runs on the unified SVG implementation each covered 1,823 tests,
including 1,422 SVG tests. Among the SVG tests, the default run scored 88.34% and the run with
`layout_servo_svg_enabled` scored 89.18%. On the 1,401 SVG IDs shared with Firefox 161.0, the same runs
scored 88.63% and 89.48%, respectively. Firefox scored 89.73% on those IDs.

On 29 November 2026, `./mach test-wpt --release --processes 8 svg` and the same command with
`--pref layout_servo_svg_enabled` each ran 1,422 tests. The comparison uses the 1,401 IDs present in the
[Firefox 161.0 stable Ubuntu 22.04 report](https://storage.googleapis.com/wptd/67903cd58bad06f6eb145dd58c5ff2822b5204b8/firefox-161.0-linux-22.04-b41e66179d-summary_v2.json.gz).
On those IDs the integrated renderer scored 88.482% with the pref off and 89.274% with it on. Firefox scored
89.728%. Before integration, two native runs scored 89.702% and 89.202%, with all differences between those runs
coming from text reftests. The native SVG renderer is opt-in while the [remaining stages](svg-native.md#plan) are
in progress.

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
