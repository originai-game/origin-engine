// The GPU passes' p95 ceilings for the island's playtests, in ms, and a picker: each test names only the passes it
// draws (a ceiling on a pass a run never times is unchecked).
import type { PlaytestBudget } from "@origingame/engine/playtest";

export const CEILINGS = {
  "live-sky": { p95: 18 },
  "water fields": { p95: 0.6 },
  main: { p95: 2 },
  overlay: { p95: 4 },
  "cascade.1": { p95: 1 },
  "far-shadow": { p95: 1.2 },
} as const;

export type Pass = keyof typeof CEILINGS;

/** The island's passes most of its views draw. */
export const ISLAND_PASSES: readonly Pass[] = ["live-sky", "water fields", "main", "overlay", "cascade.1", "far-shadow"];

/** A test's budget: the ceilings of the passes it draws. */
export function budget(passes: readonly Pass[]): PlaytestBudget {
  return { gpuPasses: Object.fromEntries(passes.map((pass) => [pass, CEILINGS[pass]])) };
}
