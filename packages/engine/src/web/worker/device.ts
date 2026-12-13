// The renderer's GPU device as the engine Worker meets it, how its pipelines are made, and the
// pacing of the pipelines it warms.
//
// a lost WebGPU device and its first validation errors are said in the console (the
// renderer is made inside the wasm, so its device is met here, where the Worker asks for it).
// A GPUInternalError popped from an error scope reaches wgpu as one it can read (gpu-errors.ts).
//
// The renderer's pipeline cache (og-gpu/src/pipeline_pool/web.rs) starts its deferred pipelines with
// the browser's asynchronous constructors through the hook below. The Worker picks the mode and reads the counts.

import * as gpuErrors from "../gpu-errors.ts";
import { decodeWire } from "../../runtime/wire.ts";
import type { WebPipelineStats } from "../../../types/internal.d.ts";
import type { Glue } from "./run.ts";

type Adapter = { info?: { vendor?: string; architecture?: string } };

/** Called with the adapter as the renderer asks it for its device (before any pipeline is made): auto's pick. */
let onAdapter: ((adapter: Adapter) => void) | null = null;

// Even asynchronous constructors contend with synchronous draws for the driver.
// Keep a cold scene from sending a hundred compiles into the GPU process at once.
const compilers = new WeakMap<object, { busy: number; waiting: Array<() => void> }>();
async function compile(device: object, make: () => Promise<unknown>): Promise<unknown> {
  let queue = compilers.get(device);
  if (!queue) {
    queue = { busy: 0, waiting: [] };
    compilers.set(device, queue);
  }
  const { waiting } = queue;
  if (queue.busy === 3) await new Promise<void>((resume) => waiting.push(resume));
  else queue.busy++;
  try {
    return await make();
  } finally {
    const next = waiting.shift();
    if (next) next();
    else queue.busy--;
  }
}

/** What hears the adapter when the renderer asks it for its device (start.ts: auto's pick). */
export function onDeviceAdapter(heard: (adapter: Adapter) => void): void {
  onAdapter = heard;
}

{
  const g = globalThis as Partial<gpuErrors.ErrorClasses> & { GPUDevice?: { prototype: unknown } };
  const device = g.GPUDevice?.prototype;
  if (device && g.GPUInternalError && g.GPUValidationError)
    gpuErrors.install(device as Parameters<typeof gpuErrors.install>[0], { GPUInternalError: g.GPUInternalError, GPUValidationError: g.GPUValidationError });
  // og-gpu pipeline_pool/web.rs makes a deferred value (one pipeline, or the closure that makes a pass's
  // pipelines) in two runs. While `__ogPipelineAsync` is true, each pipeline call starts the asynchronous twin,
  // which Chrome compiles on a Dawn worker thread instead of the GPU process's main task (its watchdog lost the
  // device at 15 s), pushes the promise to `__ogPipelineStarted` and returns it; that run's value is dropped.
  // Once every promise resolves, `__ogPipelineReady` holds the compiled pipelines in call order and the value is
  // made again: a call whose label and kind match the first one takes it, so nothing compiles twice. A call that
  // does not match (the value made differently the second time) compiles as usual. The wasm puts the globals back
  // after each run, a throw included.
  const pipelines = device as Record<string, unknown> | undefined;
  type Flags = { __ogPipelineAsync?: boolean; __ogPipelineStarted?: unknown[]; __ogPipelineReady?: Array<{ label?: string }> };
  const flags = globalThis as Flags & Record<string, unknown>;
  if (pipelines) {
    flags.__ogPipelineAsync = false;
    for (const [made, started, kind] of [
      ["createRenderPipeline", "createRenderPipelineAsync", "GPURenderPipeline"],
      ["createComputePipeline", "createComputePipelineAsync", "GPUComputePipeline"],
    ] as const) {
      const sync = pipelines[made] as (this: Record<string, (d: unknown) => unknown>, d: unknown) => unknown;
      pipelines[made] = function (this: Record<string, (d: unknown) => unknown>, desc: { label?: string; layout?: unknown }) {
        const type = flags[kind] as (abstract new () => unknown) | undefined;
        const ready = flags.__ogPipelineReady;
        if (ready?.length && type && ready[0] instanceof type && ready[0].label === (desc.label ?? "")) return ready.shift();
        const pending = flags.__ogPipelineStarted;
        if (!flags.__ogPipelineAsync || !pending) return sync.call(this, desc);
        // A pipeline with an automatic layout is asked for its bind group layouts at once: made now, and kept for the second run.
        if (desc.layout === "auto") {
          const now = sync.call(this, desc);
          pending.push(Promise.resolve(now));
          return now;
        }
        const promise = compile(this, () => this[started]!(desc) as Promise<unknown>);
        pending.push(promise);
        return promise;
      };
    }
  }
  const proto = (globalThis as { GPUAdapter?: { prototype: { requestDevice(...a: unknown[]): Promise<GPUDeviceLike> } } }).GPUAdapter?.prototype;
  type GPUDeviceLike = { lost: Promise<{ reason: string; message: string }>; queue: GpuQueue; addEventListener(t: string, f: (e: { error?: { message?: string } }) => void): void };
  if (proto) {
    const requestDevice = proto.requestDevice;
    proto.requestDevice = async function (this: unknown, ...a: unknown[]) {
      onAdapter?.(this as Adapter);
      const device = await requestDevice.apply(this, a);
      gpuQueue = device.queue;
      void device.lost.then((l) => console.error(`[og] WebGPU device lost: reason=${l.reason} message=${l.message}`));
      let errors = 0;
      device.addEventListener("uncapturederror", (e) => {
        if (errors++ < 20) console.error(`[og] WebGPU error: ${e.error?.message}`);
      });
      return device;
    };
  }
}

