// The engine Worker: the wasm instance, the renderer on
// the OffscreenCanvas the shell transferred, and the game bundle. A game's
// worker entry is two lines (og build writes it):
//
//   import { startWorker } from "@origingame/engine/web/worker";
//   import game from "./game.ts";
//   startWorker(game);
//
// The shell (shell.ts) sends `start`, then `call`s. With `root`, the Worker
// fetches the game's cooked bundle before the engine starts (the manifest,
// then every blob in parallel) and hands it to the wasm; once the renderer is
// attached it transcodes the Basis textures with the vendored transcoder
// (basis.ts) to the block format the renderer takes for each kind (BC7/BC5,
// ASTC 4x4 or ETC2/EAC, else RGBA8), so every load of the bundle completes at
// once, before the game starts; later files are fetched on request.
// Probe frames arrive through the request ring (rpc-ring.ts) when the page is
// cross-origin isolated, else as `rpc` messages; input arrives through the
// input ring, else as `input` messages. Ticks follow the display frame:
// requestAnimationFrame in the Worker, else the page's, which the shell
// sends on request (`vsync`); or, without autoplay, the shell's `advance`
// calls. The shell measures the display's refresh on the page and tells it
// (`refresh`): automatic quality's budget.
//
// Messages to the shell: { type: "progress", value: 0..1, stage, loaded,
// total } (bytes of the wasm and the cooked bundle actually received, so the
// value is real and never goes backwards), then { type: "ready", engine,
// tier, transport, rpc, textureFormat, files, textures }, or { type:
// "unsupported", reason } (no adapter: og_web_attach_canvas found none
// once the world was made) or { type: "error", message } before ready; { type: "frame", first, boot } after the first
// rendered frame (`boot`: BootPhases, where the Worker's boot went); { type: "crash", message, error } when the engine fails after
// ready (a trap, a Rust panic on the engine's thread or in a lane, a failing
// system, an uncaught error; `error` is the structured HostError of shell.ts:
// kind, message, tick, lane, location); { type: "beat", tick } about once a
// second while frames play, which the shell's frame deadline watches;
// { type: "vsync" } when a Worker without requestAnimationFrame wants the
// page's next display frame (answered with a `vsync` carrying its time);
// { type: "canvas-lost" } when the browser lost the canvas with the GPU device (answered with a new `canvas`);
// { type: "log", lines } with
// the engine's log and the Worker's console (the crash card shows the last
// 200); { type: "text", target } when the UI's focused text control changes
// and { type: "copy", text } when a copy took text (text-input.ts); { type: "haptics", patterns } when the UI's feedback played haptics (haptics.ts); { type: "rumble", rumble } when og.input.rumble asked for one (gamepad.ts playRumble); { type: "a11y", update } when the UI's
// accessibility tree changed (a11y.ts); { type: "load-failure", file, reason } when a file
// of the bundle did not arrive (loadFailure: field telemetry's load failures); { type: "cursor", cursor, image } when the UI's pointer shape changed (og.ui.frameCursor, and its CSS url() image or null); { type: "pointer-lock", wanted } when og.PointerLock.wanted
// changed (the shell requests the lock on the next press on the canvas, or exits it);
// { type: "result", id, value | error } for `call` (`advance`,
// `command`, `hash`, `frame`, `probe`, `perf`: the engine's performance
// record, the only record of the played frames' times, and `telemetry`: its
// frames binned since the last take, with `start`'s `telemetry: true`); { type: "rpc",
// frame } for an answer that did not cross the ring.
//
// Requests on the ring are served between frames by the request loop
// whether or not the clock is playing (a page whose display frames stop, a
// hidden tab or frame, still answers), and the loop always waits for the
// next request instead of spinning: a waiting request used to starve the
// Worker's animation frames while the clock played, so isolated pages never
// answered.

import type { GameToken } from "../runtime.ts";
import { boundHost } from "../runtime.ts";
import { message } from "../runtime/engine.ts";
import { encodeWire } from "../runtime/wire.ts";
import { WorkerAudio } from "./audio.ts";
import { basisJob } from "./boot.ts";
import { callsOf } from "./worker/calls.ts";
import { Gate } from "./worker/gate.ts";
import { FrameLoop } from "./worker/loop.ts";
import type { WorkerScope } from "./worker/messages.ts";
import { pumpRoom, serverToPage, toPage } from "./worker/platform.ts";
import { pumpShared, sharedHost, sharedSession } from "./worker/shared.ts";
import { Run } from "./worker/run.ts";
import { start } from "./worker/start.ts";
export type { BootPhases } from "./worker/state.ts";
export { BEAT_MS } from "./worker/loop.ts";
export { describeHostError, hostErrorOf } from "./worker/run.ts";

declare const self: WorkerScope;

/** The most log lines the Worker keeps for a crash card. */
export const LOG_LINES = 200;

/**
 * Run `game` in this Worker, driven by the shell's messages. Its concerns
 * live under worker/: the run's state and how it fails (run.ts), the frame
 * loop (loop.ts), the play gate (gate.ts), the boot (start.ts), the calls
 * (calls.ts), og.platform and the rooms (platform.ts), the GPU device, its pipeline mode and
 * the warm-up's pacing (device.ts), and the state each frame keeps (state.ts).
 */
