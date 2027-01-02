// The web host binding: the wasm-bindgen module of crates/og-host-web
// (origin-engine.js + origin-engine_bg.wasm, `--target web`). Column views
// are typed arrays over the module's `memory.buffer` at the byte offsets the
// host answers, so a system writes engine memory directly. Runs in the engine
// Worker (worker.ts) and anywhere else wasm runs (the cross-host test runs it
// under bun).

import { ARRAYS, bindHost, boundHost, type ColumnArray, type HostBinding } from "../runtime.ts";
import { encodeWire, encodeWireRefused } from "../runtime/wire.ts";
import type { HostAbi } from "../generated/abi.ts";
import { DEV_CALLS } from "../generated/bindings.ts";
import { fetchResource } from "./fetch.js";
import { ENGINE_BUILD } from "../build-identity.ts";

export {
  CAPABILITY_NAMES,
  isCapabilityName,
  parseWasmManifest,
  type CapabilityName,
  type CapabilitySpec,
  type WasmManifest,
} from "./capabilities.ts";

export function withPublishRefusals(glue: Record<string, unknown>): Record<string, unknown> {
  const missing = DEV_CALLS.filter((c) => typeof glue[c.symbol] !== "function");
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
 * Hard 2-second cap for lanes pool startup: prevents a broken
 * `worker-src` CSP or unresponsive Worker from stalling boot for 10 s.
 */
export const LANES_POOL_DEADLINE_MS = 2_000;

/**
 * Runs `start` (the glue's `initThreadPool`) and settles when it does, when a
 * Worker it creates fires `error`, or at the deadline, whichever comes first.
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
  const isPoolWorker = (arg: unknown): boolean => {
    const url = String(arg ?? "");
    return url.includes("workerHelpers") || url.startsWith("blob:");
  };
  scope.Worker = new Proxy(Original, {
    construct(target, args, newTarget) {
      const w = Reflect.construct(target, args, newTarget) as Worker;
      if (abandoned) {
        if (isPoolWorker(args[0])) w.terminate();
        return w;
      }
      if (!isPoolWorker(args[0])) return w;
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

/** A module of one function that splats a byte and counts its bits. */
const SIMD_MODULE = Uint8Array.of(0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11);

/**
 * Initialise the glue with the wasm (a URL, a Response or the bytes) and bind
 * the runtime to it. Zero `WebAssembly.instantiate` monkey-patching and zero
 * synchronous XHR.
 */
export async function loadWebHost(
  glue: WebGlue,
  wasm?: unknown,
  threads?: number,
): Promise<HostBinding> {
  const bound = boundHost();
  if (bound) return bound;
  if (!WebAssembly.validate(SIMD_MODULE)) {
    throw new Error("this browser does not support WebAssembly SIMD, which the engine is built with. Open it in Chrome or Edge 91, Firefox 89, Safari 16.4 or later");
  }
  const input = typeof wasm === "string" || wasm instanceof URL ? await fetchResource(wasm) : wasm;
  const exports = await glue.default(input === undefined ? undefined : { module_or_path: input });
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
  const sharedOffset = abi.og_host_shared() as number;
  let cache = new Map<number, ColumnArray>();
  let cachedBuffer: ArrayBufferLike = memory.buffer;
  const binding: HostBinding = {
    abi,
    name: "web",
    shared: () => ({ buffer: memory.buffer, offset: sharedOffset }),
    columns(raw, kinds, count) {
      const bytes = raw as Uint8Array;
      if (!(bytes instanceof Uint8Array) || bytes.byteLength % 12 !== 0) return null;
      const n = bytes.byteLength / 12;
      if (n !== kinds.length) throw new Error("column metadata does not match the reflected fields");
      if (cachedBuffer !== memory.buffer || cache.size > 4096) {
        cache = new Map();
        cachedBuffer = memory.buffer;
      }
      const view = (bytes.byteOffset & 3) === 0
        ? new Uint32Array(bytes.buffer, bytes.byteOffset, n * 3)
        : null;
      const dv = view ? null : new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      const out = new Array<ColumnArray>(n);
      for (let i = 0; i < n; i++) {
        const address = view ? view[i * 3]! : dv!.getUint32(i * 12, true);
        const byteLen = view ? view[i * 3 + 1]! : dv!.getUint32(i * 12 + 4, true);
        const kind = kinds[i]!;
        const ctor = ARRAYS[kind.array];
        const length = count * kind.stride;
        if (byteLen !== length * ctor.BYTES_PER_ELEMENT) {
          throw new Error("column metadata does not match the reflected byte length");
        }
        let a = cache.get(address);
        if (!a || a.length !== length || a.constructor !== ctor) {
          cache.set(address, (a = new ctor(memory.buffer, address, length) as ColumnArray));
        }
        out[i] = a;
      }
      return out;
    },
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
  /** Bytes received of a file the fetcher is fetching, for og.stream's and og.load's progress. */
  og_web_file_progress?(path: string, received: number, total: number): void;
  /** The loading screen (og.loading): `report` for its stages and, as `revealed`, each time it comes off; `idle` while the renderer has nothing waiting. */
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
  /** A job whose bytes were lost before it was answered: the engine's next ask for the texture hands it over again. */
  og_web_retry_texture(key: string): void;
  og_web_set_inflater?(inflate: (key: number, bytes: Uint8Array) => void): void;
  og_web_put_inflated?(key: number, bytes: Uint8Array): void;
  og_web_fail_inflated?(key: number, reason: string): void;
  og_web_set_image_decoder?(decode: (key: number, bytes: Uint8Array) => void): void;
  /** RGBA8 rows top to bottom. */
  og_web_put_image?(key: number, width: number, height: number, rgba: Uint8Array): void;
  og_web_fail_image?(key: number, reason: string): void;
  /** The page's `(dynamic-range: high)` changed: the canvas follows it from its next frame. */
  og_web_set_dynamic_range?(engine: number, high: boolean): void;
  /** `highDynamicRange`: the page's `(dynamic-range: high)`, which the Worker cannot ask (undefined: unknown). */
  og_web_attach_canvas(engine: number, canvas: OffscreenCanvas, lowPower: boolean, highDynamicRange?: boolean, cpuPassTimingOnly?: boolean, renderTier?: "compat"): Promise<Uint8Array>;
  /** The same WebGPU renderer without presentation (a Node/Dawn capture host). */
  og_web_attach_offscreen(engine: number, width: number, height: number, renderTier?: "compat"): Promise<Uint8Array>;
  /** What the browser granted the pointer lock: raw movement now, and whether it refused unadjustedMovement (og.input.mouse). */
  og_web_mouse_report?(engine: number, active: boolean, unsupported: boolean): void;
  /** Batch-decode raw 64-byte input-ring slots directly in Rust in a single FFI crossing. */
  og_web_pump_input_ring?(engine: number, slots: Uint8Array, nowEpochMs: number, aheadMs: number, tickMs: number): number;
  og_web_set_viewport(engine: number, viewport: Uint8Array): Uint8Array;
  og_web_resize?(engine: number, width: number, height: number): void;
  /** The canvas was lost with the GPU device: the renderer waits for `canvas`, given by the next call. */
  og_web_replace_canvas(engine: number, canvas?: OffscreenCanvas): void;
  /** The pool and the engine's counters as OGWire WebLanesReport. */
  og_web_lanes?(engine: number): Uint8Array;
  /** What the engine holds, as OGWire Result<ProbeMemory | null>. */
  og_web_memory?(engine: number): Uint8Array;
  /** A development module's live edit, as OGWire Result<HostDevRefresh>. */
  og_web_dev_refresh?(engine: number): Uint8Array;
  /** The device's limits, features and fallback flag, as OGWire WebGpuReport | null. */
  og_web_gpu?(engine: number): Uint8Array;
  /** Make one pipeline no frame used yet (og-render's Renderer::warm); false when none is left. */
  og_web_warm?(engine: number): boolean;
  /** The work a played tick first reaches, without a tick (og_runtime::warm_tick). */
  og_web_warm_tick?(engine: number): void;
  /** Brackets the probe's `frame` with "scripted" and "display" (og-runtime's FrameKind). */
  og_web_frame_kind(engine: number, kind: "display" | "prepare" | "scripted" | "recorded"): Uint8Array;
  /** Test hook: destroy the GPU device; the renderer is made again on a new one and the game goes on. */
  og_web_lose_device?(engine: number): boolean;
  /** The frames the renderer drew that the GPU has not finished (og-render's Renderer::frames_in_flight). */
  og_web_frames_in_flight(engine: number): number;
  /** How og-render's pipeline cache makes its pipelines (gpu/deferred.rs). */
  og_web_pipeline_mode?(mode: "sync" | "async" | "prewarm"): void;
  /** The cache's pipelines made each way so far, as OGWire WebPipelineStats. */
  og_web_pipeline_stats?(): Uint8Array;
  /** Every pipeline asked for asynchronously, as OGWire WebPipelineCompile[]. */
  og_web_pipeline_compiles?(): Uint8Array;
  /** The draws the last frame skipped and the work it left for a later frame. */
  og_web_frame_skipped(): number;
  /** Whether the last display frame drew the whole scene: false for one that presents an opaque UI alone. */
  og_web_scene_whole(): boolean;
  /** Fork s63: the texture bytes a frame uploads at most (0: no limit). */
  og_web_upload_budget?(bytes: number): void;
  /** Fork s63: the textures still drawn from their stand-ins after the last frame. */
  og_web_textures_deferred?(): number;
  /** The meshes still waiting for a later frame's upload. */
  og_web_meshes_deferred?(): number;
  og_web_fonts_pending?(): number;
  /** The page's bar stands at `from` and its gate takes the first press (LoadingStatus.waiting); without it a harness's page, with no loading screen. */
  og_web_gate(engine: number, from?: number): void;
  /** The gate had its press. */
  og_web_pressed(engine: number): void;
  /** The canvas shows the game's loading screen, or the game. */
  og_web_cover_shown(): boolean;
  /** `og render`'s every-frame capture (development builds): the display frame drawn last as RGBA8 rows. */
  og_web_render_frame?(engine: number): Uint8Array;
  /** The first Rust panic recorded in the engine's ticks and lanes (else outside any engine), as OGWire WebPanicReport | null. */
  og_web_panic?(engine: number): Uint8Array;
  /** The bytes of the failed allocation that explains a trap, or 0: Rust aborts on one without a panic. */
  og_web_refused_allocation?(): number;
  /** Test hook: the next item the engine runs at a lanes site panics (in a lane when the call splits). */
  og_web_lanes_fault?(engine: number, site: string): boolean;
}
