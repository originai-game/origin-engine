// The engine Worker's frame loop (worker.ts): a display frame at a time
// (requestAnimationFrame in the Worker; where the Worker has none, the
// page's, which the shell sends when asked: `vsync`, shell/display.ts; a
// timer where the display sends none), each pumping input and the probe's
// requests and, while the clock plays, handed to the engine
// (`engine.present`), which keeps the frame cap, measures the display
// (unless the shell told its refresh) and records the frame's time
// (crates/og-runtime/src/present/pacing.rs); and the loop that answers the
// probe's requests between frames whether the clock plays or not.

import { waitForFrames } from "../rpc-ring.ts";
import { PENDING_LOG, PENDING_ROOM, PENDING_SHARED, pendingBits } from "../../runtime/frame-header.ts";
import { isFrameHeaderActive } from "../../runtime/ui-sync.ts";
import { message } from "../../runtime/engine.ts";
import type { Gate } from "./gate.ts";
import type { WorkerScope } from "./messages.ts";
import { pumpRoom } from "./platform.ts";
import { pumpShared } from "./shared.ts";
import type { Run } from "./run.ts";

declare const self: WorkerScope;

/** How often, at most, a playing Worker tells the shell it is alive (`beat`), ms. */
export const BEAT_MS = 1000;

