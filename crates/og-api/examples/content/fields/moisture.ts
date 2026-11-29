import { file, procgen } from "@origingame/engine/author";

// A 32 × 32 noise field (a moisture or density mask other content reads),
// sampled 4 m apart from seeded fractal noise.
const grid = procgen.noiseGrid({ seed: 4, width: 32, height: 32, step: 4, noise: { kind: "simplex", octaves: 4, frequency: 0.02 } });
if (!grid.ok) throw new Error(grid.reason);

export default file.field({ dimensions: [32, 32, 1], channels: 1, values: Array.from(grid.value) });
