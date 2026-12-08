/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::OnceLock;

/// Initialize the shared ONNX Runtime before constructing a WebNN or speech session.
pub(crate) fn ensure_runtime() -> Result<(), String> {
    static RUNTIME: OnceLock<Result<(), String>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            let path = std::env::var_os("ORT_DYLIB_PATH")
                .filter(|path| !path.is_empty())
                .unwrap_or_else(|| default_runtime_library().into());
            let environment = ort::init_from(&path)
                .map_err(|error| format!("Could not load ONNX Runtime from {path:?}: {error}"))?;

            // A page may create many graphs. Bound their combined CPU use with one shared pool.
            let threads = std::thread::available_parallelism()
                .map_or(1, |threads| threads.get())
                .min(4);
            let thread_pool = ort::environment::GlobalThreadPoolOptions::default()
                .with_intra_threads(threads)
                .and_then(|options| options.with_inter_threads(1))
                .and_then(|options| options.with_spin_control(false))
                .map_err(|error| format!("Could not configure ONNX Runtime: {error}"))?;
            environment
                .with_name("Armature")
                .with_telemetry(false)
                .with_global_thread_pool(thread_pool)
                .commit();
            Ok(())
        })
        .clone()
}

fn default_runtime_library() -> &'static str {
    if cfg!(target_os = "windows") {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    }
}
