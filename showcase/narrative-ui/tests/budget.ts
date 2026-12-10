// The GPU passes' ceilings the study's rendered playtests are held to (PlaytestDesc.budget).

/** One ceiling per pass, at about 2.5 times the highest p95 measured on an idle L4 (ms). */
const CEILINGS = {
  main: { p95: 8 },
  overlay: { p95: 3 },
  "gi-probes": { p95: 15 },
  prepass: { p95: 2 },
};

export type Pass = keyof typeof CEILINGS;

/** The budget for a playtest that draws these passes. */
export function budget(...passes: Pass[]) {
  return { gpuPasses: Object.fromEntries(passes.map((p) => [p, CEILINGS[p]])) };
}
