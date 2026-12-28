import { ref } from "@origingame/engine/author";
import type { Dressing } from "./dressing.ts";
import { LOTS, SIZE, edges, fields, noise, streamX, wild } from "./land.ts";

// The woods on the valley's slopes, grown for ninety years: pines and evergreen
// oaks with amber ones among them, their young in the gaps, their dead standing
// and lying, bushes and ferns below. Bamboo stands behind the houses.
const tree = (asset: string, radius: number) => ({
  target: { kind: "model", asset: ref(asset) }, role: "collide",
  collider: { shape: "cylinder", radius, height: 6, offset: [0, 3, 0] },
} as const);
const plant = (asset: string) => ({ target: { kind: "model", asset: ref(asset) } } as const);

// What people keep clear: the village's shelf, the fields and the meadows between, from the far end of the valley to the near.
const { east, west } = edges(), kept = [...east, ...west.reverse()];
const clear = [{ kind: "polygon", points: kept }, { kind: "mask", field: "road", within: 2.5 }] as const;
const ground = [{ field: "slope", min: 0, max: 47, fade: 7 }, { field: "water", min: 3, max: 10000, fade: 3 }] as const;

// Clumps of bamboo behind and between the houses, and along the wood's edge.
const groves = [{ x: 78, y: 40, r: 13 }, { x: 80, y: 8, r: 11 }, { x: 74, y: -34, r: 13 }, { x: 52, y: -66, r: 14 }, { x: 57, y: 57, r: 10 }];
let seed = 7; const random = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
const canes: number[] = [], sizes: number[] = [];
for (const g of groves) for (let i = 0; i < g.r * g.r * 1.3; i++) {
  const a = random() * Math.PI * 2, d = Math.sqrt(random()) * g.r, x = g.x + Math.cos(a) * d, z = g.y + Math.sin(a) * d;
  if (LOTS.some((l) => Math.hypot(l.x - x, l.z - z) < 11)) continue;
  canes.push(x, 0, z); const k = 0.7 + random() * 0.45; sizes.push(k, k, k);
}

// The wood coming back over the open slopes below its edge: bushes in drifts, and
// young trees among them, thicker the nearer the wood.
const pioneers = [5, 1, 4, 3].map((kind) => ({ kind, at: [] as number[], size: [] as number[] }));
for (let i = 0; i < 9000; i++) {
  const x = (random() - 0.5) * SIZE * 0.8, z = (random() - 0.5) * SIZE * 0.96, d = x - streamX(z), w = wild(x, z), pick = random(), grown = random();
  if (w > 0.4 || fields(x, z) > 0 || Math.abs(d) < 12 || Math.abs(d - 15) < 7 || (d > 0 && w < 0.1) || LOTS.some((l) => Math.hypot(l.x - x, l.z - z) < 16)) continue;
  const drift = noise(x / 17 + 4, z / 17) + 0.35 * noise(x / 6, z / 6 + 2);
  if (drift < 0.42 - 1.3 * w) continue;
  const p = pioneers[pick < 0.74 ? 0 : pick < 0.86 ? 1 : pick < 0.95 ? 2 : 3]!, k = p.kind === 5 ? 0.45 + 0.75 * grown * grown : 0.3 + 0.4 * grown;
  p.at.push(x, 0, z); p.size.push(k, k, k);
}

export const woods: Dressing = {
  kinds: [
    tree("base/models/pine", 0.25), tree("base/models/pine-young", 0.2), tree("base/models/pine-dead", 0.22),
    tree("base/models/broadleaf", 0.3), tree("base/models/amber", 0.25),
    plant("base/models/shrub"), plant("base/models/fern"), tree("base/models/bamboo", 0.08),
  ],
  points: [{ kind: 7, positions: canes, scales: sizes }, ...pioneers.map((p) => ({ kind: p.kind, positions: p.at, scales: p.size }))],
  stands: [{
    seed: 5, years: 90, step: 4,
    species: [
      { forms: [{ from: 0, kind: 1, size: 0.35 }, { from: 0.45, kind: 0 }], snag: 2, crown: 3.4, height: 14, growth: 18, life: 140, shade: 0.4, seeds: 0.8, arrival: 0.35, spread: 14, habitat: [...ground], exclude: [...clear] },
      { forms: [{ from: 0, kind: 3 }], crown: 3.8, height: 12, growth: 16, life: 160, shade: 0.55, seeds: 0.6, arrival: 0.4, spread: 12, habitat: [...ground], exclude: [...clear] },
      { forms: [{ from: 0, kind: 4 }], crown: 3.2, height: 11, growth: 11, life: 80, shade: 0.2, seeds: 0.4, arrival: 0.5, spread: 16, habitat: [...ground], exclude: [...clear] },
      { forms: [{ from: 0, kind: 5 }], crown: 1, height: 1.5, growth: 4, life: 25, shade: 0.6, seeds: 1, spread: 5, habitat: [...ground], exclude: [...clear] },
    ],
  }],
};
