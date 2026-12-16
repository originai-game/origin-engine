// The display as the shell (shell.ts) reads it on the page's own display
// frames (requestAnimationFrame on the main thread, which runs no engine
// work, so its beat stays the display's while the engine Worker is
// overloaded): the display's refresh, told to the engine Worker (`refresh`,
// og_present_refresh: the interval automatic quality budgets a frame
// against), and the display frame a Worker without a requestAnimationFrame
// of its own asks for (its `vsync`, answered with the frame's time).
//
// The refresh is a low quantile of the last REFRESH_WINDOW frame intervals:
// a frame the page drops makes its interval a multiple of the display's,
// never shorter, so up to (1 - REFRESH_QUANTILE) of them dropped leave it
// standing. It is snapped to a common display rate near it and told only
// when it moves by more than REFRESH_CHANGE. A hidden page is not measured
// (its frames stop or are throttled); the measurement starts over when it
// shows again and when the window moves to another display (its screen or
// device pixel ratio changes).

import { watchPixelRatio } from "./viewport.ts";

/** Frame intervals the refresh is read from: one to two seconds of frames. */
export const REFRESH_WINDOW = 120;
/** Intervals measured before the refresh is told. */
const ENOUGH = 30;
/** The quantile of the intervals that is the display's. */
const REFRESH_QUANTILE = 0.2;
/** An interval this long is not the display's (a stall, a throttled page). */
const LONGEST_MS = 1000 / 20;
/** Display rates a measured refresh within SNAP of is taken for, Hz. */
const RATES = [24, 25, 30, 48, 50, 60, 72, 75, 85, 90, 100, 120, 144, 160, 165, 170, 175, 180, 200, 240, 280, 300, 360, 480, 500];
const SNAP = 0.03;
/** How far the refresh moves, relative, before the engine is told again. */
export const REFRESH_CHANGE = 0.03;
/** How many new intervals between readings of the window. */
const READ_EVERY = 15;

/**
 * The display's refresh, Hz, that frame intervals `ms` show: their
 * REFRESH_QUANTILE quantile's rate, snapped to the common display rate
 * within SNAP of it, else rounded to a tenth. 0 for fewer than ENOUGH.
 */
export function refreshOf(ms: readonly number[]): number {
  if (ms.length < ENOUGH) return 0;
  const sorted = [...ms].sort((a, b) => a - b);
  const low = sorted[Math.floor((sorted.length - 1) * REFRESH_QUANTILE)]!;
  if (!(low > 0)) return 0;
  const hz = 1000 / low;
  const near = RATES.find((r) => Math.abs(hz - r) <= r * SNAP);
  return near ?? Math.round(hz * 10) / 10;
}

export class DisplayClock {
  /** A message to the engine Worker. */
  readonly #post: (message: Record<string, unknown>) => void;
  /** Whether the clock ticks with the display (the shell's `play`). */
  readonly #playing: () => boolean;
  /** The last REFRESH_WINDOW intervals, ms, oldest overwritten first. */
  readonly #intervals: number[] = [];
  #next = 0;
  #fresh = 0;
  /** The last display frame's time (0: none since the measurement started over). */
  #last = 0;
  /** The refresh the engine was last told, Hz (0: none yet). */
  #told = 0;
  /** The Worker asked for the next display frame (`vsync`). */
  #wanted = false;
  /** The requested animation frame, 0 for none. */
  #frame = 0;
  #stopped = false;

  /** `post` reaches the engine Worker; the display is followed while `playing` or the Worker wants a frame. Its listeners' removers go to `listeners`. */
  constructor(post: (message: Record<string, unknown>) => void, playing: () => boolean, listeners: Array<() => void>) {
    this.#post = post;
    this.#playing = playing;
    const doc = globalThis.document;
    if (doc?.addEventListener) {
      const visibility = () => {
        if (doc.visibilityState === "hidden") this.#pause();
        else this.#restart();
      };
      doc.addEventListener("visibilitychange", visibility);
      listeners.push(() => doc.removeEventListener("visibilitychange", visibility));
    }
    // Another display: its screen's attributes change (where the browser reports it), and so may the DPR.
    const screen = globalThis.screen as (Screen & Partial<EventTarget>) | undefined;
    if (screen?.addEventListener) {
      const moved = () => this.#restart();
      screen.addEventListener("change", moved);
      listeners.push(() => screen.removeEventListener?.("change", moved));
    }
    listeners.push(watchPixelRatio(() => this.#restart()));
    listeners.push(() => this.stop());
    this.wake();
  }

  /** The Worker wants the next display frame: its time is posted on that frame (`vsync`). */
  want(): void {
    this.#wanted = true;
    this.wake();
  }

  readonly #onDisplay = (t: number) => this.#display(t);

  /** Follow the display while the page shows and the clock plays or the Worker wants a frame. */
  wake(): void {
    if (this.#frame || this.#stopped || typeof requestAnimationFrame !== "function") return;
    if (globalThis.document?.visibilityState === "hidden") return;
    if (!this.#playing() && !this.#wanted) return;
    this.#frame = requestAnimationFrame(this.#onDisplay);
  }

  /** No more frames (the shell was disposed). */
  stop(): void {
    this.#stopped = true;
    this.#pause();
  }

  #display(t: number): void {
    this.#frame = 0;
    if (globalThis.document?.visibilityState === "hidden") return this.#pause();
    if (this.#last > 0) this.#measure(t - this.#last);
    this.#last = t;
    if (this.#wanted) {
      this.#wanted = false;
      // On the shared timeline: the Worker's performance.now() has its own origin.
      this.#post({ type: "vsync", time: performance.timeOrigin + t });
    }
    if (this.#playing()) this.wake();
    // The display is followed no further: the gap until it is again is not an interval.
    else this.#last = 0;
  }

  #measure(d: number): void {
    if (!(d > 0 && d < LONGEST_MS)) return;
    this.#intervals[this.#next] = d;
    this.#next = (this.#next + 1) % REFRESH_WINDOW;
    if (++this.#fresh < READ_EVERY) return;
    this.#fresh = 0;
    const hz = refreshOf(this.#intervals);
    if (hz > 0 && (this.#told === 0 || Math.abs(hz - this.#told) > this.#told * REFRESH_CHANGE)) {
      this.#told = hz;
      this.#post({ type: "refresh", hz });
    }
  }

  /** The measurement starts over (the page shows again, another display); the last told refresh stands until it is read again. */
  #restart(): void {
    this.#intervals.length = 0;
    this.#next = 0;
    this.#fresh = 0;
    this.#last = 0;
    this.wake();
  }

  #pause(): void {
    if (this.#frame) cancelAnimationFrame(this.#frame);
    this.#frame = 0;
    this.#last = 0;
  }
}