/** How the page makes its pipelines: project.ts `publish { pipelines }`, or `auto`'s pick. */
export type PipelineMode = "sync" | "async" | "prewarm";

/** The mode a page runs and why: what its build asked, or what `auto` read of the adapter. */
export interface PipelineChoice {
  mode: PipelineMode;
  reason: string;
}

/** The adapter's vendors whose GPUs are mobile ones (GPUAdapterInfo.vendor: PowerVR, Mali, Adreno). */
const MOBILE_VENDORS = ["img-tec", "arm", "qualcomm"];
/** The same GPUs named by GPUAdapterInfo.architecture, for a browser that reports it without the vendor. */
const MOBILE_ARCHITECTURE = /powervr|rogue|mali|valhall|bifrost|adreno/;

/**
 * The mode a page runs: `asked` (its build's `publish { pipelines }`, absent for auto) as is, or for
 * auto, async on every GPU but Apple's (named by the adapter's `info`).
 * First Light on a physical M4 Pro showed no consistent first-frame advantage for async;
 * Apple GPUs keep sync, with iOS still unmeasured.
 */
export function choose(asked: PipelineMode | undefined, info: { vendor?: string; architecture?: string } | null | undefined): PipelineChoice {
  if (asked) return { mode: asked, reason: `publish { pipelines ${asked} }` };
  const vendor = (info?.vendor ?? "").toLowerCase();
  const architecture = (info?.architecture ?? "").toLowerCase();
  const named = [vendor, architecture].filter(Boolean).join(" ");
  if (MOBILE_VENDORS.includes(vendor) || MOBILE_ARCHITECTURE.test(architecture)) return { mode: "async", reason: `auto: a mobile GPU (${named})` };
  if (vendor === "apple") return { mode: "sync", reason: `auto: an Apple GPU (${named}), no consistent async advantage on M4 Pro` };
  // A desktop GPU with a cold driver cache compiles a large scene's pipelines for seconds each
  // (NVIDIA L4/Vulkan: 3 to 4.8 s), and synchronous ones in one GPU-process task past Chrome's
  // 15 s watchdog lose the device.
  if (named) return { mode: "async", reason: `auto: not an Apple GPU (${named})` };
  return { mode: "async", reason: "auto: no adapter info" };
}

