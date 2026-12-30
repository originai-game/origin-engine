import { file, ref } from "@origingame/engine/author";

const dry = [{ field: "water", min: 5, max: 1000 }, { field: "road", min: 2.5, max: 100 }] as const;
const gentle = { field: "slope", max: 32, fade: 6 } as const;
export default file.scatter({
  project: ref("base/terrain/alpine-valley"),
  kinds: ["oak", "birch", "pine", "bush"].map((name) => ({ target: { kind: "model", asset: ref(`base/models/${name}`) } })),
  layers: [
    { kind: 0, seed: 1, radius: 8, footprint: 3, priority: 3, minScale: 0.75, maxScale: 1.15, clusterScale: 60, clusterThreshold: 0.52, density: [...dry, gentle] },
    { kind: 1, seed: 2, radius: 6, footprint: 2.5, priority: 2, minScale: 0.8, maxScale: 1.1, clusterScale: 45, clusterThreshold: 0.6, density: [...dry, gentle] },
    { kind: 2, seed: 3, radius: 6, footprint: 2.5, priority: 2, minScale: 0.7, maxScale: 1.15, clusterScale: 80, clusterThreshold: 0.5, density: [...dry, { field: "slope", min: 12, max: 40, fade: 6 }] },
    { kind: 3, seed: 4, radius: 1.7, footprint: 0.8, priority: 1, minScale: 0.6, maxScale: 1.3, clusterScale: 11, clusterThreshold: 0.74, density: [...dry, gentle] },
  ],
});
