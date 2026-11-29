import { file, ref } from "@origingame/engine/author";

// Pines on the island's gentle ground, 8 to 14 m apart, gathered into
// stands and kept off the shore, each with a trunk collider, mostly young
// and each its own shade of green; young pines
// after them in sparser stands on the steeper slopes above the sea, clear
// of the trunks; and seedlings on the grass layer, placed near the camera on the GPU from a cooked density map;
// the camp the terrain levels is kept clear and one pine is pinned by hand.
export default file.scatter({
  kinds: [
    {
      target: { kind: "model", asset: ref("base/models/pine") },
      role: "collide",
      collider: { shape: "cylinder", radius: 0.4, height: 6, offset: [0, 3, 0] },
      distance: 600,
      colorVariation: 0.2,
      hueVariation: 0.3,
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
      minScale: 0.6, maxScale: 1.4, scaleSkew: 0.8,
    },
    {
      kind: 1,
      seed: 6,
      radius: 5,
      density: [
        { field: "slope", min: 20, max: 60, fade: 5 },
        { field: "height", min: 3, max: 400, fade: 2 },
      ],
      clusterScale: 30,
      clusterThreshold: 0.55,
      align: 0.2,
      minScale: 0.3, maxScale: 0.6,
    },
    {
      kind: 1,
      seed: 7,
      radius: 2,
      footprint: 1,
      density: [{ field: "layer0", min: 0.6, max: 1, fade: 0.2 }],
      minScale: 0.08, maxScale: 0.15,
      gpu: true,
    },
  ],
  // Hand edits over the placed copies, in metres about the island's
  // centre: the camp kept clear, and one pine pinned beside it.
  edits: [
    { kind: "exclude", area: { kind: "circle", centre: { x: -20, y: 10 }, radius: 14 } },
    {
      kind: "pin", clear: 6,
      pins: [{ position: { x: -6, y: 0, z: 18 }, quaternion: { x: 0, y: 0.38, z: 0, w: 0.92 }, scale: 1.2, kind: 0 }],
    },
  ],
});
