// The web host binding: the wasm-bindgen module of crates/og-host-web
// (origin-engine.js + origin-engine_bg.wasm, `--target web`). Column views
// are typed arrays over the module's `memory.buffer` at the byte offsets the
// host answers, so a system writes engine memory directly. Runs in the engine
// Worker (worker.ts) and anywhere else wasm runs (the cross-host test runs it
// under bun).

import { ARRAYS, bindHost, boundHost, type ColumnArray, type HostBinding } from "../runtime.ts";
import { decodeWire, encodeWire, encodeWireRefused } from "../runtime/wire.ts";
import type { MemoryColumn } from "../../types/internal.d.ts";
import type { Result } from "../runtime/result.ts";
import type { HostAbi } from "../generated/abi.ts";
import bindings from "../../types/bindings.json" with { type: "json" };
import { fetchModuleHost, instantiateSplit, type ModuleHost } from "./split.ts";
import { fetchResource } from "./fetch.js";
import { ENGINE_BUILD } from "../build-identity.ts";

export { fetchModuleHost, loadEngineModules, loadedEngineModules, settleEngineModules, type ModuleHost } from "./split.ts";

interface CallDecl {
  readonly symbol: string;
  readonly module: string;
  readonly returns: string;
  readonly publish: boolean;
}

/**
 * A publish build exports only the player-facing members (the commands
 * module and the probe's other members are compiled out). The runtime binds
 * every symbol, so each missing non-publish symbol answers its refusal: the
 * probe's `null` (or `false`), a command's `{ ok: false }`.
 */
export function withPublishRefusals(glue: Record<string, unknown>): Record<string, unknown> {
  const missing = (bindings.calls as CallDecl[]).filter((c) => !c.publish && typeof glue[c.symbol] !== "function");
  if (missing.length === 0) return glue;
  const out: Record<string, unknown> = { ...glue };
  const reason = encodeWireRefused("not in a publish build: the command channel and the probe's development members are compiled out");
  const emptyList = encodeWire([]);
  const nullWire = encodeWire(null);
  for (const c of missing) {
    const answer: unknown =
      c.returns === "Void" ? undefined
      : c.returns === "bool" ? false
      : c.returns === "u32" || c.returns === "i32" ? 0
      : c.returns === "DebugView" ? "none"
      : c.returns.startsWith("List<") ? emptyList
      : c.module === "probe" ? nullWire
      : reason;
    out[c.symbol] = () => answer;
  }
  return out;
}

/** The wasm-bindgen glue module: its default export initialises it. */
export interface WebGlue extends Record<string, unknown> {
  default(input?: { module_or_path: unknown }): Promise<{ memory: WebAssembly.Memory }>;
  og_web_init(): void;
  /** The lanes variant only (wasm-bindgen-rayon): starts `threads` Workers sharing the module's memory. */
  initThreadPool?(threads: number): Promise<unknown>;
  /** The lanes variant only: lanes run on the pool from now on (crates/og-lanes). */
  og_lanes_ready?(threads: number): void;
}

/** Safe before host binding: the build getter needs no engine or probe. */
export function webBuildMismatch(glue: Record<string, unknown>, expected = ENGINE_BUILD): string | null {
  const getBuild = glue.og_runtime_probe_get_engine_build;
  const actual = typeof getBuild === "function" ? getBuild(0) : undefined;
  if (actual === expected) return null;
  return `the web host was built from other engine sources than this engine package: expected build ${expected}, the wasm reports ${actual ?? "none (no build identity)"}. Fix: rebuild development hosts with \`RUSTC_WRAPPER= scripts/check.sh full --only web-ready\` in the engine checkout. For publish/lanes, run \`RUSTC_WRAPPER= bash scripts/release-wasm.sh --development\` then \`RUSTC_WRAPPER= OG_GATE=1 sh packages/engine/scripts/build.sh\`. For an installed release, reinstall the engine`;
}

/**
 * How long the lanes pool may take to start. wasm-bindgen-rayon waits for
 * each pool Worker's ready message with no timeout and no error handler, so
 * a Worker that never loads (a `worker-src` that refuses `blob:`, a failed
 * module import inside it) would otherwise hang the boot.
 */
