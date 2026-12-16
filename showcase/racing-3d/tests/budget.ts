// The GPU passes' ceilings the game's rendered playtests are held to
// (PlaytestDesc.budget): one table, and a picker each test names the passes it draws with.

/** Ceilings at 1280x720 for the primary vertical slice test (ms). */
const CEILINGS = {
  prepass: { p95: 6 },
  main: { p95: 8 },
  overlay: { p95: 2 },
  "gi-probes": { p95: 15 },
  "reflection-probes": { p95: 6 },
};

export type Pass = keyof typeof CEILINGS;

/** The budget of a run that draws `passes`: a ceiling on a pass it never times would be unchecked. */
export function budget(...passes: Pass[]): { gpuPasses: Partial<typeof CEILINGS> } {
  return { gpuPasses: Object.fromEntries(passes.map((p) => [p, CEILINGS[p]])) };
}
