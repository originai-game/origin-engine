// The engine Worker's 4-track Parallel DAG Web Boot (RFC-01 §4.3):
//   Track A (`gpu`):    WebGPU readiness probe + video decoder capability probe
//   Track B (`wasm`):   Microsecond SAB probe + stream-compile `og-core.wasm`
//                       (or `og-core-lanes.wasm`, 2 s pool cap) + concurrently
//                       stream & instantiate declared `og-cap-*.wasm` sidecars
//   Track C (`basis`):  Warm the Basis transcoder `.wasm` bytes concurrently
//   Track D (`bundle`): Fetch `cooked/bundle.ogb` manifest + parallel-fetch boot
//                       cooked files into staging memory before WASM joins
//
// Zero synchronous XHR, zero `WebAssembly.instantiate` monkey-patch,
// and zero post-first-tick blocking capability loads.

import { boundHost, createEngine, isPublishBuild, systemClock, type GameToken } from "../../runtime.ts";
import { decodeWire, encodeWire } from "../../runtime/wire.ts";
import type { Result } from "../../runtime/result.ts";
import { SourceMap } from "../../sourcemap.ts";
import { useSourceMap } from "../../spawn-site.ts";
import {
  type Fetched,
  type StagedBundle,
  Received,
  TRACE_BEFORE_ENGINE,
  UPLOAD_BUDGET,
  commitStagedBundle,
  deviceReport,
  installFetcher,
  installImageDecoder,
  installInflater,
  installTranscoder,
  installVideo,
  onBar,
  prepareTextures,
  stageBundle,
  warmBasisTranscoder,
} from "../boot.ts";
import { probeSharedWasmMemory, runParallelBootDag } from "../dag-boot.ts";
import { fetchResource, fetchResourceStream, fetchState } from "../fetch.js";
import {
  capabilityLoader,
  fetchCapabilityHost,
  loadCapabilities,
  loadWebHost,
  loadedCapabilities,
  settleCapabilities,
  type CapabilityHost,
} from "../host.ts";
import { settle, SETTLE_FIRST_MS, SETTLE_MS } from "../settle.ts";
import type { Gate } from "./gate.ts";
import { choose, onDeviceAdapter, usePipelines } from "./device.ts";
import type { FrameLoop } from "./loop.ts";
import type { Start, WorkerScope } from "./messages.ts";
import { serverToPage, toPage } from "./platform.ts";
import type { Glue, Run } from "./run.ts";

declare const self: WorkerScope;
declare const __OG_PUBLISH__: boolean | undefined;

/** This Worker's bundle's map, served beside it in a dev build, for the spawns' lines; nothing when it is not there. */
async function loadOwnSourceMap(): Promise<void> {
  const at = self.location;
  if (!at) return;
  const bundle = at.href;
  try {
    const r = await fetchResource(new URL(`${at.pathname.slice(at.pathname.lastIndexOf("/") + 1)}.map`, bundle));
    useSourceMap(bundle, new SourceMap(await r.text()));
  } catch {
    // No map: spawned entities have no source.
  }
}

/** Track A: pre-checks WebGPU availability concurrently with network tracks. */
async function probeGpuTrack(data: Start): Promise<{ unsupportedReason: string | null }> {
  if (!data.canvas && !data.offscreen) return { unsupportedReason: null };
  const gpu = (globalThis as { navigator?: { gpu?: { requestAdapter?(opts?: { powerPreference?: string }): Promise<unknown> } } }).navigator?.gpu;
  if (!gpu || typeof gpu.requestAdapter !== "function") {
    return { unsupportedReason: null };
  }
  try {
    const adapter = await gpu.requestAdapter({ powerPreference: data.lowPower ? "low-power" : "high-performance" });
    if (!adapter) return { unsupportedReason: "the browser found no WebGPU adapter" };
  } catch {
    // Let `og_web_attach_canvas` surface the authoritative wgpu diagnostic.
  }
  return { unsupportedReason: null };
}

