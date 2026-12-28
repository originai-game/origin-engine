// The lie of the land, shared by the valley's terrain, the mountains round it and the game.
// Places are in metres: x across the valley, z down it (the river runs to +z).
import { procgen } from "@origingame/engine/author";
import { VALLEY, riverX } from "./river.ts";

const smooth = (t: number) => { const c = Math.min(1, Math.max(0, t)); return c * c * (3 - 2 * c); };

/** The valley floor's height along it, steeper towards its head. */
const floorY = (z: number) => {
  const up = Math.max(0, -60 - z), near = Math.min(up, 324);
  return 20 - Math.min(z, 900) * 0.013 + (near / 300) ** 2 * 26 + (up - near) * 0.09;
};

/** The ground's heights over `size` metres in `n` samples a side, before water, frost and scree have worked on it. */
export function relief(size: number, n: number): Float32Array {
  const step = size / (n - 1);
  const grid = (kind: "simplex" | "ridged", metres: number, octaves: number, seed: number, gain = 0.5) => {
    const made = procgen.noiseGrid({ width: n, height: n, x: -size / 2, y: -size / 2, step, noise: { seed, kind, octaves, gain, frequency: 1 / metres } });
    if (!made.ok) throw new Error(made.reason);
    return made.value;
  };
  const wide = size > VALLEY;
  const broad = grid("simplex", 520, 3, 11), crest = grid("ridged", 560, 4, 23, 0.36), rough = grid("simplex", 90, wide ? 1 : 4, 31, 0.42);
  const bank = grid("simplex", 38, 3, 61), tuft = grid("simplex", 11, 2, 67);
  const peaks = wide ? grid("ridged", 2600, 5, 47, 0.36) : null;
  const out = new Float32Array(n * n);
  for (let j = 0; j < n; j++) {
    const z = j * step - size / 2, river = riverX(z), slope = (riverX(z + 1) - riverX(z - 1)) / 2, base = floorY(z);
    const calm = 0.35 + 0.65 * smooth((760 - Math.abs(z)) / 300);
    // Up and down the country the valley turns away, so that no view runs out along it.
    const past = (Math.max(0, Math.abs(z) - 300) / 900) ** 2, turn = (z < 0 ? -1 : 0.8) * 900 * past / (1 + past);
    // Spurs reach in from either side by turns, so the floor widens and closes.
    const left = Math.sin(z / 78 + 0.4) * 17 + Math.sin(z / 31 + 1) * 5, right = Math.sin(z / 78 + 3.3) * 17 + Math.sin(z / 27 + 4) * 5;
    for (let i = 0; i < n; i++) {
      const k = j * n + i, x = i * step - size / 2, ax = x < 0 ? -x : x;
      // The hills follow the river's bends near it and the valley's line far from it.
      const bend = smooth((300 - ax) / 190) * calm, side = x - turn - river * bend, s = slope * bend;
      const d = Math.abs(side) / Math.sqrt(1 + s * s);
      const up = Math.max(0, d + rough[k]! * 9 - Math.max(15, 38 + (side < 0 ? left : right) * bend));
      let y = base + (smooth(up / 52) * 0.23 + smooth((up - 10) / 250) * 0.77) * (106 + broad[k]! * 40);
      y += smooth((up - 25) / 190) * crest[k]! * 34 + rough[k]! * (0.5 + (wide ? 3 : 5) * smooth(up / 80));
      // Old river benches on the floor, and the line the water keeps to.
      if (d < 90) {
        const bench = d + bank[k]! * 8;
        y += smooth((bench - 11) / 6) * 0.7 + smooth((bench - 25) / 6) * 0.95 + tuft[k]! * 0.16 - 1.15 * Math.exp(-d * d / 56);
      } else y += 1.65;
      // Past the valley the mountains stand up, highest at its head.
      const far = Math.max(ax, Math.abs(z) * 0.9) - 400;
      if (peaks && far > 0) {
        y += smooth((d - 50 - far * 0.07) / 620) * smooth(far / 1700) * (270 + 240 * peaks[k]! + (z < 0 ? 300 * smooth(-z / 2600) : 0));
      }
      out[k] = y;
    }
  }
  return out;
}