let chosen: PipelineChoice | null = null;

/** Runs the page as `choice` says (the Worker, when it meets the adapter), and reports it in `pipelineStats`. */
export function usePipelines(glue: Glue, choice: PipelineChoice): void {
  chosen = choice;
  glue.og_web_pipeline_mode?.(choice.mode);
}

/** The render and compute pipelines the renderer's cache made each way (og_web_pipeline_stats). */
export interface PipelineStats {
  /** Started with createRenderPipelineAsync or createComputePipelineAsync. */
  async: number;
  /** Made with the synchronous call in an entry made at once. */
  sync: number;
  /** Started asynchronously, then made synchronously by a draw that could not wait for the promise. */
  waited: number;
  /** Entries the cache made asking asynchronously. */
  asks: number;
  /** Of `async`, those compiled or refused (`async - settled` compile now). */
  settled: number;
}

/** The counts so far, with the mode chosen and why (once `usePipelines` ran). */
export function pipelineStats(glue: Glue | null | undefined): PipelineStats & Partial<PipelineChoice> {
  const raw = glue?.og_web_pipeline_stats?.();
  const s = raw ? decodeWire<WebPipelineStats>(raw) : { requested: 0, settled: 0, sync: 0, waited: 0, asks: 0 };
  return { async: s.requested, settled: s.settled, sync: s.sync, waited: s.waited, asks: s.asks, ...(chosen ?? {}) };
}

/** Pipelines asked for asynchronously and not compiled yet. */
export function compiling(glue: Glue | null | undefined): number {
  const s = pipelineStats(glue);
  return s.async - s.settled;
}

type GpuQueue = { submit(buffers: unknown[]): void; onSubmittedWorkDone(): Promise<unknown> };
/** The renderer's device queue (set when the wasm asks for its device). */
let gpuQueue: GpuQueue | null = null;
/**
 * Warmed pipelines the GPU process has not finished yet. A synchronous createRenderPipeline returns at once in
 * the Worker; Chrome sends it to the GPU process only when something flushes its wire (a submit), and the GPU
 * process compiles it there, in order, on the task that also runs every frame's and readback's commands. Behind
 * the gate nothing submitted, so the whole warm-up reached the GPU process with the tap's first frame and froze
 * it (11 s on a Pixel 10, warm cache; 15 s for a probe capture on a cold Metal cache). So each warm call is
 * flushed (an empty submit) and the next one waits until the queue's work so far, its compile included, is done:
 * the warm-up compiles behind the gate, and a tap or a capture waits for at most WARM_AHEAD compiles.
 */
let warmsInFlight = 0;
/**
 * The warm calls whose compile may be in flight at once. One was the bound until Firefox: Gecko sends a
 * pipeline to its GPU process at once (no wire to flush), but answers onSubmittedWorkDone about 100 ms
 * after an empty submit even on an idle device, with outliers of seconds, so a warm-up paced one a
 * time made 6 pipelines in 10 s behind the gate and the tap met the rest (its first frame 1.2 s on
 * Windows Firefox 159). Three keep Firefox's warm-up going while a tap or a capture in Chrome
 * still waits for at most three compiles.
 */
const WARM_AHEAD = 3;
/** Whether the warm-up waits for a compile in flight before its next call. */
export const warmBusy = () => warmsInFlight >= WARM_AHEAD;
/** Runs one warm call; until its compile is done in the GPU process, it counts in `warmsInFlight`. */
export function warmPaced(warm: () => boolean): boolean {
  const more = warm();
  if (more && gpuQueue) {
    warmsInFlight++;
    const done = () => {
      warmsInFlight--;
    };
    gpuQueue.submit([]);
    gpuQueue.onSubmittedWorkDone().then(done, done);
  }
  return more;
}

/** Speculative pipelines compiling at once on Dawn's workers, so a frame's own are not queued behind them all. */
export const WARM_COMPILING = 6;
