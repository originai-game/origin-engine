// The GPU passes' p95 ceilings in milliseconds, one table for every test,
// and a picker: each test names the passes it draws, so no ceiling stands on
// a pass a run never times.
export const CEILINGS = { "lights-2d": 1, main: 2.5, metaballs: 1, overlay: 2, wind: 2 } as const;

export type Pass = keyof typeof CEILINGS;

/** A runPlaytest budget holding the ceilings of these passes. */
export function budget(...passes: Pass[]): { gpuPasses: Record<string, { p95: number }> } {
  return { gpuPasses: Object.fromEntries(passes.map((pass) => [pass, { p95: CEILINGS[pass] }])) };
}
