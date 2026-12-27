import { file, ref } from "@origingame/engine/author";

const trunk = (radius: number) => ({ shape: "cylinder", radius, height: 7, offset: [0, 3.5, 0] }) as const;
const tree = (name: string, radius: number) => ({
  target: { kind: "model", asset: ref(`base/models/${name}`) }, role: "collide", collider: trunk(radius),
  colorVariation: 0.25, hueVariation: 0.25, sway: 1,
}) as const;
const rock = (name: string) => ({
  target: { kind: "model", asset: ref(`base/models/${name}`) }, role: "collide", collider: { shape: "sphere", radius: 0.42 }, colorVariation: 0.2,
}) as const;
/** Off the road: at least `min` metres from its edge as it was laid. */
const off = (min: number) => ({ field: "road", min, max: 100, fade: 0.5 }) as const;
/** Up out of the river, in metres from its water. */
const DRY = { field: "water", min: 1.5, max: 5000, fade: 1 } as const;
const WOOD = { field: "layer4", min: 0.45, max: 1, fade: 0.25 } as const;

const FALLEN = { radius: 8, priority: 1, footprint: 1.4, clusterScale: 40, clusterThreshold: 0.45, minScale: 0.7, maxScale: 2.8, scaleSkew: 1.3, scaleJitter: 0.3, tilt: 20, align: 0.7, sink: 0.2 } as const;

// The woods over the gorge: tall pines and firs in stands, young ones at their
// edges, bushes out on the slopes, and fallen rock where the walls shed it.
// Every trunk and boulder is solid.
export default file.scatter({
  kinds: [
    tree("pine-old", 0.3), tree("pine-tall", 0.26), tree("fir", 0.24),
    { target: { kind: "model", asset: ref("base/models/pine-young") }, colorVariation: 0.25, hueVariation: 0.3, sway: 1 },
    { target: { kind: "model", asset: ref("base/models/shrub") }, colorVariation: 0.3, hueVariation: 0.35, sway: 1 },
    rock("boulder"), rock("slab"),
    { target: { kind: "model", asset: ref("base/models/post") }, role: "collide", collider: { shape: "cylinder", radius: 0.07, height: 1.1, offset: [0, 0.55, 0] } },
  ],
  project: ref("base/terrain/gorge"),
  layers: [
    { kind: 0, seed: 3, radius: 7.5, maxRadius: 13, priority: 4, footprint: 2.4, density: [off(2.4), WOOD, { field: "slope", min: 0, max: 30, fade: 8 }], clusterScale: 90, clusterThreshold: 0.42, minScale: 0.75, maxScale: 1.25, scaleSkew: 0.4, tilt: 3 },
    { kind: 1, seed: 4, radius: 7, priority: 3, footprint: 2.2, density: [off(1.9), WOOD, { field: "slope", min: 0, max: 34, fade: 8 }], clusterScale: 70, clusterThreshold: 0.45, minScale: 0.7, maxScale: 1.2, scaleSkew: 0.5, tilt: 3 },
    { kind: 2, seed: 5, radius: 7, priority: 3, footprint: 2.2, density: [off(1.9), WOOD, { field: "height", min: 85, max: 220, fade: 14 }, { field: "slope", min: 0, max: 36, fade: 6 }], clusterScale: 60, clusterThreshold: 0.45, minScale: 0.6, maxScale: 1.2, scaleSkew: 0.6 },
    { kind: 3, seed: 6, radius: 4, priority: 2, footprint: 1.3, density: [off(0.9), DRY, { field: "layer4", min: 0.2, max: 1, fade: 0.2 }, { field: "slope", min: 0, max: 38, fade: 8 }], clusterScale: 28, clusterThreshold: 0.58, minScale: 0.35, maxScale: 1, scaleSkew: 0.8 },
    { kind: 4, seed: 7, radius: 4.5, priority: 1, footprint: 0.9, density: [off(0.6), DRY, { field: "slope", min: 0, max: 40, fade: 6 }], clusterScale: 34, clusterThreshold: 0.6, minScale: 0.4, maxScale: 1.1, scaleSkew: 0.6 },
    ...[5, 6].map((kind) => ({ ...FALLEN, kind, seed: 8 + kind, density: [off(1.5), { field: "layer8", min: 0.4, max: 1, fade: 0.3 }] }) as const),
    ...[5, 6].map((kind) => ({ ...FALLEN, kind, seed: 18 + kind, radius: 13, density: [off(1.5), { field: "layer2", min: 0.5, max: 1, fade: 0.2 }] }) as const),
    ...[5, 6].map((kind) => ({ ...FALLEN, kind, seed: 28 + kind, radius: 26, density: [off(1.5), { field: "slope", min: 0, max: 24, fade: 4 }] }) as const),
  ],
  roads: {
    materials: ref("base/materials/road"), parts: { paving: "paving", stone: "stone", break: "stone", mortar: "mortar" },
    // Marker posts where a driver must not run wide: outside the tight bends and along the drops.
    along: [
      { kind: 7, seed: 41, on: "ground", bend: 80, spacing: 7, offsets: [-6, 6], jitter: 0.6, lateralJitter: 0.25 },
      { kind: 7, seed: 42, on: "ground", drop: 1.6, spacing: 11, offsets: [-6, 6], jitter: 1, lateralJitter: 0.25 },
    ],
  },
});
