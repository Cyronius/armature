# Armature: DOM and web APIs

Detail behind the DOM and web APIs row of the [README](../../README.md) conformance table: what Armature changed and what is still missing. Other areas are listed in [the index](README.md).

## What has been done

- **WICG [Observable API](https://wicg.github.io/observable/)**, behind the `dom_observable_enabled` preference
  (off by default; enabled for the tests by `tests/wpt/meta/dom/observable/__dir__.ini`): `Observable`, `Subscriber`,
  `EventTarget.when()`, every operator, and `Observable.from()` for Observables, iterables, async iterables and
  promises. `tests/wpt/tests/dom/observable` went from 523 failing subtests to 1.
- **`ProcessingInstruction` attributes** (`getAttribute()`, `setAttribute()` and friends), behind the
  `dom_processing_instruction_attributes_enabled` preference: all 140 focused subtests pass. An
  `xml-stylesheet` processing instruction now updates its style sheet when inserting or removing the document
  element changes whether the instruction is in the prolog.
- **Events**: `DragEvent`, `DeviceMotionEvent` and `DeviceOrientationEvent` and their `createEvent()` aliases; the
  `<body>`/`<frameset>` window event-handler attributes now forward `onblur` and the frameset handlers.
- **MIME types**: `Blob`/`File` types now parse and serialize as MIME types per the MIME Sniffing standard, so
  `new Blob([], {type})` keeps parameter-value case, quotes values that need it, and rejects invalid types.
  Request and Response `blob()` preserve MIME parameter values, including their case and non-ASCII characters,
  and navigation quotes parameters it re-parses (so `charset` is no longer lost). DOM `Headers` keeps the control
  bytes permitted by Fetch even when the HTTP library cannot store them; this makes 186 more MIME parsing subtests
  and nine header normalization subtests pass. `mimesniff/mime-types/parsing` went from 1,916 failing subtests to
  1,208, then to 4.
- **WebCrypto hybrid KEMs**: MLKEM768-P256 and MLKEM1024-P384, next to the existing MLKEM768-X25519. The
  `WebCryptoAPI/modern-algos` tests have no failures left (2,036 fixed).
- **Streams**: async iteration of `ReadableStream` (`for await`, `values()`) and `ReadableStream.from()`, built on new
  generic support for `async_iterable` declarations in the WebIDL code generator: 320 failing subtests down to 0.
- DOM event dispatch now skips listeners when either the event target's node document or the listener callback's
  document is no longer fully active. This also follows a node's current document after adoption. Seventeen
  previously failing subtests across the removed-frame, navigated-frame, and adopted-node event tests now pass,
  as does the detached-document `EventTarget.when()` subtest.
- Real pointer clicks on disabled form controls are suppressed even when hit testing lands inside the control's
  shadow tree. Servoshell no longer treats an open `<select>` menu as a WebDriver user prompt. All nine subtests in
  the disabled-element event dispatch test now pass, including clicks on disabled and re-enabled controls.
- WebDriver clicks on options in a single-select control now set the clicked option's selectedness. The full
  option-click test file passes all 11 subtests, including five that previously failed for single-select controls.
- `AbortController.abort()` now rethrows an exception from an abort algorithm, and `Document.contentType` returns only
  the essence.
- `Node.moveBefore()` now runs the children changed steps for both the old and the new parent, like removing and
  inserting a node do. Live collections such as `childNodes` no longer keep stale cached entries after a move,
  including a move within the same parent. `dom/nodes/moveBefore/Node-moveBefore.html` passes.
- XPath expressions that fail to resolve a namespace prefix throw a `NamespaceError` with a message describing the
  cause, like the other XPath parse failures. `XPathExpression.evaluate()` and `XPathResult.iterateNext()` also
  describe their failures: an unsupported context node type, an expression that cannot be evaluated, and a document
  modified after the result was created.
- Cross-origin property denials throw a `SecurityError` whose message names the property and the access (`get`,
  `set`, `define`, `delete`, `call`) instead of leaving the message empty.
- `EventTarget.dispatchEvent()` throws an `InvalidStateError` whose message says whether the event is already
  being dispatched or is not initialized.
- The `Worker` and `SharedWorker` constructors throw a `SyntaxError` with a message when the script URL cannot be
  parsed, instead of leaving the message empty. The `EventSource` constructor does the same.
- `FileReader` and `FileReaderSync` describe their `InvalidStateError` and `NotReadableError`, and the Blob/File
  part processing no longer carries an error path that could never fail.
- `VTTCue`, `VTTRegion` and `TextTrack` describe their `IndexSizeError` and `NotFoundError`: the cue and region
  setters say which attribute must be between 0 and 100, and `removeCue()` says the cue is not in the track.
- Transferring a `ReadableStream`, `WritableStream` or `TransformStream` that is locked throws a `DataCloneError`
  whose message names the stream instead of leaving the message empty.
- `TimeRanges.start()` and `TimeRanges.end()` describe their `IndexSizeError`: the message names the out-of-range
  index.
- `StereoPannerNode` and `OscillatorNode` describe their constructor and setter errors: the stereo panner says
  which channel count or mode it rejects, and setting the oscillator type to `custom` points at
  `setPeriodicWave()`.
- `PannerNode` describes its constructor and `coneOuterGain` setter errors: the constructor names the rejected
  channel count or mode and the out-of-range `coneOuterGain`, and the setter says `coneOuterGain` must be in
  `[0, 1]`.
- `AnalyserNode` describes its `IndexSizeError`s: the constructor and `fftSize` setter say an FFT size must be a
  power of two between 32 and 32768, the decibel setters say how `minDecibels` and `maxDecibels` must relate, and
  `smoothingTimeConstant` must be between 0 and 1.
- `AudioBuffer` describes its errors: the constructor says the channel count and length must be positive and the
  sample rate must be supported, `getChannelData()` and the copy methods say which index is out of range, and the
  copy methods also say when the channel data buffer is detached or cannot be copied.
- `AudioBufferSourceNode.set buffer` says the buffer has already been set when it throws `InvalidStateError`.
- The default abort reason is an `AbortError` DOMException whose message says the signal was aborted, and
  `AbortSignal.timeout()`'s reason is a `TimeoutError` whose message says the signal timed out, instead of both
  leaving the message empty.

## What has not been done

- Four `mimesniff` Request/Response cases involving commas in `Content-Type` still fail. The network HTTP library
  cannot send control bytes that Fetch accepts in DOM headers, so the header-value round-trip tests still fail.
  One `response-consume` subtest expects the generated `URLSearchParams` charset to be `utf-8`, while Fetch specifies
  `UTF-8` and MIME serialization preserves parameter case.
- `TextEncoder.encodeInto()` and `TextDecoder` streaming into a `SharedArrayBuffer` (about 210 subtests) fail because
  Servo has no cross-origin isolation, so shared memory is off in every global.
- Fetch priority hints are reflected in the DOM but do not yet affect network request scheduling.
