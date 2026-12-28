import { ref } from "@origingame/engine/author";
import type { Dressing } from "./dressing.ts";
import { GARDENS, SIZE, crop, gardenPoint, streamX, wild } from "./land.ts";

// What people planted, kept and put up: the camphor at the village's gate,
// persimmons in the yards, cabbages in rows inside their fences, ricks on the
// harvested terraces; and what came up by itself along the lanes and the stream.
const solid = (asset: string, radius: number, height = 6) => ({ target: { kind: "model", asset: ref(asset) }, role: "collide", collider: { shape: "cylinder", radius, height, offset: [0, height / 2, 0] } } as const);
const plain = (asset: string, colorVariation = 0) => ({ target: { kind: "model", asset: ref(asset) }, colorVariation } as const);
let seed = 77; const random = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
const about = (a: number) => [0, Math.sin(a / 2), 0, Math.cos(a / 2)];

const cabbages = { at: [] as number[], turn: [] as number[], size: [] as number[] }, fences = { at: [] as number[], turn: [] as number[] };
for (const g of GARDENS) {
  for (let v = -g.d / 2 + 0.9; v < g.d / 2 - 0.6; v += 0.62) for (let u = -g.w / 2 + 0.9; u < g.w / 2 - 0.6; u += 0.5) {
    if (random() < 0.09 || Math.abs(v) < 0.35) continue;
    const p = gardenPoint(g, u + (random() - 0.5) * 0.1, v + (random() - 0.5) * 0.1);
    cabbages.at.push(p.x, 0, p.z); cabbages.turn.push(...about(random() * 6.28)); const k = 0.75 + random() * 0.6; cabbages.size.push(k, k, k);
  }
  const run = (n: number, at: (k: number) => [number, number], yaw: number, gate: boolean) => { for (let k = 0; k < n; k++) { if (gate && k === Math.floor(n / 2)) continue; const [u, v] = at(k), p = gardenPoint(g, u, v); fences.at.push(p.x, 0, p.z); fences.turn.push(...about(g.yaw * Math.PI / 180 + yaw)); } };
  const nx = Math.round(g.w / 2), nz = Math.round(g.d / 2);
  for (const s of [-1, 1]) { run(nx, (k) => [(k + 0.5) * 2 - nx, s * nz], 0, s === 1); run(nz, (k) => [s * nx, (k + 0.5) * 2 - nz], Math.PI / 2, false); }
}
const ricks: number[] = [];
for (let tries = 0; tries < 6000 && ricks.length < 3 * 26; tries++) {
  const x = -20 - random() * 105, z = (random() - 0.5) * SIZE * 0.36;
  if (![0, 1.3, -1.3].every((o) => crop(x + o, z) === "stubble")) continue;
  let near = false; for (let i = 0; i < ricks.length; i += 3) near ||= Math.hypot(ricks[i]! - x, ricks[i + 2]! - z) < 6;
  if (!near) ricks.push(x, 0, z);
}
// Tea in rows along the shelf's upper side, above and below the village.
const tea = { at: [] as number[], turn: [] as number[], size: [] as number[] };
for (const [from, to, near, far] of [[84, 216, 42, 78], [-150, -84, 34, 74]] as const) for (let d = near; d < far; d += 1.7) for (let z = from; z < to; z += 0.85) {
  const x = streamX(z) + d + 2.2 * Math.sin(z / 17) + (random() - 0.5) * 0.15;
  if (random() < 0.05 || Math.abs(((z + d * 0.6) % 44) - 22) < 1.1 || wild(x + 8, z) > 0.25 || wild(x, z) > 0.12) continue;
  tea.at.push(x, 0, z); tea.turn.push(...about(random() * 6.28)); const k = 0.5 + random() * 0.14; tea.size.push(k, k * 0.8, k);
}
const off = [{ kind: "mask", field: "layer5", threshold: 0.2 }, { kind: "mask", field: "layer6", threshold: 0.2 }] as const;

// Nothing takes root on the bridge.
const bridge = { kind: "polygon", points: [[-12, 0.5], [12, 0.5], [12, 7.5], [-12, 7.5]].map(([d, z]) => ({ x: streamX(4) + d!, y: z! })) } as const;

export const yards: Dressing = {
  kinds: [
    solid("base/models/camphor", 0.9), solid("base/models/persimmon", 0.15), plain("base/models/shrub"), plain("base/models/fern"), plain("base/models/reed"),
    plain("base/models/cabbage", 0.25), solid("base/models/fence", 0.15, 1), solid("base/models/rick", 0.9, 2.4), plain("base/models/tea", 0.2),
  ],
  points: [
    { kind: 0, positions: [25, 0, 70], scales: [1.45, 1.35, 1.45] },
    { kind: 1, positions: [15.5, 0, 31.5, 30, 0, -14, 7.5, 0, -24.5, 33, 0, 46, -24, 0, 36, 50, 0, 8, 24, 0, -33], scales: [1, 0.85, 1.1, 0.9, 1, 1.05, 0.95].flatMap((k) => [k, k, k]) },
    { kind: 5, positions: cabbages.at, quaternions: cabbages.turn, scales: cabbages.size },
    { kind: 6, positions: fences.at, quaternions: fences.turn },
    { kind: 8, positions: tea.at, quaternions: tea.turn, scales: tea.size },
    { kind: 7, positions: ricks, scales: ricks.filter((_, i) => i % 3 === 0).flatMap(() => { const k = 0.65 + random() * 0.35; return [k, k, k]; }) },
  ],
  layers: [
    // Fruit trees gone wild over the open shelf.
    { kind: 1, seed: 14, radius: 15, footprint: 3, density: [{ field: "road", min: 3, max: 16, fade: 1 }, { field: "slope", min: 0, max: 24, fade: 4 }, { field: "water", min: 9, max: 9999, fade: 3 }, { field: "layer0", min: 0.7, max: 1, fade: 0.2 }], clusterScale: 40, clusterThreshold: 0.72, minScale: 0.6, maxScale: 1.05, exclude: [...off] },
    { kind: 2, seed: 4, radius: 2.6, density: [{ field: "road", min: 1, max: 9, fade: 1 }, { field: "slope", min: 7, max: 50, fade: 4 }], clusterScale: 13, clusterThreshold: 0.58, minScale: 0.4, maxScale: 0.85, scaleSkew: 0.6, exclude: [bridge, ...off, { kind: "mask", field: "water", within: 0.5 }] },
    { kind: 3, seed: 5, radius: 1.1, density: [{ field: "water", min: 0.6, max: 5, fade: 1.5 }], clusterScale: 9, clusterThreshold: 0.55, minScale: 0.35, maxScale: 0.75, align: 0.4, exclude: [bridge, { kind: "mask", field: "road", within: 0.6 }] },
    { kind: 4, seed: 6, radius: 0.8, density: [{ field: "water", min: 0.2, max: 3, fade: 1 }], clusterScale: 12, clusterThreshold: 0.62, minScale: 0.6, maxScale: 1.1, exclude: [bridge, { kind: "mask", field: "road", within: 1.2 }] },
  ],
};
