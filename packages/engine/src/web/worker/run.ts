// The engine Worker's run (worker.ts): the engine and its glue once started,
// the clock the frames keep, whether it plays, and how it fails. Every other
// concern of the Worker (the frame loop, the play gate, the calls, the boot)
// reads and moves the run through this object.

import type { Engine } from "../../runtime.ts";
import { decodeWire } from "../../runtime/wire.ts";
import type { Result } from "../../runtime/result.ts";
import type { WebPanicReport } from "../../../types/internal.d.ts";
import type { WorkerAudio, WebAudioGlue } from "../audio.ts";
import type { WebExtras, WebGlue } from "../host.ts";
import { drainRing, stampAt, takeRingSlots, type InjectedInput } from "../input.ts";
import { PlatformCounter } from "../settle.ts";
import type { HostError } from "../shell.ts";
import { currentDevice, pipelineCompiles, pipelineStats, stopDevice } from "./device.ts";
import type { WorkerScope } from "./messages.ts";
import { BootClock, EngineTrace, PageRelay, ProbeRequests } from "./state.ts";

declare const self: WorkerScope;

/** The wasm-bindgen glue the engine runs in, with the web host's extras. */
export type Glue = WebGlue & WebExtras & WebAudioGlue;

/** A message to the shell. */
export const post = (message: Record<string, unknown>) => self.postMessage(message);

/**
 * What a failure was: a Rust panic the wasm recorded before it trapped
 * (`og_web_panic`: its message, location, tick and lane), or else `message`
 * at the last tick a frame reached.
 */
export function hostErrorOf(panic: Uint8Array | undefined, message: string, tick: number | null): HostError {
  try {
    const p = panic ? decodeWire<WebPanicReport | null>(panic) : null;
    if (p && p.kind === "panic") {
      return { kind: "panic", message: p.message ?? message, tick: typeof p.tick === "number" ? p.tick : tick, lane: p.lane ?? null, location: p.location || null };
    }
  } catch {
    /* malformed wire: no panic report */
  }
  return { kind: "error", message, tick, lane: null, location: null };
}

/** One line for the crash card and the log: `panic at tick 41 in a lane (cull): … (file:line:col)`. */
export function describeHostError(e: HostError): string {
  if (e.kind !== "panic") return e.message;
  return `panic at tick ${e.tick ?? "?"}${e.lane ? ` in a lane (${e.lane})` : ""}: ${e.message}${e.location ? ` (${e.location})` : ""}`;
}

export class Run {
  engine: Engine | null = null;
  glue: Glue | null = null;
  /** The input ring, on a cross-origin isolated page. */
  ring: SharedArrayBuffer | undefined;
  canvas: OffscreenCanvas | undefined;
  /** Unconsumed images, or null when the browser presents the canvas directly. */
  bitmapPending: number | null = null;
  /** The page's last word on its dynamic range, for a renderer not made yet. */
  highDynamicRange = false;
  /** The page said high: the next frame drawn on the canvas shows whether it took it. */
  rangeAsked = false;
  /** The canvas is one the page made after the browser lost the first (FrameLoop.canvasLost). */
  canvasReplaced = false;
  rendering = false;
  playing = false;
  /** The files the engine asked for after the boot and got (boot.ts `installFetcher`). */
  fetched: ReadonlySet<string> = new Set();
  /** The page's loading screen covers the canvas: a frame for it prepares and draws nothing (og-render `set_covered`). */
  covered = false;
  /** A manual clock has taken over; the play gate no longer has idle time. */
  driven = false;
  /** The engine whose first scripted frame had its pipelines prepared (worker/calls.ts `frame`). */
  prepared: { engine: Engine; device: ReturnType<typeof currentDevice> } | null = null;
  ready = false;
  crashed = false;
  firstFrame = false;
  /** The opening scene is all there, or no loading screen waits for it (Engine.opening, asked by the gate). */
  whole = true;
  /** The last drawn display frame's timestamp (0: none since play began). */
  last = 0;
  /** Real time not yet simulated after the last frame (its answer's `behind`), ms. */
  behind = 0;
  /** The tick the last frame reached (a crash's tick when no panic names one). */
  lastTick: number | null = null;
  /** What the trace's document records beside its events: the renderer's tier and the lanes. */
  lastTier = "none";
  lanes: unknown = null;
  audio: WorkerAudio | null = null;
  /** The audio decoder Worker's script (the start message's `decoders.audio`). */
  audioDecoder: string | undefined;
  /** What the page was asked and answered: the ticks behind the gate apply its answers (settle.ts). */
  readonly platformCounter = new PlatformCounter();
  /** Where the boot went (BootPhases), sent with the first frame. */
  readonly boot = new BootClock();
  /** What the page was last told of a frame's answer. */
  readonly page = new PageRelay(post);
  /** The run's trace while one is recorded. */
  readonly trace = new EngineTrace();
  /** The probe's requests: answered between frames, a pending capture on a later one. */
  readonly probes: ProbeRequests;

