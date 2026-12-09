// The keep's GPU ceilings, one table for every playtest, and the picker each
// test names the passes it draws with.

/** p95 ceilings per GPU pass, at about 2.5x the passes' measured p95 (ms). */
export const CEILINGS = { surfaces: 0.25, prepass: 0.5, main: 1.2, overlay: 3.5, "gi-probes": 7 } as const;

export type Pass = keyof typeof CEILINGS;

/** A playtest budget holding the named passes to their ceilings. */
export function budget(...passes: Pass[]): { gpuPasses: Record<string, { p95: number }> } {
  return { gpuPasses: Object.fromEntries(passes.map((p) => [p, { p95: CEILINGS[p] }])) };
}
