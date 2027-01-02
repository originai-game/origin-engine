// Behind the play gate (worker.ts): the first frame, drawn again until it
// draws the whole scene, under the game's loading screen, which moves on with
// every display frame until the press; and the pipelines warmed meanwhile.

import { onBar } from "../boot.ts";
import { GATE_COMPILING, compiling, pipelineStats, warmBusy, warmPaced } from "./device.ts";
import type { WorkerScope } from "./messages.ts";
import type { Run } from "./run.ts";

declare const self: WorkerScope;

export class Gate {
  readonly #run: Run;
  /** While the first frame waits for the platform's first answers (settle.ts): a resize then draws nothing yet. */
  settling = false;
  /** Frames behind the gate: how many before the whole scene was drawn, since when, and the next one. */
  #waiting = { frames: 0, since: 0, again: 0 as ReturnType<typeof setTimeout> | 0, display: 0 };
  /** The page was told that the canvas shows the loading screen. */
  #shown = false;

  constructor(run: Run) {
    this.#run = run;
  }

  /** Fork s60: the pipelines' counts once the warm-up ends or play stops it. */
  #reportPipelines(): void {
    self.postMessage({ type: "pipelines", stats: pipelineStats(this.#run.glue) });
  }

  /**
   * Behind the gate, in idle time: the renderer makes the pipelines the first frame did not
   * draw with, one a task (og-render deferred.rs), until
   * none is left or play begins (a pipeline still unmade is made by the frame that first draws with it).
   */
  #warmBehindGate(): void {
    const run = this.#run;
    const warm = run.glue?.og_web_warm;
    if (!warm || !run.rendering) return;
    const began = performance.now();
    let made = 0;
    // First, what the first played frame would do for the first time (its UI documents built,
    // the height fields' chunk shapes, their code compiled): one task, before the pipelines.
    const tick = () => {
      if (run.crashed || !run.engine) return;
      if (run.playing || run.driven) return step();
      const t0 = performance.now();
      try {
        run.glue?.og_web_warm_tick?.(run.engine.id);
      } catch (e) {
        run.crash(e instanceof Error ? e.message : String(e));
        return;
      }
      console.info(`renderer: the first played tick's work made behind the gate in ${Math.round(performance.now() - t0)} ms`);
      setTimeout(step, 0);
    };
    const step = () => {
      if (run.crashed || !run.engine) return;
      // Play stopped the warm-up: its counts so far, over the first frame's.
      if (run.playing || run.driven) return this.#reportPipelines();
      // with the pipelines asynchronous a warm call returns at once; at most GATE_COMPILING
      // compile at a time, so the ones a frame needs are not queued behind every pass's.
      if (compiling(run.glue) >= GATE_COMPILING || warmBusy()) {
        setTimeout(step, 50);
        return;
      }
      let more: boolean;
      try {
        more = warmPaced(() => warm(run.engine!.id));
      } catch (e) {
        run.crash(e instanceof Error ? e.message : String(e));
        return;
      }
      if (more) {
        made++;
        setTimeout(step, 0);
      } else {
        if (made > 0) console.info(`renderer: ${made} pipelines made behind the gate in ${Math.round(performance.now() - began)} ms`);
        this.#reportPipelines();
      }
    };
    setTimeout(tick, 0);
  }

  /** A stage the game reported (og.loading.stage), or the loading screen came off (`revealed`): told to the page. */
  report(what: string, fraction: number, label: string): void {
    self.postMessage({ type: "og-stage", what, fraction, label });
  }

  /** Nothing a frame waits for: no pipeline, no texture or font face. */
  idle(): boolean {
    return pipelineStats(this.#run.glue).framePending === 0 && !this.#run.assetsWaiting();
  }

  /**
   * The files the engine asked for are in. The first screen already drawn
   * is drawn again: the default UI's icons and input glyphs come after the
   * boot, and no tick paints them until play begins.
   */
  landed(): void {
    const run = this.#run;
    if (!run.firstFrame || run.playing || run.driven || run.crashed) return;
    this.present();
    // The pictures among them, uploaded over the next frames.
    if (run.uploadsPending() > 0) setTimeout(() => this.landed(), 50);
  }

  /** Tells the page how much of what the opening scene waits for is ready (its bar never goes back). What compiles behind the game is not counted. */
  #count(): void {
    const run = this.#run;
    if (run.whole) return;
    const opening = run.engine!.opening();
    if (!opening.ok) return run.crash(opening.reason);
    const o = opening.value;
    run.whole = o.whole;
    const all = o.made + o.left;
    const fraction = all ? o.made / all : 0;
    self.postMessage({ type: "progress", value: onBar("present", fraction), fraction, stage: "present", count: [o.made, all] });
  }

  /** The next frame behind the gate: the display's while the loading screen is up, else as the scene comes in. */
  #again(loading: boolean): void {
    const waiting = this.#waiting;
    if (waiting.again) return;
    // Another frame of the scene would only compete with the compiler.
    const compiles = () => !loading && pipelineStats(this.#run.glue).framePending > 0 && this.#run.uploadsPending() === 0;
    const next = () => {
      if (!waiting.again) return;
      // (Whichever came second would draw a frame more, for every one after.)
      clearTimeout(waiting.again);
      self.cancelAnimationFrame?.(waiting.display);
      waiting.again = 0;
      if (compiles() && !this.#run.firstFrame && !this.#run.crashed) this.#again(false);
      else this.present();
    };
    // A hidden page's display sends no frames.
    const shown = loading && !!self.requestAnimationFrame;
    waiting.again = setTimeout(next, shown ? 100 : compiles() ? 50 : 16);
    if (shown) waiting.display = self.requestAnimationFrame!(next);
  }

  /** One rendered frame that takes no time: the scene behind the play gate, and the loading screen over it. */
  present(): void {
    const run = this.#run;
    const engine = run.engine;
    if (!engine || run.crashed || run.playing || this.settling) return;
    const waiting = this.#waiting;
    try {
      // A slow GPU still draws the frames before, or what a tool captures, which the screen moving on would hold up.
      if (run.presentBusy() || (run.firstFrame && run.probes.waiting > 0)) return this.#again(true);
      const trace = run.trace.active;
      const start = trace?.now();
      const answered = run.driven ? run.withFrameKind("prepare", () => engine.frame(0)) : engine.frame(0);
      trace?.frame("gate", start!, answered);
      if (!answered.ok) return run.crash(answered.reason ?? "the engine refused a frame");
      if (!this.#shown && run.glue!.og_web_cover_shown()) {
        this.#shown = true;
        self.postMessage({ type: "cover" });
      }
      const awaitingFirst = !run.firstFrame;
      if (awaitingFirst) {
        waiting.since ||= performance.now();
        waiting.frames++;
        this.#count();
        if (run.crashed) return;
      }
      run.relay(answered);
      if (awaitingFirst && run.firstFrame) {
        console.info(`renderer: the first frame waited ${Math.round(performance.now() - waiting.since)} ms (${waiting.frames} frames behind the gate)`);
        this.#warmBehindGate();
      }
      if (answered.loading || (!run.firstFrame && answered.rendered !== false)) this.#again(answered.loading === true);
      run.flushLog();
    } catch (e) {
      run.crash(e instanceof Error ? e.message : String(e));
    }
  }
}