  /** `schedule` asks for a display frame (the frame loop's). */
  constructor(schedule: () => void) {
    this.probes = new ProbeRequests({ engine: () => this.engine, call: (frame) => this.probeCall(() => this.engine!.call(frame)), rendering: () => this.rendering, captureReady: () => this.captureReady(), unmade: () => pipelineCompiles(this.glue).filter((c) => c.made === null).map((c) => c.label), crash: (message) => this.crash(message), schedule }, post);
  }

  /** A playing page captures its display history; a harness captures a settled reference, on every request and retry. */
  probeCall<T>(call: () => T): T {
    return this.playing ? call() : this.withFrameKind("scripted", call);
  }

  /**
   * Whether the pipelines a capture draws with are made. A capture waits for every one it meets, and a wait compiles
   * on the GPU process's main task: while a game loads that held up every compile in flight until the watchdog
   * retired the device. So until they are, frames that do not tick start them on the browser's asynchronous constructors.
   */
  captureReady(): boolean {
    const engine = this.engine!;
    const device = currentDevice();
    // A capture uploads whatever is still waiting, and draws it with pipelines no display frame has asked for.
    const whole = () => pipelineStats(this.glue).framePending === 0 && this.uploadsPending() === 0 && this.glue!.og_web_scene_whole();
    const ready = () => (this.playing ? whole() : this.prepared?.engine === engine && this.prepared.device === device);
    if (ready()) return true;
    if (pipelineStats(this.glue).framePending > 0 || this.presentBusy()) return false;
    const draw = () => {
      if (this.covered) this.glue!.og_web_covered?.(false);
      const answered = engine.frame(0);
      if (this.covered) this.glue!.og_web_covered?.(true);
      return answered;
    };
    const answered = this.playing ? draw() : this.withFrameKind("prepare", draw);
    if (!answered.ok) throw new Error(answered.reason ?? "the engine refused a frame");
    this.relay(answered);
    if (!this.playing && whole()) this.prepared = { engine, device };
    return ready();
  }

  /** A script's clock goes on: the opening takes no ticks beside its own, and the rest of the scene comes in them. */
  drive(engine: Engine): void {
    if (this.whole) return;
    this.whole = true;
    engine.presentResume();
  }

  /** A gate retry can interleave with a harness waiting on GPU promises. */
  withFrameKind<T>(kind: "prepare" | "scripted", call: () => T): T {
    const set = (name: "prepare" | "scripted" | "display") => {
      const result = decodeWire<Result<void>>(this.glue!.og_web_frame_kind(this.engine!.id, name));
      if (!result.ok) throw new Error(result.reason);
    };
    set(kind);
    // A trap can leave the renderer borrowed. Re-entering wasm then
    // replaces the original error with a second panic in set_frame_kind.
    const result = call();
    set("display");
    return result;
  }

  /** A line of the console or the engine's log, to the shell (the crash card's last lines). */
  log(text: string): void {
    self.postMessage({ type: "log", lines: [text] });
  }

  flushLog(): void {
    if (!this.engine) return;
    const lines = this.engine.takeLog();
    if (lines.length > 0) self.postMessage({ type: "log", lines: lines.map((l) => `tick ${l.tick}: ${l.warning ? "warning: " : ""}${l.text}`) });
  }

  crash(message: string): void {
    if (this.crashed) return;
    this.crashed = true;
    this.playing = false;
    // Only a trap can come of a failed allocation (every browser's message for one says unreachable).
    const refused = /unreachable/i.test(message) ? this.glue?.og_web_refused_allocation?.() ?? 0 : 0;
    let error: HostError;
    if (refused > 0) {
      // Rust aborted with whatever it had borrowed still borrowed: taking the log would panic over the cause.
      error = { kind: "error", message: `out of memory: an allocation of ${refused} bytes failed`, tick: this.lastTick, lane: null, location: null };
      // Where it failed is for the console: the message may be the trap's whole stack.
      console.error(`${error.message}\n${message}`);
    } else {
      let panic: Uint8Array | undefined;
      try {
        // A trap after a Rust panic: the panic hook recorded what it said, where and when.
        panic = this.glue?.og_web_panic?.(this.engine?.id ?? 0);
      } catch {
        /* the module is past answering */
      }
      error = hostErrorOf(panic, message, this.lastTick);
      try {
        this.flushLog();
      } catch {
        /* the engine may be the thing that broke */
      }
    }
    const text = describeHostError(error);
    self.postMessage(this.ready ? { type: "crash", message: text, error } : { type: "error", message: text, error });
  }

