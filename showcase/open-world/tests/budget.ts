// The GPU passes' p95 ceilings for the island's playtests, in ms, and a picker: each test names only the passes it
// draws (a ceiling on a pass a run never times is unchecked).
import type { PlaytestBudget } from "@origingame/engine/playtest";

export const CEILINGS = {
  "live-sky": { p95: 8 },
  "water fields": { p95: 5 },
  main: { p95: 40 },
  overlay: { p95: 2.5 },
  "cascade.1": { p95: 12 },
  "far-shadow": { p95: 0.5 },
} as const;

export type Pass = keyof typeof CEILINGS;

/** The island's passes most of its views draw. */
export const ISLAND_PASSES: readonly Pass[] = ["live-sky", "water fields", "main", "overlay", "cascade.1", "far-shadow"];

/** A test's budget: the ceilings of the passes it draws. */
export function budget(passes: readonly Pass[]): PlaytestBudget {
  return { gpuPasses: Object.fromEntries(passes.map((pass) => [pass, CEILINGS[pass]])) };
}