export function startWorker(game: GameToken): void {
  // The probe's requests ask the frame loop, made after the run, for frames.
  const run = new Run(() => loop.schedule());
  const gate = new Gate(run);
  const loop = new FrameLoop(run, gate);

  // The console and the engine's log reach the shell (the crash card's last lines).
  const consoleRef = (globalThis as unknown as { console?: Record<string, (...a: unknown[]) => void> }).console;
  if (consoleRef) {
    for (const level of ["error", "warn", "log", "info"] as const) {
      const original = consoleRef[level]?.bind(consoleRef);
      consoleRef[level] = (...args: unknown[]) => {
        original?.(...args);
        try {
          run.log(`${level === "log" || level === "info" ? "" : `${level}: `}${args.map((a) => (a instanceof Error ? message(a) : typeof a === "string" ? a : JSON.stringify(a))).join(" ")}`);
        } catch {
          /* an unserializable argument is not worth a crash */
        }
      };
    }
  }
  self.addEventListener?.("error", (e) => run.crash(e.message ?? String(e.error)));
  self.addEventListener?.("unhandledrejection", (e) => run.crash(e.reason instanceof Error ? e.reason.message : String(e.reason)));

  const calls = callsOf(run);

  self.onmessage = ({ data }) => {
    // a copy of this Worker in the boot's Basis pool.
    if ((data as { type: string }).type === "og-basis") return basisJob(data as unknown as Parameters<typeof basisJob>[0]);
    if (data.type === "start") return start(game, data, run, gate, loop);
    // Also closes a partially booted or crashed run. Headless replays await
    // it before destroying Dawn; no timer may start another compile meanwhile.
    if (data.type === "stop") return run.destroy();
    if (data.type === "dynamic-range") run.highDynamicRange = data.high;
    const engine = run.engine;
    if (!engine || run.crashed) {
      // A request is answered even now, so that nothing on the page waits for an answer that never comes.
      const why = run.crashed ? "the engine stopped" : "the engine has not started";
      if (data.type === "call") self.postMessage({ type: "result", id: data.id, error: why });
      if (data.type === "rpc") run.probes.refuse(data.frame, why, false);
      return;
    }
    const glue = run.glue;
    if (data.type === "canvas") loop.canvas(data.canvas);
    if (data.type === "bitmap-consumed" && run.bitmapPending) run.bitmapPending--;
    if (data.type === "input") engine.probe.input(run.stamped(data.event, performance.now()));
    if (data.type === "viewport" && glue) glue.og_web_set_viewport(engine.id, encodeWire(data.viewport));
    if (data.type === "resize" && glue) {
      if (run.canvas) {
        const w = Math.max(1, data.width);
        const h = Math.max(1, data.height);
        if (run.canvas.width !== w) run.canvas.width = w;
        if (run.canvas.height !== h) run.canvas.height = h;
      }
      glue.og_web_resize?.(engine.id, data.width, data.height);
      glue.og_web_set_viewport(engine.id, encodeWire(data.viewport));
      if (!run.playing) gate.present();
    }
    if (data.type === "dynamic-range") glue?.og_web_set_dynamic_range?.(engine.id, data.high);
    if (data.type === "fullscreen") engine.presentFullscreen(data.on);
    if (data.type === "refresh") engine.presentRefresh(data.hz);
    if (data.type === "vsync") loop.vsync(data.time - performance.timeOrigin);
    if (data.type === "mouse-report") glue?.og_web_mouse_report?.(engine.id, data.active, data.unsupported);
    if (data.type === "keyboard-layout") boundHost()?.abi.og_input_set_keyboard_layout(encodeWire(data.labels));
    if (data.type === "audio-latency") run.audio?.latency(data.latency);
    if (data.type === "audio" && glue && !run.audio) {
      const attached = WorkerAudio.attach(glue, engine.id, data, run.audioDecoder);
      if (attached.ok) run.audio = attached.value;
      else run.log(`warn: audio: ${attached.reason}`);
    }
    if (data.type === "rpc") run.probes.serve(data.frame, false);
    if (data.type === "platform-answer") {
      engine.answerPlatform(data.request, data.answer);
      run.platformCounter.answered();
    }
    if (data.type === "platform-notice") engine.notifyPlatform(data.notice);
    if (data.type === "platform-host") engine.attachPlatform({ ...toPage(data.host, data.capabilities, run.platformCounter, data.poll === true), time: data.time });
    if (data.type === "server-answer") engine.answerServer(data.request, data.answer);
    if (data.type === "server-notice") engine.notifyServer(data.notice);
    if (data.type === "server-host") engine.attachServer(serverToPage(data.host, data.connected, data.player, data.name, data.poll === true));
    if (data.type === "room-host") {
      engine.setRoomHost(data.host, data.join);
      // A Play link's join leaves now, not with the next frame (the page may be behind its gate).
      pumpRoom(engine);
    }
    if (data.type === "content") boundHost()?.abi.og_engine_set_content(engine.id, data.base);
    if (data.type === "room-events") {
      for (const event of data.events) engine.deliverRoom(event);
      pumpRoom(engine);
    }
    if (data.type === "shared-host") sharedHost(engine, data.host);
    if (data.type === "shared-session") sharedSession(engine, data.request, data.grant);
    if (data.type === "pressed") glue?.og_web_pressed(engine.id);
    if (data.type === "play") loop.play(data.on);
    if (data.type === "call") {
      try {
        run.pumpInput(performance.now());
        const call = calls[data.method];
        if (!call) throw new Error(`unknown call '${data.method}'`);
        const value = call(engine, data.args);
        // An async call (devCode's import) answers when it settles.
        if (value instanceof Promise) {
          value.then(
            (v) => self.postMessage({ type: "result", id: data.id, value: v }),
            (e) => self.postMessage({ type: "result", id: data.id, error: e instanceof Error ? e.message : String(e) }),
          );
        } else self.postMessage({ type: "result", id: data.id, value });
      } catch (e) {
        self.postMessage({ type: "result", id: data.id, error: e instanceof Error ? e.message : String(e) });
      }
      // A Worker driven by calls (a headless replay advancing ticks) runs
      // no frame loop to hand the engine's log on.
      run.flushLog();
    }
  };
}
