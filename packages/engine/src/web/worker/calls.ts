// The shell's `call`s to the engine Worker (worker.ts), by method: a
// harness's ticks and frames, the command channel, the probe, and what the
// Worker measured of the run.

import { beginBundle, boundHost, type Engine } from "../../runtime.ts";
import { decodeWire, encodeWire } from "../../runtime/wire.ts";
import type { Result } from "../../runtime/result.ts";
import type { EnginePerfReport, ProbeMemory } from "../../../types/index.d.ts";
import type { HostDevRefresh, WebLanesReport } from "../../../types/internal.d.ts";
import { deviceReport } from "../boot.ts";
import { adapterName } from "../webgpu.ts";
import { compiling, currentDevice, GPU_STALL_MS, pipelineCompiles } from "./device.ts";
import { pumpRoom } from "./platform.ts";
import { pumpShared } from "./shared.ts";
import type { Run } from "./run.ts";
import { hot } from "../../ui/hot.ts";
import { workbenchCall } from "../../ui/workbench.ts";
import { readNativeUiFrame } from "../../runtime/ui-frame.ts";

export type Calls = Record<string, (e: Engine, args: unknown[]) => unknown>;

/** The adapter the renderer's device came from (webgpu.ts adapterName), `none` without a renderer. */
function adapterOf(run: Run): string {
  const report = run.engine && run.glue ? deviceReport(run.glue, run.engine.id, run.canvas) : null;
  return report ? adapterName(report["info"] as Parameters<typeof adapterName>[0]) : "none";
}

/** Display frames at most before an engine's first scripted frame, each after the pipelines the last one started. */
const PREPARE_FRAMES = 8;

