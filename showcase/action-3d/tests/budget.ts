// The keep's GPU ceilings, one table for every playtest, and the picker each
// test names the passes it draws with.

/** p95 ceilings per GPU pass, calibrated on an idle L4 (ms). */
export const CEILINGS = { surfaces: 2.5, prepass: 12, main: 65, overlay: 6, "gi-probes": 25 } as const;

export type Pass = keyof typeof CEILINGS;

/** A playtest budget holding the named passes to their ceilings. */
export function budget(...passes: Pass[]): { gpuPasses: Record<string, { p95: number }> } {
  return { gpuPasses: Object.fromEntries(passes.map((p) => [p, { p95: CEILINGS[p] }])) };
}
