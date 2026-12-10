// The GPU passes' ceilings the game's rendered playtests are held to
// (PlaytestDesc.budget): one table, and a picker each test names the passes it draws with.

/** Ceilings at about 2.5x the passes' p95 on an idle L4 (ms). */
const CEILINGS = {
  prepass: { p95: 2 },
  main: { p95: 4 },
  overlay: { p95: 1 },
  "gi-probes": { p95: 15 },
  "reflection-probes": { p95: 5 },
};

export type Pass = keyof typeof CEILINGS;

/** The budget of a run that draws `passes`: a ceiling on a pass it never times would be unchecked. */
export function budget(...passes: Pass[]): { gpuPasses: Partial<typeof CEILINGS> } {
  return { gpuPasses: Object.fromEntries(passes.map((p) => [p, CEILINGS[p]])) };
}
