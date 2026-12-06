// The JSX compiler without the native addon (`@origingame/engine/jsx`,
// docs/ui.md §7): crates/og-jsx-wasm, the compiler `og build` runs, as a
// wasm module a browser, a Worker or a bundler plugin loads.
//
//   import { loadJsxCompiler } from "@origingame/engine/jsx";
//   const jsx = await loadJsxCompiler();
//   const out = jsx.compile("src/hud.tsx", source);
//   if (out.ok) run(out.value.code);
//
// The module is `dist/jsx/og-jsx_bg.wasm` beside its wasm-bindgen glue
// (`scripts/build-jsx.sh`); a host that serves it elsewhere, or cannot fetch
// a `file:` URL (Node), passes its location or its bytes. No other I/O.

import { decodeWire } from "./runtime/wire.ts";
import type { Result } from "./runtime/result.ts";
import type { NativeJsxOutput } from "../types/internal.d.ts";

/** Where the compiler's wasm is: its URL, a fetch of it, its bytes or its compiled module. */
export type JsxWasm = URL | string | Response | Promise<Response> | BufferSource | WebAssembly.Module;

export interface JsxCompiler {
  /**
   * The module at `path` (its extension picks TypeScript and JSX) compiled to JS that calls the UI
   * renderer, with its source map; `hot` keeps component identities for hot replacement.
   */
  compile(path: string, source: string, hot?: boolean): Result<NativeJsxOutput>;
}

interface Glue {
  default(input: { module_or_path: JsxWasm }): Promise<unknown>;
  initSync?(input: { module: WebAssembly.Module }): unknown;
  og_jsx_compile(path: string, source: string, hot: boolean): Uint8Array;
}

/** Loads the compiler: one instance, made again after a compile trapped. */
export async function loadJsxCompiler(wasm?: JsxWasm): Promise<JsxCompiler> {
  // Named at run time: the glue exists once scripts/build-jsx.sh ran.
  const glueUrl = new URL("../dist/jsx/og-jsx.js", import.meta.url).href;
  const glue = (await import(glueUrl)) as Glue;
  const compiled = await module(wasm ?? new URL("../dist/jsx/og-jsx_bg.wasm", import.meta.url));
  await glue.default({ module_or_path: compiled });
  let poisoned = false;
  let recovering: Promise<void> | null = null;
  const reset = () => {
    if (typeof glue.initSync === "function") {
      try {
        glue.initSync({ module: compiled });
        poisoned = false;
        return;
      } catch {
        // Browser main thread may forbid sync instantiation > 4 KiB; serialize async reset instead of racing.
      }
    }
    poisoned = true;
    if (!recovering) {
      recovering = glue.default({ module_or_path: compiled }).then(
        () => {
          poisoned = false;
          recovering = null;
        },
        () => {
          recovering = null;
        },
      );
    }
  };
  return {
    compile(path, source, hot = false) {
      if (poisoned) {
        return { ok: false, reason: `${path}: the JSX compiler is still resetting after a previous trap; retry once ready` };
      }
      try {
        return decodeWire<Result<NativeJsxOutput>>(glue.og_jsx_compile(path, source, hot));
      } catch (error) {
        // A trap leaves the instance's memory corrupted: re-instantiate synchronously before returning,
        // or block subsequent calls while async recovery completes.
        reset();
        return { ok: false, reason: `${path}: the JSX compiler failed on this file (a compiler bug): ${String(error)}` };
      }
    },
  };
}

/** Compiled once, so an instance made again after a trap fetches nothing. */
async function module(wasm: JsxWasm): Promise<WebAssembly.Module> {
  if (wasm instanceof WebAssembly.Module) return wasm;
  if (wasm instanceof URL || typeof wasm === "string") wasm = fetch(wasm);
  if (wasm instanceof Promise || wasm instanceof Response) return WebAssembly.compileStreaming(wasm);
  // A compiled module was answered above; TypeScript cannot tell its empty interface from bytes.
  return WebAssembly.compile(wasm as BufferSource);
}
