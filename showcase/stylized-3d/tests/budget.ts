import type { PlaytestBudget } from "@origingame/engine/playtest";

export const CEILINGS = {
  prepass: { p95: 8 },
  main: { p95: 18 },
  overlay: { p95: 4 },
  "gi-probes": { p95: 6 },
} as const;

export type Pass = keyof typeof CEILINGS;

export function budget(...passes: readonly Pass[]): PlaytestBudget {
  return { gpuPasses: Object.fromEntries(passes.map((pass) => [pass, CEILINGS[pass]])) };
}
