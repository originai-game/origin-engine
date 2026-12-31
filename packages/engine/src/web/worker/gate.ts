// Behind the play gate (worker.ts): the first frame, drawn again until it
// draws the whole scene; the pipelines warmed meanwhile; and the page's own
// loading screen, which covers the canvas until the game calls its loading
// done.

import { onBar } from "../boot.ts";
import { GATE_COMPILING, WARM_COMPILING, compiling, pipelineStats, warmBusy, warmPaced } from "./device.ts";
import type { WorkerScope } from "./messages.ts";
import type { Run } from "./run.ts";

declare const self: WorkerScope;

export class Gate {
  readonly #run: Run;
  /** The pipelines warmed while the canvas is covered ({@link Run.covered}), and whether any is left. */
  #coveredWarm = 0;
  #coveredWarmLeft = true;
  /** While the first frame waits for the platform's first answers (settle.ts): a resize then draws nothing yet. */
  settling = false;
  /** The first frame drawn again behind the gate until it draws the whole scene: how often, since when. */
  #waiting = { frames: 0, since: 0, uploads: Infinity, again: 0 as ReturnType<typeof setTimeout> | 0 };

  constructor(run: Run) {
    this.#run = run;
  }

  /** Fork s60: the pipelines' counts once the warm-up ends or play stops it. */
  #reportPipelines(): void {
    self.postMessage({ type: "pipelines", stats: pipelineStats(this.#run.glue) });
  }

  /**
 * a covered frame sets no pass, so the pipelines a pass makes when it first sets one
   * (og-render warm) are made here, one a played frame, at most WARM_COMPILING compiling (s75).
   */
  warmCovered(): void {
    const glue = this.#run.glue;
    const warm = glue?.og_web_warm;
    if (this.#run.covered && this.#coveredWarmLeft && !warmBusy() && warm && compiling(glue) < WARM_COMPILING) {
      const engine = this.#run.engine;
      this.#coveredWarmLeft = warmPaced(() => warm(engine!.id));
      if (this.#coveredWarmLeft) this.#coveredWarm++;
      else this.#reportPipelines();
    }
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

  // og.loading (fork s61): the game's stages reach the page as `og-stage`, and its done (stage
  // `done`) uncovers a canvas the page's loading screen covers (`cover`: project.ts `loading page`).
  // The worker globals ogBootStage(id, fraction) and ogBootIdle() are the same calls under their
  // first names.
  pageStages(cover: boolean): void {
    const g = globalThis as { ogBootStage?: (id: string, fraction?: number) => void; ogBootIdle?: () => boolean };
 // the page's loading screen hides the canvas until the game calls its loading done, so the
    // frames until then prepare without drawing (and make the pipelines a pass would make, warm above).
    if (cover) {
      this.#run.covered = true;
      this.#run.glue?.og_web_covered?.(true);
    }
    g.ogBootStage = (id, fraction = 0) => this.report(id, fraction, "");
    g.ogBootIdle = () => this.idle();
  }

  /** A loading stage the game reported (og.loading.stage), or its done: told to the page. */
  report(id: string, fraction: number, label: string): void {
    if (id === "done" && this.#run.covered) {
      this.#run.covered = false;
      this.#run.glue?.og_web_covered?.(false);
      console.info(`renderer: the page uncovered the canvas at ${Math.round(performance.now())} ms (${this.#coveredWarm} pipelines warmed meanwhile)`);
    }
    self.postMessage({ type: "og-stage", id, fraction, label });
  }

  /** The page's part of og.loading.idle, whose engine counts the pipelines made ahead: none a frame waits for, and no textures or font faces waiting. */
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

  /** Tells the page how much of the first frame is ready: the splash's "Preparing graphics 41/96" (its bar never goes back). Of the opening scene that is everything it waits for, else the pipelines. */
  #count(): void {
    const run = this.#run;
    const { async: requested, settled } = pipelineStats(run.glue);
    const opening = run.whole ? null : run.engine!.opening();
    if (opening?.ok === false) return run.crash(opening.reason);
    const o = opening?.value ?? { made: settled, left: requested - settled };
    const all = o.made + o.left;
    const fraction = all ? o.made / all : 0;
    self.postMessage({ type: "progress", value: onBar("present", fraction), fraction, stage: "present", count: [o.made, all] });
  }

  /** One rendered frame without a tick: the first frame behind the play gate. */
  present(): void {
    const run = this.#run;
    const engine = run.engine;
    if (!engine || run.crashed || run.playing || this.settling) return;
    const waiting = this.#waiting;
    try {
      if (run.presentBusy()) {
        // A slow GPU still draws the frames before: pipelines are made meanwhile, and counted.
        if (waiting.frames && !run.firstFrame) this.#count();
        if (!waiting.again) waiting.again = setTimeout(() => {
          waiting.again = 0;
          this.present();
        }, 16);
        return;
      }
      const trace = run.trace.active;
      const start = trace?.now();
      const answered = run.driven ? run.withFrameKind("prepare", () => engine.frame(0)) : engine.frame(0);
      trace?.frame("gate", start!, answered);
      if (!answered.ok) return run.crash(answered.reason ?? "the engine refused a frame");
      const awaitingFirst = !run.firstFrame;
      // What the opening scene still waits for beside its pipelines, which only another frame brings nearer.
      let arriving = false;
      if (!run.whole) {
        const o = engine.opening();
        if (!o.ok) return run.crash(o.reason);
        run.whole = o.value.whole;
        // (One for the draws the frame skipped.)
        arriving = o.value.left > pipelineStats(run.glue).framePending + run.uploadsPending() + 1;
      }
      run.relay(answered);
      if (awaitingFirst && answered.rendered !== false) {
        // Keep draining budgeted uploads while pipelines compile. Once the queue stalls or
        // empties, poll without drawing: extra frames only compete with the compiler.
        if (!run.firstFrame) {
          const uploads = run.uploadsPending();
          const advance = uploads > 0 && uploads < waiting.uploads;
          waiting.uploads = uploads;
          if (!waiting.since) waiting.since = performance.now();
          waiting.frames++;
          const initial = pipelineStats(run.glue);
          this.#count();
          const poll = () => {
            waiting.again = 0;
            if (run.firstFrame || run.crashed || run.engine !== engine) return;
            const now = pipelineStats(run.glue);
            // A backpressured slice can resume before the last unrelated
            // pipeline settles. Retry once per observed batch of completions.
            const resume = uploads > 0 && now.settled > initial.settled;
            if (!advance && !resume && !arriving && now.framePending > 0) {
              this.#count();
              waiting.again = setTimeout(poll, 50);
            } else this.present();
          };
          if (!waiting.again) waiting.again = setTimeout(poll, !advance && initial.framePending > 0 ? 50 : 16);
          run.flushLog();
          return;
        }
        if (waiting.since) console.info(`renderer: the first frame waited ${Math.round(performance.now() - waiting.since)} ms (${waiting.frames} frames behind the gate)`);
        this.#warmBehindGate();
      }
      run.flushLog();
    } catch (e) {
      run.crash(e instanceof Error ? e.message : String(e));
    }
  }
}