/** The calls `run` answers. */
export function callsOf(run: Run): Calls {
  return {
    // A harness's ticks carry the room and the shared world as the page's own frames do: lockstep's inputs and the proposals leave with them.
    advance: (e, [n]) => {
      run.drive(e);
      const answered = e.advance(Number(n));
      pumpRoom(e);
      pumpShared(e);
      return answered;
    },
    command: (e, [action, args]) => e.command(String(action), (args as string[]) ?? []),
    /** The files the command channel wrote since the last call (a script's `dump_*`, as `og run --commands` writes them). */
    outputs: (e) => e.takeOutputs(),
    hash: (e) => e.hash(),
    /** The URLs of the files fetched after the boot so far. */
    fetched: () => [...run.fetched].map((path) => new URL(path.replaceAll("#", "%23"), self.location.href).href),
    /** What the engine holds (ProbeMemory: the wasm linear memory, the counted heap, the world, streaming, audio), in every build. */
    memory: (e) => {
      const bytes = run.glue?.og_web_memory?.(e.id);
      if (!bytes) return null;
      const answer = decodeWire<Result<ProbeMemory | null>>(bytes);
      if (!answer.ok) throw new Error(answer.reason);
      return answer.value;
    },
    /**
     * The display frame drawn last as RGBA8 rows (the probe's Capture::frame,
     * `og render`'s every-frame capture), or null until its readback lands: the
     * first call turns the keeping of frames on; ask again before the next frame.
     */
    renderFrame: (e) => {
      const error = currentDevice()?.renderError;
      if (error) throw error;
      const rgba = run.glue?.og_web_render_frame?.(e.id);
      return rgba && rgba.length > 0 ? rgba : null;
    },
    /** What the display draws now (og.render.display: the frame cap, render scale, automatic quality, device losses, GPU memory). */
    display: (e) => decodeWire(boundHost()!.abi.og_render_display(e.id)),
    /** Test hook: destroy the GPU device (og_web_lose_device); the next frames make the renderer again and the game goes on. */
    loseDevice: (e) => run.glue?.og_web_lose_device?.(e.id) ?? false,
    /** What the lanes did so far (crates/og-runtime/src/author/lanes.rs `report`). */
    lanes: (e) => {
      const bytes = run.glue?.og_web_lanes?.(e.id);
      return bytes ? decodeWire<WebLanesReport>(bytes) : null;
    },
    /** Test hook: the next item at lanes site `site` panics (og_web_lanes_fault); false when the module has no such hook or site. */
    fault: (e, [site]) => run.glue?.og_web_lanes_fault?.(e.id, String(site)) ?? false,
    frame: async (e, [ms]) => {
      run.driven = true;
      run.drive(e);
      // A scripted frame waits for every pipeline it meets, and on the web a wait compiles on the GPU process's main
      // task, where a cold driver cache outlasted Chrome's watchdog. So before an engine's first scripted frame, display
      // frames that do not tick (frame(0), as the play gate's first frame) start what it draws with on the browser's
      // asynchronous constructors, until one draws the whole scene with none compiling.
      const device = currentDevice();
      const check = () => {
        if (run.crashed || run.engine !== e) throw new Error("the engine stopped before the scripted frame");
        if (currentDevice() !== device) throw new Error("WebGPU device lost or replaced during the scripted frame");
        if (device?.renderError) throw device.renderError;
      };
      const wait = async (remaining: () => number, interval: number, work: string) => {
        let previous = Infinity;
        let completed = device?.completed;
        let since = performance.now();
        let finish: (() => void) | undefined;
        try {
          for (;;) {
            check();
            const left = remaining();
            if (left <= 0) return;
            if (previous === Infinity) finish = run.trace.active?.wait(work, left);
            if (left < previous || completed !== device?.completed) since = performance.now();
            if (performance.now() - since >= GPU_STALL_MS) throw new Error(`WebGPU ${work} stalled during the scripted frame`);
            previous = left;
            completed = device?.completed;
            await new Promise((resolve) => setTimeout(resolve, interval));
          }
        } finally {
          finish?.();
        }
      };
      const settled = async () => {
        await wait(() => compiling(run.glue), 16, "pipeline compilation");
        if (run.bitmapPending !== null) await wait(() => Number(run.presentBusy()), 1, "bitmap presentation");
      };
      if (run.prepared?.engine !== e || run.prepared.device !== device) {
        for (let i = 0; i < PREPARE_FRAMES; i++) {
          await settled();
          check();
          const trace = run.trace.active;
          const start = trace?.now();
          const prepared = run.withFrameKind("prepare", () => e.frame(0));
          trace?.frame("prepare", start!, prepared);
          run.relay(prepared);
          if (run.glue!.og_web_frame_skipped() === 0 && compiling(run.glue) === 0) break;
        }
      }
      await settled();
      check();
      run.prepared = { engine: e, device };
      // A harness's frame is scripted: it waits for every pipeline it meets (og-render gpu/deferred.rs), as the
      // native one does. Its time is the harness's and the machine's, not the display's: automatic quality must
      // not read it (a loaded machine stepped the same script down a render-scale rung at a different tick each run).
      const trace = run.trace.active;
      const start = trace?.now();
      const answered = run.withFrameKind("scripted", () => e.frame(Number(ms)));
      trace?.frame("scripted", start!, answered);
      run.relay(answered);
      pumpRoom(e);
      pumpShared(e);
      // No display paces it: it answers once one frame is left on the GPU, as a native offscreen frame waits for
      // frame N-2. Unbounded, a software GPU fell a minute behind, and a capture waited out its budget behind them.
      await wait(() => run.glue!.og_web_frames_in_flight(e.id) - 1, 1, "frame submission");
      return answered;
    },
    /** og.shared.status on this page, as `og run --json` reports it natively (`shared`). */
    shared: (e) => decodeWire(boundHost()!.abi.og_shared_status(e.id)),
    /** og.net on this page: og.net.status (lockstep running, its start tick, the seats, the first divergent tick) and the shared hash, as `og run --json` reports them natively (`lockstep`, `netHash`). */
    net: (e) => {
      const abi = boundHost()!.abi;
      return { status: decodeWire(abi.og_net_status(e.id)), hash: abi.og_net_hash(e.id), room: decodeWire(abi.og_platform_room_info(e.id)) };
    },
    /** Field telemetry: the frames played since the last take, binned from the engine's performance record (og_engine_perf_frames), counting from now on; null when the page's build has telemetry off. */
    telemetry: () => (run.engine ? decodeWire(boundHost()!.abi.og_engine_perf_frames(run.engine.id)) : null),
    /**
     * The run's trace (src/trace.ts): `start` begins one (dropping any), `stop` ends it, `take` (the
     * default) answers the document so far, a Chrome trace as `og run --trace` writes it; null when
     * none is recorded or the module cannot trace.
     */
    trace: (_, [action]) => {
      const a = String(action ?? "take");
      if (a === "start") {
        run.trace.turn(run.engine, false);
        return run.trace.turn(run.engine, true);
      }
      if (a === "stop") return run.trace.turn(run.engine, false);
      if (!run.trace.active) return null;
      return run.trace.document(run.engine, { tier: run.lastTier, adapter: adapterOf(run), lanes: run.lanes }, pipelineCompiles(run.glue));
    },
    /**
     * The performance record (guide perf): `start` begins a fresh one, `stop` ends it, `report`
     * answers `{ json, text }` so far against `budgets` (a JSON object of line to ms). False when
     * the module cannot record.
     */
    perf: (_, [action, budgets]) => {
      const abi = boundHost()?.abi;
      if (!run.engine || !abi) return false;
      const a = String(action ?? "report");
      if (a === "start" || a === "stop") {
        abi.og_engine_perf(run.engine.id, a === "start", true);
        return true;
      }
      const answered = decodeWire<Result<EnginePerfReport>>(abi.og_engine_perf_report(run.engine.id, encodeWire(budgets ?? {})));
      if (!answered.ok) throw new Error(answered.reason);
      const report = { json: { ...answered.value.json } as Record<string, unknown>, text: answered.value.text };
      // The adapter the times were measured on (the renderer's own device), so CPU WebGPU is never read as a GPU.
      const adapter = adapterOf(run);
      report.json["adapter"] = adapter;
      report.text = report.text.replace(/^og perf: .*$/m, (head) => `${head} on ${adapter}`);
      // The pipelines asked for asynchronously and when each was made (og_web_pipeline_compiles):
      // the UI's and the overlay's by name, so one still compiling at Play shows.
      const all = pipelineCompiles(run.glue);
      report.json["pipelines"] = all;
      const ui = all.filter((c) => /^(ui|overlay)\b/.test(c.label));
      if (ui.length) {
        const ms = (v: number | null) => (v === null ? "compiling" : `${Math.round(v)} ms`);
        report.text += `\nui and overlay pipelines asked for asynchronously (${ui.length} of ${all.length})\n`;
        for (const c of ui) report.text += `  ${c.label.padEnd(32)} asked ${ms(c.asked).padStart(9)}  made ${ms(c.made).padStart(9)}  ${c.how ?? ""}\n`;
      }
      return report;
    },
    /**
     * A development build's live edit (the UI gallery): the cooked files a re-cook changed
     * (`[path, bytes]`, each path as the boot put it) replace those the engine holds, and what
     * they change is read again in place (og_runtime::dev_refresh): a document, a style or the
     * default style, the world, the code and the UI kept. No hot reload: a code change needs the
     * probe's `reload`. Answers `{ ms, putMs, steps, warnings }` timed in the Worker, or
     * `{ error }`.
     */
    devFiles: (e, [files]) => {
      const t0 = performance.now();
      for (const [path, bytes] of files as Array<[string, Uint8Array]>) run.glue?.og_web_put_file(path, bytes);
      const putMs = performance.now() - t0;
      const refreshed = run.glue?.og_web_dev_refresh?.(e.id);
      if (refreshed === undefined) return { error: "this engine module has no live edit (a publish build)" };
      const answer = decodeWire<Result<HostDevRefresh>>(refreshed);
      return { ...(answer.ok ? answer.value : { error: answer.reason }), putMs: Math.round(putMs * 10) / 10 };
    },
    /**
     * `og dev --web`'s code edit: the game's code bundle at `url` (build.ts `web-code`, which
     * reads the engine modules this page's own bundle kept) is imported, its declarations
     * replacing the old bundle's, and the probe's `reload` swaps it in (snapshot, swap,
     * restore: the world kept). Answers `{ importMs, reloadMs, report }`, timed in the Worker;
     * a failed import throws and the old code keeps running.
     */
    devCode: async (e, [url, uiOnly]) => {
      const t0 = performance.now();
      beginBundle();
      try { await import(/* @vite-ignore */ String(url)); }
      catch (error) { hot.abort(); throw error; }
      const t1 = performance.now();
      const replaced = hot.commit();
      const report = replaced && uiOnly === true ? { components: replaced } : e.probe.reload();
      const t2 = performance.now();
      const round = (ms: number) => Math.round(ms * 10) / 10;
      return { importMs: round(t1 - t0), reloadMs: round(t2 - t1), report };
    },
    /** `og dev --web`'s Stage channel: opens or closes the inspector (the `inspect` command). */
    inspector: (e, [open]) => e.command("inspect", [open ? "on" : "off"]),
    workbench: (e, [method, args]) => {
      if (method !== "frame") return workbenchCall(String(method), args as Record<string, unknown>);
      const answer = readNativeUiFrame(boundHost()!.abi.og_nativehost_inspect_frame(e.id));
      if (!answer.ok) throw new Error(answer.reason);
      return answer.value;
    },
    probe: (e, [member, ...rest]) => {
      const f = (e.probe as unknown as Record<string, unknown>)[String(member)];
      if (typeof f !== "function") throw new TypeError(`probe has no member '${String(member)}'`);
      const call = () => (f as (...a: unknown[]) => unknown)(...rest);
      // While the game plays, a capture is the frame the player sees next (its history, the display's render scale).
      // While a harness steps the frames (`frame`), the probe's calls are the script's too: a capture is a reference.
      return run.probeCall(call);
    },
  };
}
