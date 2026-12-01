//! `og build`'s JSX compile (packages/engine/src/node/build.ts's plugin,
//! docs/ui.md §7): a game's `.tsx`/`.jsx`
//! module to JS calling the UI renderer, by nsh-jsx.

// napi registers the exports outside `cfg(test)` only.
#![cfg_attr(test, allow(dead_code))]

use napi::bindgen_prelude::Uint8Array;
use napi_derive::napi;
use og_api::wire::{self, NativeJsxOutput};

/// OGWire Result<NativeJsxOutput>; a source map remains a JSON document.
#[napi(js_name = "og_node_jsx")]
pub fn og_node_jsx(path: String, source: String, hot: Option<bool>) -> Uint8Array {
    // A panic in the compile is the compile's bug: `og build` reports it
    // naming the file instead of the process aborting.
    let compiled = std::panic::catch_unwind(|| {
        nsh_jsx::compile_with_hot(
            &path,
            &source,
            hot.unwrap_or(false).then_some(path.as_str()),
        )
    })
    .unwrap_or_else(|_| {
        Err(format!(
            "{path}: the JSX compiler failed on this file (a compiler bug)"
        ))
    });
    wire::encode_result(compiled.map(|m| NativeJsxOutput {
        code: m.code,
        map: m.map,
        warnings: m.warnings,
    }))
    .into()
}
