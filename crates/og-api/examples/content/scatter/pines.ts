import { file, ref } from "@origingame/engine/author";

// Pines on the island's gentle ground, 8 to 14 m apart, gathered into
// stands and kept off the shore, each with a trunk collider; rocks after
// them on the steeper slopes, clear of the trunks.
export default file.scatter({
  kinds: [
    {
      target: { kind: "model", asset: ref("base/models/pine") },
      role: "collide",
      collider: { shape: "cylinder", radius: 0.4, height: 6, offset: [0, 3, 0] },
      distance: 600,
    },
    { target: { kind: "model", asset: ref("base/models/pine") }, distance: 150 },
  ],
  project: ref("base/terrain/island"),
  layers: [
    {
      kind: 0,
      seed: 5,
      radius: 8,
      maxRadius: 14,
      priority: 1,
      footprint: 3,
      density: [
        { field: "slope", min: 0, max: 25, fade: 8 },
        { field: "height", min: 6, max: 400, fade: 4 },
      ],
      clusterScale: 60,
      clusterThreshold: 0.4,
      align: 0.2,
      scale: [0.8, 1.3],
    },
    {
      kind: 1,
      seed: 6,
      radius: 5,
      density: [{ field: "slope", min: 20, max: 60, fade: 5 }],
      align: 1,
      scale: [0.3, 0.6],
    },
  ],
});