export class FrameLoop {
  readonly #run: Run;
  readonly #gate: Gate;
  #scheduled = false;
  /** The Worker's own display frame is asked for and has not come: a timer may have run a frame meanwhile, and asking again would run two loops. */
  #asked = false;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #lastBeat = 0;
  /** The page answers this Worker's `vsync` asks (it has no requestAnimationFrame): its display frames pace the loop. */
  #pageFrames = false;
  readonly #onFrame = (t: number) => {
    if (!this.#scheduled) return;
    this.#frame(t);
  };
  readonly #onDisplay = (t: number) => {
    this.#asked = false;
    this.#onFrame(t);
  };
  readonly #onTimer = () => {
    if (!this.#scheduled) return;
    this.#frame(performance.now());
  };

  constructor(run: Run, gate: Gate) {
    this.#run = run;
    this.#gate = gate;
  }

  #frame(now: number): void {
    const run = this.#run;
    this.#scheduled = false;
    clearTimeout(this.#timer);
    this.#timer = undefined;
    const engine = run.engine;
    if (!engine || run.crashed) return;
    const probes = run.probes;
    let drawn = true;
    try {
      // Input on every display frame, drawn or not: a capped frame's input is no later than the cap's interval.
      run.pumpInput(now);
      // Retries first: a capture asked this frame is requested now and answered on a later frame.
      probes.retry();
      probes.drain();
      // The clock holds while a capture waits for its readback: the engine is told to owe no time
      // for it. A display frame the cap skips is not drawn, and the next drawn one is handed the
      // time since the last drawn one, so the fixed tick runs on.
      if (run.playing && probes.waiting > 0) engine.presentResume();
      if (run.playing && probes.waiting === 0) {
        // Keep servicing input and captures, but a full queue is not a frame or a heartbeat.
        if (run.presentBusy()) return this.schedule();
        const trace = run.trace.active;
        const start = trace?.now();
        const answered = engine.present(now);
        trace?.frame("present", start!, answered, now);
        if (!answered.ok) {
          // The tick a system threw in, which a catch-up frame reaches past the last frame's.
          if (typeof answered.tick === "number") run.lastTick = answered.tick;
          run.crash(answered.reason ?? "the engine refused a frame");
          return;
        }
        drawn = answered.drawn;
        if (drawn) {
          run.behind = answered.behind ?? 0;
          run.relay(answered);
          const fh = isFrameHeaderActive();
          const bits = fh ? pendingBits() : 0xffffffff;
          if ((bits & PENDING_ROOM) !== 0) pumpRoom(engine);
          if ((bits & PENDING_SHARED) !== 0) pumpShared(engine);
          if (typeof answered.tick === "number") run.lastTick = answered.tick;
          this.#gate.warmCovered();
          run.audio?.pump();
        }
      }
      if (!isFrameHeaderActive() || (pendingBits() & PENDING_LOG) !== 0) run.flushLog();
    } catch (e) {
      run.crash(message(e));
      return;
    }
    // Alive: the shell's frame deadline hears from a playing Worker about once a second.
    if (run.playing && now - this.#lastBeat >= BEAT_MS) {
      this.#lastBeat = now;
      self.postMessage({ type: "beat", tick: run.lastTick });
    }
    if (drawn) run.last = now;
    if (run.playing || probes.waiting > 0) this.schedule();
  }

  /**
   * The next frame on the display: requestAnimationFrame in the Worker, else
   * the page's next display frame, asked of the shell (`vsync`). A display
   * that stops sending frames (a hidden page) gets a timer instead, so a
   * capture still lands; so does a Worker whose asks no page answers yet
   * (a display frame's interval, 16 ms).
   */
  schedule(): void {
    const own = !!self.requestAnimationFrame && !this.#run.canvasReplaced;
    const display = own || this.#pageFrames;
    if (!this.#scheduled) {
      this.#scheduled = true;
      if (!own) self.postMessage({ type: "vsync" });
      else if (!this.#asked) {
        this.#asked = true;
        self.requestAnimationFrame!(this.#onDisplay);
      }
    }
    // Also arm an already scheduled display callback: a capture may arrive
    // after it was requested, and a hidden/loaded canvas need not deliver it.
    if (this.#timer === undefined && (!this.#run.playing || this.#run.probes.waiting > 0 || !display)) {
      this.#timer = setTimeout(this.#onTimer, display ? 100 : 16);
    }
  }

  /**
   * The page's display frame this Worker asked for, at `now` on this
   * Worker's clock; never before the last frame, which a timer may have
   * run while the ask crossed.
   */
  vsync(now: number): void {
    this.#pageFrames = true;
    this.#onFrame(Math.max(now, this.#run.last));
  }

  /**
   * The browser lost the GPU device. When its GPU process died, Chrome shows
   * nothing more that is drawn to the canvas, and sends a Worker holding such
   * a canvas no display frames. The renderer waits for the canvas the page
   * puts over it, and from here on the page's display frames pace the loop: a
   * hidden page has none, as before.
   */
  canvasLost(): void {
    const run = this.#run;
    if (!run.engine || !run.canvas || run.bitmapPending !== null) return;
    run.glue!.og_web_replace_canvas(run.engine.id);
    run.canvasReplaced = this.#pageFrames = true;
    self.postMessage({ type: "canvas-lost" });
    // The frame asked for may never come.
    if (this.#scheduled) self.postMessage({ type: "vsync" });
  }

  /** The page's new canvas: the renderer is made again on it. */
  canvas(canvas: OffscreenCanvas): void {
    this.#run.canvas = canvas;
    this.#run.glue!.og_web_replace_canvas(this.#run.engine!.id, canvas);
  }

  /** Start or stop the clock (the shell's `play`): the next drawn frame is handed no time from before. */
  play(on: boolean): void {
    this.#run.playing = on;
    this.#run.last = 0;
    if (!on) return;
    this.#run.engine?.presentResume();
    this.schedule();
  }

  /** Requests are answered between frames, whether the clock plays or not. */
  async requests(): Promise<void> {
    const run = this.#run;
    while (run.probes.rings && !run.crashed) {
      await waitForFrames(run.probes.rings.requests, 1000);
      if (!run.engine) continue;
      try {
        run.pumpInput(performance.now());
        run.probes.drain();
      } catch (e) {
        run.crash(e instanceof Error ? e.message : String(e));
      }
      // Yield to the event loop: frames, fetches and messages run between requests.
      await new Promise((r) => setTimeout(r, 0));
    }
  }
}
