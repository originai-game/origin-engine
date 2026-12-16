import type { PlaytestBudget } from "@origingame/engine/playtest";

export const CEILINGS = {
  prepass: { p95: 6 },
  main: { p95: 12 },
  overlay: { p95: 3 },
  "gi-probes": { p95: 8 },
} as const;

export type Pass = keyof typeof CEILINGS;

export function budget(...passes: readonly Pass[]): PlaytestBudget {
  return { gpuPasses: Object.fromEntries(passes.map((pass) => [pass, CEILINGS[pass]])) };
}
