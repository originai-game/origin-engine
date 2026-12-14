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
import { pipelineStats } from "./device.ts";
import type { Gate } from "./gate.ts";
import type { WorkerScope } from "./messages.ts";
import { pumpRoom } from "./platform.ts";
import { pumpShared } from "./shared.ts";
import { post, type Run } from "./run.ts";

declare const self: WorkerScope;

/** How often, at most, a playing Worker tells the shell it is alive (`beat`), ms. */
export const BEAT_MS = 1000;

export class FrameLoop {
  readonly #run: Run;
  readonly #gate: Gate;
  #scheduled: ((t: number) => void) | null = null;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #lastBeat = 0;
  /** The page answers this Worker's `vsync` asks (it has no requestAnimationFrame): its display frames pace the loop. */
  #pageFrames = false;

  constructor(run: Run, gate: Gate) {
    this.#run = run;
    this.#gate = gate;
  }

  #frame(now: number): void {
    const run = this.#run;
    this.#scheduled = null;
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
          if (!run.firstFrame && answered.rendered !== false && this.#gate.frameReady()) {
            run.firstFrame = true;
            post(run.boot.firstFrame(pipelineStats(run.glue)));
          }
          run.audio?.pump();
        }
      }
      if (!isFrameHeaderActive() || (pendingBits() & PENDING_LOG) !== 0) run.flushLog();
    } catch (e) {
      run.crash(e instanceof Error ? (e.stack ?? e.message) : String(e));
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
    const display = !!self.requestAnimationFrame || this.#pageFrames;
    if (!this.#scheduled) {
      const run = (t: number) => {
        if (this.#scheduled !== run) return;
        this.#frame(t);
      };
      this.#scheduled = run;
      if (self.requestAnimationFrame) self.requestAnimationFrame(run);
      else self.postMessage({ type: "vsync" });
    }
    // Also arm an already scheduled display callback: a capture may arrive
    // after it was requested, and a hidden/loaded canvas need not deliver it.
    if (this.#timer === undefined && (!this.#run.playing || this.#run.probes.waiting > 0 || !display)) {
      this.#timer = setTimeout(() => this.#scheduled?.(performance.now()), display ? 100 : 16);
    }
  }

  /**
   * The page's display frame this Worker asked for, at `now` on this
   * Worker's clock; never before the last frame, which a timer may have
   * run while the ask crossed.
   */
  vsync(now: number): void {
    this.#pageFrames = true;
    this.#scheduled?.(Math.max(now, this.#run.last));
  }

  /** Start or stop the clock (the shell's `play`): the next drawn frame is handed no time from before. */
  play(on: boolean): void {
    this.#run.playing = on;
    this.#run.last = 0;
    this.#run.engine?.presentResume();
    if (on) this.schedule();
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