export const LANES_POOL_DEADLINE_MS = 10_000;

/**
 * Runs `start` (the glue's `initThreadPool`) and settles when it does, when a
 * Worker it creates fires `error`, or at the deadline, whichever comes first.
 * While it runs, `globalThis.Worker` is wrapped to record the pool's Workers;
 * on a failure they are terminated. The pool can still be creating Workers
 * after a failure (wasm-bindgen-rayon fetches its script per Worker), so the
 * wrapper stays until `start` settles and terminates each late one; a pool
 * that never settles leaves it for the life of the engine Worker, which
 * starts no other Workers.
 */
async function startPool(start: () => Promise<unknown>, deadlineMs: number): Promise<void> {
  const scope = globalThis as { Worker?: typeof Worker };
  const Original = scope.Worker;
  if (typeof Original !== "function") {
    await start();
    return;
  }
  const workers: Worker[] = [];
  let abandoned = false;
  let fail: (e: Error) => void = () => {};
  const failure = new Promise<never>((_, reject) => (fail = reject));
  failure.catch(() => {});
  scope.Worker = new Proxy(Original, {
    construct(target, args, newTarget) {
      const w = Reflect.construct(target, args, newTarget) as Worker;
      if (abandoned) {
        w.terminate();
        return w;
      }
      workers.push(w);
      w.addEventListener("error", (e) => {
        const message = (e as ErrorEvent).message;
        fail(new Error(`a lanes pool Worker failed to load${message ? ` (${message})` : ""}`));
      });
      return w;
    },
  });
  const pool = Promise.resolve().then(start);
  const restore = () => {
    scope.Worker = Original;
  };
  let timer: ReturnType<typeof setTimeout> | undefined;
  const deadline = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`the lanes pool did not start within ${deadlineMs / 1000} s`)), deadlineMs);
  });
  try {
    await Promise.race([pool, failure, deadline]);
    restore();
  } catch (e) {
    abandoned = true;
    for (const w of workers) w.terminate();
    pool.then(restore, restore);
    throw e;
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Initialise the glue with the wasm (a URL, a Response or the bytes) and bind
 * the runtime to it. With `threads`, the glue is the lanes variant and its
 * Worker pool starts first, within {@link LANES_POOL_DEADLINE_MS}; a failure
 * there (an error, a pool Worker's `error` event or the deadline) terminates
 * the pool's Workers and throws before the engine is told or anything is
 * bound, so the caller can discard this glue and load the single-threaded
 * variant instead. A split wasm (a publish build's: split.ts) loads its
 * modules through `modules`, by default fetched beside a wasm given as a URL.
 */
export async function loadWebHost(glue: WebGlue, wasm?: unknown, threads?: number, modules?: ModuleHost): Promise<HostBinding> {
  const bound = boundHost();
  if (bound) return bound;
  const host = modules ?? (typeof wasm === "string" || wasm instanceof URL ? fetchModuleHost(wasm) : null);
  const input = typeof wasm === "string" || wasm instanceof URL ? await fetchResource(wasm) : wasm;
  const exports = await instantiateSplit(host, () => glue.default(input === undefined ? undefined : { module_or_path: input }));
  const mismatch = webBuildMismatch(glue);
  if (mismatch) throw new Error(mismatch);
  if (threads !== undefined) {
    if (!glue.initThreadPool || !glue.og_lanes_ready) throw new Error("the module is not the lanes variant (no initThreadPool)");
    const init = glue.initThreadPool;
    await startPool(() => init(threads), LANES_POOL_DEADLINE_MS);
    glue.og_lanes_ready(threads);
  }
  glue.og_web_init();
  const memory = exports.memory;
  const abi = withPublishRefusals(glue) as unknown as HostAbi<unknown>;
  // The shared buffer's place in the module's memory: fixed, while the
  // buffer over the memory is replaced when it grows.
  const sharedOffset = abi.og_host_shared() as number;
  // Arrays by offset over the current buffer (a column's offset is one
  // field's, so its kind; the length is checked): a system's views cost no
  // allocation while its columns stay put.
  let cache = new Map<number, ColumnArray>();
  let cachedBuffer: ArrayBufferLike = memory.buffer;
  const binding: HostBinding = {
    abi,
    name: "web",
    shared: () => ({ buffer: memory.buffer, offset: sharedOffset }),
    columns(raw, kinds, count) {
      const answer = decodeWire<Result<MemoryColumn[]>>(raw as Uint8Array);
      if (!answer.ok) return null;
      const columns = answer.value;
      if (columns.length !== kinds.length) throw new Error("column metadata does not match the reflected fields");
      if (cachedBuffer !== memory.buffer || cache.size > 4096) {
        cache = new Map();
        cachedBuffer = memory.buffer;
      }
      return columns.map((column, i) => {
        const kind = kinds[i]!;
        const ctor = ARRAYS[kind.array];
        const length = count * kind.stride;
        if (!Number.isSafeInteger(column.address) || column.address < 0 ||
            column.length !== length * ctor.BYTES_PER_ELEMENT) {
          throw new Error("column metadata does not match the reflected byte length");
        }
        let a = cache.get(column.address);
        if (!a || a.length !== length || a.constructor !== ctor) {
          cache.set(column.address, (a = new ctor(memory.buffer, column.address, length) as ColumnArray));
        }
        return a;
      });
    },
    // A grown memory detaches every array over the old buffer.
    fresh: (array) => array.buffer === memory.buffer,
  };
  bindHost(binding);
  return binding;
}

/** The wasm exports the Worker uses beyond the binding symbols. */
export interface WebExtras {
  og_web_put_file(path: string, bytes: Uint8Array, integrity?: string): void;
  og_web_fail_file(path: string, reason: string): void;
  /** A transcoder job's answer, by the key the engine gave it (og_web_set_transcoder), as OGWire Result<void>. */
  og_web_put_texture(key: string, width: number, height: number, rgba: Uint8Array, srgb: boolean): Uint8Array;
  og_web_put_texture_encoded(key: string, format: string, width: number, height: number, srgb: boolean, levels: Uint8Array): Uint8Array;
  /** The boot's cache fill as OGWire WebPreparedTextures. */
  og_web_prepare_textures(engine: number): Uint8Array;
  og_web_set_fetcher(fetch: (path: string, integrity?: string) => void): void;
  /** Bytes received of a file the fetcher is fetching, for og.stream's and og.load's progress; absent in an older engine module. */
  og_web_file_progress?(path: string, received: number, total: number): void;
  /** The loading screen (og.loading): `report` for its stages and `done`, `idle` while the renderer has nothing waiting; absent in an older engine module. */
  og_web_set_loading?(report: (engine: number, stage: string, fraction: number, label: string) => void, idle: (engine: number) => boolean): void;
  /** Streamed video's decoders (video.ts): OGWire VideoCapabilities in, Result<void> out. */
  og_web_install_video?(
    stream: (index: Uint8Array) => boolean,
    frame: (stream: number, player: number, frame: number, looped: boolean) => VideoFrame | null,
    chunk: (stream: number, n: number, data: Uint8Array | null) => void,
    close: (player: number) => void,
    error: (stream: number, player: number) => string | null,
    capabilities: Uint8Array,
  ): Uint8Array;
  /** The engine's Basis transcoder: the only way a Basis texture reaches it (boot.ts installTranscoder). */
  og_web_set_transcoder(transcode: (key: string, ktx2: Uint8Array, target: string) => void): void;
  og_web_fail_texture(key: string, reason: string): void;
  og_web_set_inflater?(inflate: (key: number, bytes: Uint8Array) => void): void;
  og_web_put_inflated?(key: number, bytes: Uint8Array): void;
  og_web_fail_inflated?(key: number, reason: string): void;
  og_web_set_image_decoder?(decode: (key: number, bytes: Uint8Array) => void): void;
  /** OGWire List<string> of engine modules content being prepared needs: fetched now (split.ts loadEngineModules). */
  og_web_set_module_prefetcher?(prefetch: (names: Uint8Array) => void): void;
  /** RGBA8 rows top to bottom. */
  og_web_put_image?(key: number, width: number, height: number, rgba: Uint8Array): void;
  og_web_fail_image?(key: number, reason: string): void;
  /** `highDynamicRange`: the page's `(dynamic-range: high)`, which the Worker cannot ask (undefined: unknown). */
  og_web_attach_canvas(engine: number, canvas: OffscreenCanvas, lowPower: boolean, highDynamicRange?: boolean, cpuPassTimingOnly?: boolean, renderTier?: "compat"): Promise<Uint8Array>;
  /** The same WebGPU renderer without presentation (a Node/Dawn capture host). */
  og_web_attach_offscreen(engine: number, width: number, height: number, renderTier?: "compat"): Promise<Uint8Array>;
  /** What the browser granted the pointer lock: raw movement now, and whether it refused unadjustedMovement (og.input.mouse). */
  og_web_mouse_report?(engine: number, active: boolean, unsupported: boolean): void;
  og_web_set_viewport(engine: number, viewport: Uint8Array): Uint8Array;
  og_web_resize?(engine: number, width: number, height: number): void;
  /** The pool and its counters as OGWire WebLanesReport. */
  og_web_lanes?(): Uint8Array;
  /** What the engine holds, as OGWire Result<ProbeMemory | null>. */
  og_web_memory?(engine: number): Uint8Array;
  /** A development module's live edit, as OGWire Result<HostDevRefresh>. */
  og_web_dev_refresh?(engine: number): Uint8Array;
  /** The device's limits, features and fallback flag, as OGWire WebGpuReport | null. */
  og_web_gpu?(engine: number): Uint8Array;
  /** Make one pipeline no frame used yet (og-render's Renderer::warm); false when none is left. */
  og_web_warm?(engine: number): boolean;
  /** The work a played tick first reaches, without a tick (og_runtime::warm_tick): the UI's documents built on a copy, the height fields' chunk shapes. */
  og_web_warm_tick?(engine: number): void;
  /** Brackets the probe's `frame` with "scripted" and "display" (og-runtime's FrameKind): a harness's frame draws at the configured quality, never waits and is no sample of automatic quality. */
  og_web_frame_kind(engine: number, kind: "display" | "scripted" | "recorded"): Uint8Array;
  /** Test hook: destroy the GPU device; the renderer is made again on a new one and the game goes on. */
  og_web_lose_device?(engine: number): boolean;
  /** The frames the renderer drew that the GPU has not finished (og-render's Renderer::frames_in_flight): a harness's `frame` answers once one is left. */
  og_web_frames_in_flight(engine: number): number;
  /** How og-render's pipeline cache makes its pipelines (gpu/deferred.rs): `async` with createRenderPipelineAsync, `prewarm` only behind the gate, else at once. */
  og_web_pipeline_mode?(mode: "sync" | "async" | "prewarm"): void;
  /** The cache's pipelines made each way so far, as OGWire WebPipelineStats. */
  og_web_pipeline_stats?(): Uint8Array;
  /** Every pipeline asked for asynchronously, as OGWire WebPipelineCompile[]. */
  og_web_pipeline_compiles?(): Uint8Array;
  /** og_web_warm behind the play gate: under `prewarm` its pipelines are asked for asynchronously. */
  og_web_warm_behind_gate?(engine: number): boolean;
  /** The draws the last frame skipped and the work it left for a later frame, each for a pipeline not ready (og-render `frame_skipped`). */
  og_web_frame_skipped(): number;
  /** Fork s63: the texture bytes a frame uploads at most (0: no limit). */
  og_web_upload_budget?(bytes: number): void;
  /** Fork s63: the textures still drawn from their stand-ins after the last frame. */
  og_web_textures_deferred?(): number;
  og_web_fonts_pending?(): number;
  /** Fork s70: the page's loading screen covers the canvas: frames prepare without drawing (og-render set_covered). */
  og_web_covered?(on: boolean): void;
  /** `og render`'s every-frame capture (development builds): the display frame drawn last as RGBA8 rows at the canvas's size; empty until its readback lands. */
  og_web_render_frame?(engine: number): Uint8Array;
  /** The first Rust panic recorded, as OGWire WebPanicReport | null. */
  og_web_panic?(): Uint8Array;
  /** Test hook: the next item at a lanes site panics (in a lane when the call splits). */
  og_web_lanes_fault?(site: string): boolean;
}