/** Boots `game` via the 4-track Parallel DAG Web Boot; a failure is the run's crash. */
export async function start(game: GameToken, data: Start, run: Run, gate: Gate, loop: FrameLoop): Promise<void> {
  try {
    fetchState(data.network);
    gate.pageStages(data.stages === true);
    const received = new Received((data.expect?.wasm ?? 0) + (data.expect?.cooked ?? 0));
    const progress = (value: number, stage: string) =>
      self.postMessage({ type: "progress", value: onBar(stage, value), fraction: Math.max(0, Math.min(1, value)), stage, loaded: received.loaded, total: received.total });
    progress(0, "wasm");
    run.boot.restart();

    const counted = async (url: string, expected: number | undefined): Promise<unknown> => {
      let seen = 0;
      return fetchResourceStream(url, {}, (loaded) => {
        if (expected) {
          received.loaded += loaded - seen;
          seen = loaded;
          progress(received.value, "wasm");
        }
      });
    };

    // Launch all 4 independent boot tracks concurrently in the same turn.
    const dag = await runParallelBootDag({
      // Track A: GPU adapter pre-warm (overlaps with WASM and bundle fetches).
      trackGpu: () => probeGpuTrack(data),

      // Track B: Microsecond SAB probe + stream-compile core WASM + concurrent async `og-cap-*.wasm` sidecars.
      trackWasm: async () => {
        const capHost: CapabilityHost | null = data.capabilities ? fetchCapabilityHost(data.capabilities) : null;
        let lanes: { on: boolean; threads: number; why: string } = {
          on: false,
          threads: 1,
          why: data.lanesWhy ?? "the page offered no lanes variant",
        };
        let glue: Glue | null = null;

        if (data.lanes) {
          if (!probeSharedWasmMemory()) {
            lanes = { on: false, threads: 1, why: "shared WebAssembly memory unavailable; single-threaded" };
          } else {
            const total = received.total;
            const loaded = received.loaded;
            const lanesBytes = data.lanes.bytes ?? data.expect?.wasm;
            try {
              const [g, stream] = await Promise.all([
                import(data.lanes.glue) as Promise<Glue>,
                counted(data.lanes.wasm, lanesBytes),
              ]);
              if (data.expect) received.total = total + (lanesBytes ?? 0) - (data.expect.wasm ?? 0);
              await loadWebHost(g, stream, data.lanes.threads, capHost);
              glue = g;
              lanes = { on: true, threads: data.lanes.threads, why: "" };
            } catch (e) {
              if (data.expect) received.total = total + (received.loaded - loaded);
              lanes = {
                on: false,
                threads: 1,
                why: `the lanes variant did not start (${e instanceof Error ? e.message : String(e)}); single-threaded`,
              };
            }
          }
        }
        if (!glue) {
          const [g, stream] = await Promise.all([
            import(data.glue) as Promise<Glue>,
            counted(data.wasm, data.expect?.wasm),
          ]);
          await loadWebHost(g, stream, undefined, capHost);
          glue = g;
        }
        return { glue, lanes };
      },

      // Track C: Warm Basis transcoder WASM bytes concurrently with network I/O.
      trackBasis: () => (data.basis ? warmBasisTranscoder(data.basis) : Promise.resolve(undefined)),

      // Track D: Fetch bundle manifest + boot cooked files in parallel with WASM compile.
      trackBundle: (): Promise<StagedBundle | null> =>
        data.root !== undefined
          ? stageBundle(data.root, progress, data.expect ? received : undefined, data.rootIntegrity)
          : Promise.resolve(null),
    });

    if (dag.gpu.unsupportedReason) {
      return self.postMessage({ type: "unsupported", reason: dag.gpu.unsupportedReason });
    }

    const { glue, lanes } = dag.wasm;
    run.glue = glue;
    glue.og_web_upload_budget?.(UPLOAD_BUDGET);

    {
      const asked = data.pipelines;
      const g = glue;
      onDeviceAdapter((adapter) => {
        const choice = choose(asked, adapter.info);
        usePipelines(g, choice);
        console.info(`[og] pipelines ${choice.mode}: ${choice.reason}`);
      });
    }
    if (gate.covered) glue.og_web_covered?.(true);
    glue.og_web_set_loading?.(
      (_engine, stage, fraction, label) => gate.report(stage, fraction, label),
      () => gate.idle(),
    );
    run.boot.phase("wasm");

    // Wire browser-backed async helpers (zero sync XHR).
    installInflater(glue);
    await installVideo(glue, data.av1, data.decoders?.av1);
    run.audioDecoder = data.decoders?.audio;
    glue.og_web_set_capability_prefetcher?.((names) => {
      loadCapabilities(decodeWire<string[]>(names))
        .then(() => capabilityLoader().registerAllIntoHost(glue, false))
        .catch(() => {});
    });
    installImageDecoder(glue);
    installTranscoder(glue, data.basis, dag.basis);

    // Join Track D staged cooked files into the instantiated WASM host.
    let fetched: Fetched | null = null;
    if (dag.bundle) {
      fetched = commitStagedBundle(glue, dag.bundle);
      installFetcher(glue, fetched.integrity, fetched.integrityByDir);
    }
    run.boot.phase("bundle");

    if (data.trace) boundHost()?.abi.og_engine_trace(TRACE_BEFORE_ENGINE, true);
    const created = createEngine(game, {
      ...(data.seed === undefined ? {} : { seed: data.seed }),
      ...(data.root === undefined ? {} : { root: data.root }),
      ...(data.content ? { content: data.content } : {}),
      ...(data.contentLater ? { contentLater: true } : {}),
      ...(data.project === undefined ? {} : { project: data.project }),
      ...(data.locale ? { locale: data.locale } : {}),
      deferStart: true,
      a11y: true,
    });
    if (!created.ok) throw new Error(created.reason);
    const engine = created.value;
    run.engine = engine;
    if (data.telemetry) boundHost()?.abi.og_engine_perf(engine.id, true, false);
    const sourceMap = (typeof __OG_PUBLISH__ !== "undefined" && __OG_PUBLISH__) || isPublishBuild() === true ? null : loadOwnSourceMap();
    if (data.trace) {
      run.trace.turn(engine, true);
      boundHost()?.abi.og_engine_trace(TRACE_BEFORE_ENGINE, false);
    }
    engine.setClock(systemClock("browser"));
    engine.attachPlatform(toPage("none", [], run.platformCounter));
    engine.attachServer(serverToPage("none", false));
    if (data.viewport) glue.og_web_set_viewport(engine.id, encodeWire(data.viewport));
    run.ring = data.ring;
    run.probes.rings = data.rpc;
    run.boot.phase("create");

    let tier = "none";
    if (data.canvas || data.offscreen) {
      run.canvas = data.canvas;
      const ua = data.canvas ? navigator.userAgent : "";
      const cpuPassTimingOnly = /AppleWebKit\//.test(ua) && !/Chrome\/|Chromium\//.test(ua);
      const attaching = data.canvas
        ? glue.og_web_attach_canvas(engine.id, data.canvas, data.lowPower === true, data.highDynamicRange, cpuPassTimingOnly, data.renderTier)
        : glue.og_web_attach_offscreen(engine.id, data.offscreen!.width, data.offscreen!.height, data.renderTier);
      const attached = await attaching.then(
        (bytes) => {
          const answer = decodeWire<Result<string>>(bytes);
          return answer.ok ? { tier: answer.value, error: null } : { tier: "none", error: answer.reason };
        },
        (e: unknown) => ({ tier: "none", error: e instanceof Error ? e.message : String(e) }),
      );
      if (attached.error !== null) {
        if (/^no (GPU|WebGPU) adapter/.test(attached.error)) return self.postMessage({ type: "unsupported", reason: "the browser found no WebGPU adapter" });
        throw new Error(`WebGPU did not start: ${attached.error}`);
      }
      tier = attached.tier;
      run.rendering = true;
    }
    run.boot.phase("attach");

    const gpu = data.telemetry && run.rendering ? deviceReport(glue, engine.id, run.canvas) : null;
    run.lastTier = tier;
    run.lanes = lanes;
    const loaded = fetched ? await prepareTextures(glue, engine.id, fetched, progress) : null;
    run.boot.phase("transcode");
    await sourceMap;

    const prepared = await engine.prepare();
    if (!prepared.ok) throw new Error(prepared.reason);
    // Settle all async capability sidecars and lock the vtable before tick 0
    // (guarantees zero post-first-tick blocking loads).
    await settleCapabilities();
    capabilityLoader().registerAllIntoHost(glue, true);

    progress(1, "ready");
    run.ready = true;
    self.postMessage({
      type: "ready",
      engine: engine.id,
      rate: engine.rate,
      tier,
      transport: run.ring ? "ring" : "message",
      rpc: run.probes.rings ? "ring" : "message",
      textureFormat: loaded?.textureFormat ?? null,
      files: loaded?.files ?? 0,
      textures: loaded?.textures ?? 0,
      lanes,
      capabilities: loadedCapabilities(),
      ...(gpu ? { gpu } : {}),
    });
    void loop.requests();
    if (data.autoplay) {
      run.playing = true;
      loop.schedule();
    } else if (run.rendering) {
      let primed = false;
      if (data.prime && engine.probe.tick() === 0) {
        const first = engine.advance(1);
        if (!first.ok) throw new Error(first.reason);
        primed = true;
      }
      run.boot.phase("prime");
      progress(1, "prime");
      const at = performance.now();
      const behindGate = {
        stop: () => run.playing || run.crashed,
        pending: () => run.engine?.platformPending() ?? 0,
        advance: () => (run.engine ? run.engine.advance(1) : { ok: false, reason: "no engine" }),
      };
      if (primed) {
        gate.settling = true;
        try {
          await settle(run.platformCounter, behindGate.advance, { until: at + SETTLE_FIRST_MS, stop: behindGate.stop, pending: behindGate.pending });
        } finally {
          gate.settling = false;
        }
      }
      run.boot.phase("settle");
      gate.present();
      if (primed && (run.platformCounter.waiting > 0 || run.platformCounter.fresh || behindGate.pending() > 0)) {
        void settle(run.platformCounter, behindGate.advance, { until: at + SETTLE_MS, stop: behindGate.stop, pending: behindGate.pending, drawn: () => gate.present() })
          .then((n) => n > 0 && console.info(`[og] behind the gate: ${n} settling tick(s) applied answers that landed after the first frame`))
          .catch((e: unknown) => run.crash(e instanceof Error ? e.message : String(e)));
      }
    }
  } catch (e) {
    run.crash(e instanceof Error ? e.message : String(e));
  }
}
