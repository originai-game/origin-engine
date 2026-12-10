import type { PlaytestBudget } from "@origingame/engine/playtest";

export const CEILINGS = {
  prepass: { p95: 3 },
  main: { p95: 6 },
  overlay: { p95: 2 },
  "gi-probes": { p95: 3 },
} as const;

export type Pass = keyof typeof CEILINGS;

export function budget(...passes: readonly Pass[]): PlaytestBudget {
  return { gpuPasses: Object.fromEntries(passes.map((pass) => [pass, CEILINGS[pass]])) };
}
