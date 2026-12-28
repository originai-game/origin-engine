import { file, ref } from "@origingame/engine/author";

/** A model kind with a trunk to bump into. */
const tree = (asset: string, radius: number) => ({
  target: { kind: "model", asset: ref(asset) },
  role: "collide",
  collider: { shape: "cylinder", radius, height: 6, offset: [0, 3, 0] },
} as const);
const plant = (asset: string) => ({ target: { kind: "model", asset: ref(asset) } } as const);

/** The wooded soil, clear of the track and the river. */
const GROUND = [
  { field: "layer1", min: 0.45, max: 1, fade: 0.3 },
  { field: "slope", min: 0, max: 32, fade: 6 },
  { field: "road", min: 2.5, max: 16, fade: 1.5 },
  { field: "water", min: 3, max: 10000, fade: 3 },
] as const;

// One stand grows the trees and their understorey together. Boulders need
// only the ground, so they are a layer.
export default file.scatter({
  kinds: [
    tree("base/models/pine", 0.25),
    tree("base/models/pine-young", 0.2),
    tree("base/models/pine-dead", 0.22),
    tree("base/models/birch", 0.14),
    plant("base/models/shrub"),
    plant("base/models/fern"),
    { target: { kind: "model", asset: ref("base/models/boulder") }, colorVariation: 0.2 },
  ],
  project: ref("base/terrain/alpine-valley"),
  stands: [{
    seed: 5, years: 90,
    species: [
      // Pine: slow, tall and long-lived; young ones bear a little shade. The
      // young one's model stands at its own size, 0.35 of a grown pine.
      {
        forms: [{ from: 0, kind: 1, size: 0.35 }, { from: 0.45, kind: 0 }], snag: 2,
        crown: 3.6, height: 14, growth: 18, life: 140, shade: 0.45, seeds: 0.8, arrival: 0.3, spread: 12,
        habitat: [...GROUND],
      },
      // Birch: quick, on the wind, short-lived, and only in the light.
      {
        forms: [{ from: 0, kind: 3 }],
        crown: 2.6, height: 11, growth: 9, life: 60, shade: 0.1, seeds: 1.2, arrival: 0.7, spread: 20,
        habitat: [...GROUND],
      },
      // The floor: bushes where some light falls, ferns in the deep shade.
      {
        forms: [{ from: 0, kind: 4 }],
        crown: 0.9, height: 1.5, growth: 4, life: 25, shade: 0.6, seeds: 2, spread: 5,
        habitat: [...GROUND],
      },
      {
        forms: [{ from: 0, kind: 5 }],
        crown: 0.5, height: 0.8, growth: 2, life: 15, shade: 0.95, seeds: 6, spread: 3, minScale: 0.7, maxScale: 1.3,
        habitat: [...GROUND],
      },
    ],
  }],
  layers: [{
    kind: 6, seed: 7, radius: 5,
    density: [
      { field: "slope", min: 18, max: 60, fade: 8 },
      { field: "road", min: 2.5, max: 16, fade: 1.5 },
      { field: "water", min: 1, max: 10000, fade: 2 },
    ],
    clusterScale: 25, clusterThreshold: 0.5,
    align: 0.8, minScale: 0.4, maxScale: 1.6, scaleSkew: 2,
  }],
});
