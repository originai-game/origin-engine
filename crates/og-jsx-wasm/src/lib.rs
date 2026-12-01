//! The JSX compiler as a wasm-bindgen module (`packages/engine/src/jsx.ts`
//! loads it): nsh-jsx, the compiler `og build` reaches through the native
//! addon (og-host-node's `og_node_jsx`), with the same reply.

use og_api::wire::{self, NativeJsxOutput};
use wasm_bindgen::prelude::*;

/// Compiles the module at `path` (its extension picks TypeScript and JSX)
/// with text `source`; `hot` keeps component identities for hot
/// replacement. OGWire `Result<NativeJsxOutput>`; a source map remains a
/// JSON document. A panic in the compile traps: the loader reports it
/// naming the file and instantiates the module again.
#[wasm_bindgen]
pub fn og_jsx_compile(path: &str, source: &str, hot: bool) -> Vec<u8> {
    wire::encode_result(
        nsh_jsx::compile_with_hot(path, source, hot.then_some(path)).map(|m| NativeJsxOutput {
            code: m.code,
            map: m.map,
            warnings: m.warnings,
        }),
    )
}
