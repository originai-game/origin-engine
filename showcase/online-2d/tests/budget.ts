// The farm's GPU ceilings, one table for every rendered playtest: each pass's p95,
// about 2.5 times what an idle machine measures. A test names the passes it draws.
const CEILINGS = { "lights-2d": { p95: 5.5 } } as const;

export type Pass = keyof typeof CEILINGS;

/** The ceilings of the passes a test draws, as PlaytestDesc.budget. */
export const budget = (...passes: Pass[]) => ({ gpuPasses: Object.fromEntries(passes.map((p) => [p, CEILINGS[p]])) });
