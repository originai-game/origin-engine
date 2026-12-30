import { file, ref } from "@origingame/engine/author";

const gentle = { field: "slope", max: 32, fade: 6 } as const;
export default file.scatter({
  project: ref("base/terrain/hillside"),
  kinds: ["oak", "birch", "pine", "bush"].map((name) => ({ target: { kind: "model", asset: ref(`base/models/${name}`) } })),
  layers: [
    { kind: 0, seed: 1, radius: 8, footprint: 3, priority: 3, minScale: 0.75, maxScale: 1.15, clusterScale: 60, clusterThreshold: 0.7, density: [gentle] },
    { kind: 1, seed: 2, radius: 6, footprint: 2.5, priority: 2, minScale: 0.8, maxScale: 1.1, clusterScale: 45, clusterThreshold: 0.72, density: [gentle] },
    { kind: 2, seed: 3, radius: 6, footprint: 2.5, priority: 2, minScale: 0.7, maxScale: 1.15, clusterScale: 80, clusterThreshold: 0.6, density: [{ field: "slope", min: 12, max: 40, fade: 6 }] },
    { kind: 3, seed: 4, radius: 5, footprint: 1, priority: 1, minScale: 0.7, maxScale: 1.2, clusterScale: 25, clusterThreshold: 0.6, density: [gentle] },
  ],
});
