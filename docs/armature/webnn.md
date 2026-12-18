# Armature: WebNN

Detail behind the WebNN row of the [README](../../README.md) conformance table: what Armature changed and what is still missing. Other areas are listed in [the index](README.md).

## What has been done

- **[Web Neural Network API](https://webmachinelearning.github.io/webnn/)** (`navigator.ml`), behind the `webnn`
  Cargo feature (on in servoshell's default build) and the `dom_webnn_enabled` preference (off by default; on for
  WPT). All of `ML`, `MLContext`, `MLGraphBuilder` (every operator), `MLGraph`, `MLOperand` and `MLTensor` are
  implemented except the `GPUDevice` overloads. Graphs are validated and recorded on the script thread with the
  [rustnn](https://github.com/rustnn/rustnn) crate and compiled and run on a WebNN thread. ONNX Runtime is loaded
  on demand (`libonnxruntime.so`, or `ORT_DYLIB_PATH`) and shares a small thread pool across all graphs. In the
  30 November 2026 run, `webnn/` scored 90.23% across 598 tests and passed 12,776 of 13,755 subtests.
- **Settings → AI → WebNN backend** lists the available runtimes. The choice applies to new contexts in the current
  session. Automatic tries ONNX Runtime first and falls back to LiteRT when the build includes it. An explicit
  unavailable choice rejects with `NotSupportedError`. To set a startup preference, use
  `--pref dom_webnn_backend=onnx` or `--pref dom_webnn_backend=litert`.
- Build with `./mach build --release --features webnn-litert` to include the LiteRT CPU backend. The build needs
  `flatc` and the native LiteRT libraries. See the [rustnn LiteRT setup](https://rustnn.github.io/rustnn/integration/litert/)
  for library installation and loading options.

## What has not been done

- WebNN: rustnn accepts some operator arguments the specification rejects. In the initial run, this accounted
  for 765 of the 983 failing `webnn/` subtests, mostly in `conv2d`, `convTranspose2d`, pooling, recurrent and
  normalization validation.
  About 90 subtests differ from the expected values by more than the allowed ULP distance. `opSupportLimits()`
  reports rustnn's generic limits with the unsupported LiteRT recurrent operators marked unavailable. Exact
  operator data type and rank limits still need backend-specific reporting. The tested runtimes run on the CPU.
  `createContext(GPUDevice)`,
  `createExportableTensor()`, `exportToGPU()` and `MLGraph.devices` are missing, and `MLNumber` arguments are typed
  `any` because the bindings don't support `bigint`.
