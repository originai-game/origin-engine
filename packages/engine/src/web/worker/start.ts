// The engine Worker's 4-track Parallel DAG Web Boot:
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

import { boundHost, createEngine, fixedClock, isPublishBuild, systemClock, type GameToken } from "../../runtime.ts";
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
import { loadWebHost } from "../host.ts";
import { settle, SETTLE_FIRST_MS, SETTLE_MS } from "../settle.ts";
import { webGpuMissing } from "../webgpu.ts";
import { chooseDecoder } from "../video.ts";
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

/** Boots `game` via the 4-track Parallel DAG Web Boot; a failure is the run's crash. */
export async function start(game: GameToken, data: Start, run: Run, gate: Gate, loop: FrameLoop): Promise<void> {
  try {
    fetchState(data.network);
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
      trackGpu: () => Promise.all([
        data.canvas || data.offscreen ? webGpuMissing(!!data.lowPower) : Promise.resolve(null),
        chooseDecoder(),
      ]),

      // Track B: Microsecond SAB probe + stream-compile core WASM.
      trackWasm: async () => {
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
              await loadWebHost(g, stream, data.lanes.threads);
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
          await loadWebHost(g, stream, undefined);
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

    const [gpuMissing, decoder] = dag.gpu;
    if (gpuMissing) {
      // Chrome can fail to open its first command buffer while the GPU process starts.
      // Confirm a failed early probe after the other boot tracks have settled.
      const reason = await webGpuMissing(!!data.lowPower);
      if (reason) return self.postMessage({ type: "unsupported", reason });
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
      }, (message) => run.crash(message), () => loop.canvasLost());
    }
    glue.og_web_set_loading?.(
      (_engine, stage, fraction, label) => gate.report(stage, fraction, label),
      () => gate.idle(),
    );
    run.boot.phases.tracks = dag.timings;
    run.boot.phase("parallel");

    // Wire browser-backed async helpers (zero sync XHR).
    installInflater(glue);
    installVideo(glue, decoder, data.av1, data.decoders?.av1);
    run.audioDecoder = data.decoders?.audio;
    installImageDecoder(glue);
    installTranscoder(glue, data.basis, dag.basis);

    // Join Track D staged cooked files into the instantiated WASM host.
    let fetched: Fetched | null = null;
    if (dag.bundle) {
      fetched = commitStagedBundle(glue, dag.bundle);
      run.fetched = installFetcher(glue, fetched.integrity, fetched.integrityByDir, () => gate.landed());
    }
    run.boot.phase("bundle");

    if (data.trace) boundHost()?.abi.og_engine_trace(TRACE_BEFORE_ENGINE, true);
    const created = createEngine(game, {
      ...(data.seed === undefined ? {} : { seed: data.seed }),
      ...(data.root === undefined ? {} : { root: data.root }),
      ...(data.content ? { content: data.content } : {}),
      ...(data.contentLater ? { contentLater: true } : {}),
      ...(data.roomsLater ? { roomsLater: true } : {}),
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
    engine.setClock(data.clock === undefined ? systemClock("browser") : fixedClock(engine, data.clock));
    engine.attachPlatform(toPage("none", [], run.platformCounter));
    engine.attachServer(serverToPage("none", false));
    if (data.viewport) glue.og_web_set_viewport(engine.id, encodeWire(data.viewport));
    run.ring = data.ring;
    run.probes.rings = data.rpc;
    run.boot.phase("create");

    let tier = "none";
    if (data.canvas || data.offscreen) {
      run.canvas = data.canvas;
      run.bitmapPending = data.bitmapPresentation ? 0 : null;
      const ua = data.canvas ? navigator.userAgent : "";
      const cpuPassTimingOnly = /AppleWebKit\//.test(ua) && !/Chrome\/|Chromium\//.test(ua);
      const attaching = data.canvas
        ? glue.og_web_attach_canvas(engine.id, data.canvas, data.lowPower === true, run.highDynamicRange ?? data.highDynamicRange, cpuPassTimingOnly, data.renderTier)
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
      capabilities: [],
      ...(gpu ? { gpu } : {}),
    });
    void loop.requests();
    if (data.autoplay) {
      run.playing = true;
      loop.schedule();
    } else if (run.rendering) {
      // The cover stays for the press the page's gate takes; a harness has neither.
      glue.og_web_gate(engine.id, data.prime ? onBar("prime", 1) : undefined);
      let primed = false;
      if (data.prime && engine.probe.tick() === 0) {
        const first = engine.advance(1);
        if (!first.ok) throw new Error(first.reason);
        primed = true;
        // The screen lifts on what this tick left before the camera, all of it.
        run.whole = false;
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
