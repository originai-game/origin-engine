// 4-Track Parallel DAG Web Boot orchestrator (RFC-01 §4.3).
//
// Replaces the legacy 10-stage serial boot waterfall with 4 concurrent tracks
// launched in the same microtask tick:
//   Track A (`gpu`):    Probe WebGPU adapter availability concurrently with network.
//   Track B (`wasm`):   Fast microsecond SAB probe + stream-compile `og-core.wasm`
//                       (or `og-core-lanes.wasm` with 2 s pool cap) + concurrently
//                       stream & instantiate declared `og-cap-*.wasm` sidecars.
//   Track C (`basis`):  Warm the Basis transcoder binary / Worker pool in parallel.
//   Track D (`bundle`): Fetch `cooked/bundle.ogb` manifest + parallel-fetch cooked
//                       boot files into a staging buffer before the WASM join.
//
// All 4 tracks join at a single synchronization barrier before `createEngine`,
// `attachDevice`, `registerAllIntoHost`, and `lockForSimulation` (0 sync XHR,
// 0 post-first-tick blocking capability loads).

export type BootTrackId = "gpu" | "wasm" | "basis" | "bundle";

export interface TrackTiming {
  readonly track: BootTrackId;
  readonly startedMs: number;
  readonly finishedMs: number;
  readonly durationMs: number;
}

export interface DagBootPlan<TGpu, TWasm, TBasis, TBundle> {
  readonly trackGpu: () => Promise<TGpu>;
  readonly trackWasm: () => Promise<TWasm>;
  readonly trackBasis: () => Promise<TBasis>;
  readonly trackBundle: () => Promise<TBundle>;
}

export interface DagBootResult<TGpu, TWasm, TBasis, TBundle> {
  readonly gpu: TGpu;
  readonly wasm: TWasm;
  readonly basis: TBasis;
  readonly bundle: TBundle;
  readonly timings: Readonly<Record<BootTrackId, TrackTiming>>;
  readonly totalMs: number;
}

/**
 * Microsecond SharedArrayBuffer + shared WebAssembly.Memory probe (RFC-01 §4.3).
 * Avoids downloading the lanes WASM binary on hosts where shared memory is unavailable.
 */
export function probeSharedWasmMemory(): boolean {
  if (typeof SharedArrayBuffer !== "function") return false;
  try {
    const mem = new WebAssembly.Memory({ initial: 16, maximum: 16384, shared: true });
    return mem.buffer instanceof SharedArrayBuffer;
  } catch {
    return false;
  }
}

/**
 * Launches all 4 independent boot tracks concurrently in parallel and awaits
 * their join barrier. Records per-track start/finish timestamps for telemetry
 * and DAG concurrency verification.
 */
export async function runParallelBootDag<TGpu, TWasm, TBasis, TBundle>(
  plan: DagBootPlan<TGpu, TWasm, TBasis, TBundle>,
  now: () => number = () => (typeof performance !== "undefined" ? performance.now() : Date.now()),
): Promise<DagBootResult<TGpu, TWasm, TBasis, TBundle>> {
  const bootStart = now();
  const timings = {} as Record<BootTrackId, TrackTiming>;

  const runTrack = async <T>(track: BootTrackId, fn: () => Promise<T>): Promise<T> => {
    const startedMs = now() - bootStart;
    const value = await fn();
    const finishedMs = now() - bootStart;
    timings[track] = {
      track,
      startedMs,
      finishedMs,
      durationMs: Math.max(0, finishedMs - startedMs),
    };
    return value;
  };

  // Launch all 4 tracks in the same turn so GPU, WASM+capabilities, Basis, and
  // bundle network I/O overlap fully.
  const [gpu, wasm, basis, bundle] = await Promise.all([
    runTrack("gpu", plan.trackGpu),
    runTrack("wasm", plan.trackWasm),
    runTrack("basis", plan.trackBasis),
    runTrack("bundle", plan.trackBundle),
  ]);

  return {
    gpu,
    wasm,
    basis,
    bundle,
    timings,
    totalMs: Math.max(0, now() - bootStart),
  };
}