  /** Only uploads advance on another draw. Font faces arrive independently. */
  uploadsPending(): number {
    return (this.glue?.og_web_textures_deferred?.() ?? 0) + (this.glue?.og_web_meshes_deferred?.() ?? 0);
  }

  assetsWaiting(): boolean {
    return this.uploadsPending() > 0 || (this.glue?.og_web_fonts_pending?.() ?? 0) > 0;
  }

  /**
   * Neither a page consuming a bitmap nor its display frame implies that the GPU has finished its work. Bound both queues.
   * On a canvas of its own the display does not pace the Worker either: past the browser's room for unread commands, the
   * next buffer write blocks it until the GPU has caught up, 30 to 150 ms in the middle of a frame. The browser answers a
   * finished frame late, so a bound of two or three there costs frames a GPU with time to spare would have drawn.
   */
  presentBusy(): boolean {
    const most = this.bitmapPending === null && !this.canvasReplaced ? 4 : 2;
    return (this.bitmapPending ?? 0) >= 2 || this.glue!.og_web_frames_in_flight(this.engine!.id) >= most;
  }

  /** Gate, play and scripted frames race to present the first complete scene. */
  relay(answered: ReturnType<Engine["frame"]>): void {
    this.trace.take(this.engine);
    this.page.relay(answered);
    if (!this.rendering || !answered.ok || answered.rendered === false) return;
    if (this.firstFrame && this.bitmapPending === null && !this.rangeAsked) return;
    // Includes pending presentation during device recovery and on a readback canvas.
    if (this.glue!.og_web_frame_skipped() !== 0) return;
    if (this.rangeAsked && this.glue!.og_web_scene_whole()) this.rangeTaken();
    if (this.bitmapPending !== null) {
      const image = this.canvas!.transferToImageBitmap();
      self.postMessage({ type: "bitmap", image }, [image]);
      this.bitmapPending++;
    }
    if (this.firstFrame || this.assetsWaiting()) return;
    // Behind the gate the screen lifts on the whole scene; a clock that runs meets it in play.
    if (!this.whole && !this.playing && !this.driven) return;
    this.firstFrame = true;
    this.boot.phase("present");
    post(this.boot.firstFrame(pipelineStats(this.glue)));
  }

  /**
   * The canvas was drawn on since the page said high. One that is not `extended`, because the game asked for less
   * or the browser has no such canvas, is back at standard range, and the page is told.
   */
  rangeTaken(): void {
    this.rangeAsked = false;
    const context = this.canvas?.getContext("webgpu") as { getConfiguration?(): { toneMapping?: { mode?: string } } | null } | null | undefined;
    if (context?.getConfiguration?.()?.toneMapping?.mode === "extended") return;
    this.highDynamicRange = false;
    this.glue!.og_web_set_dynamic_range?.(this.engine!.id, false);
    post({ type: "range-standard" });
  }

  /**
   * An event with the page's time becomes one with its `at` within the tick
   * that reads it (input.ts stampAt): `now` is this Worker's clock now (a
   * frame's timestamp, or a message's arrival), on the same timeline as `last`.
   */
  stamped(event: InjectedInput, now: number): InjectedInput {
    const engine = this.engine;
    if (!engine || !("time" in event) || event.time === undefined) return event;
    const { time, ...rest } = event;
    const ahead = this.behind + (this.last ? Math.max(0, now - this.last) : 0);
    return { ...rest, at: stampAt(time, performance.timeOrigin + now, ahead, 1000 / engine.rate) } as InjectedInput;
  }

  pumpInput(now: number): void {
    if (!this.engine || !this.ring) return;
    const batch = this.glue?.og_web_pump_input_ring;
    if (batch) {
      const slots = takeRingSlots(this.ring);
      if (slots) {
        const ahead = this.behind + (this.last ? Math.max(0, now - this.last) : 0);
        batch(this.engine.id, slots, performance.timeOrigin + now, ahead, 1000 / this.engine.rate);
      }
      return;
    }
    for (const event of drainRing(this.ring)) this.engine.probe.input(this.stamped(event, now));
  }

  /** Stop frame/warm producers, drop the renderer, then settle its outstanding compiler promises. */
  async destroy(): Promise<void> {
    const engine = this.engine;
    this.engine = null;
    this.prepared = null;
    this.playing = false;
    this.rendering = false;
    this.probes.rings = undefined;
    try {
      try {
        this.audio?.close();
      } finally {
        this.audio = null;
        engine?.destroy();
      }
    } finally {
      // Drop the tickets first so a rejection cannot trigger a synchronous
      // fallback. Drain the wasm promise microtasks before Dawn closes, not
      // the driver's uninterruptible constructors or a stale stats counter.
      stopDevice();
      this.glue = null;
      await new Promise((done) => setTimeout(done, 0));
    }
  }
}
