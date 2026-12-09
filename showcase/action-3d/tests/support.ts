// What the playtests share: the opening that skips the intro, key taps, a
// script put in time order, and what `dump_drawn` says the camera drew.

/** The playing screen with the intro skipped: the duel is the knight's from tick 23. */
export const OPEN = ["0.05:show:playing", "0.30:key_down:Enter", "0.38:key_up:Enter"];

/** A key pressed at `at` seconds and let go `hold` later. */
export function tap(at: number, key: string, hold = 0.03): string[] {
  return [`${at.toFixed(2)}:key_down:${key}`, `${(at + hold).toFixed(2)}:key_up:${key}`];
}

/** Steps in time order, those at one time as written. */
export function script(steps: readonly string[]): string {
  return steps
    .map((step, i) => ({ step, i, at: Number(step.split(":")[0]) }))
    .sort((a, b) => a.at - b.at || a.i - b.i)
    .map((s) => s.step)
    .join(";");
}

/** A `dump_drawn` output: each entity with something to draw and why it is or is not drawn. */
export interface DrawnDump {
  entities: { name?: string; reason: string }[];
}

/** The names of the entities a `dump_drawn` says the main camera drew. */
export function drawn(dump: DrawnDump): string[] {
  return dump.entities.filter((e) => e.reason === "drawn" || e.reason === "hlod").map((e) => e.name ?? "");
}
