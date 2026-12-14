import { file, ref } from "@origingame/engine/author";

// Small stands on the lower slopes, thinning into the scree. The range
// lies below zero under the track, so no tree can grow through the road.
export default file.scatter({
  project: ref("base/terrain/range"),
  kinds: [{ target: { kind: "model", asset: ref("base/models/alpine-spruce") },
    sway: 1, colorVariation: 0.22, hueVariation: 0.08 }],
  layers: [{ kind: 0, gpu: true, seed: 199, radius: 8, clusterScale: 36, clusterThreshold: 0.66,
    minScale: 0.27, maxScale: 0.74, scaleJitter: 0.12, sink: 0.4,
    density: [{ field: "height", min: 7, max: 16, fade: 6 }, { field: "slope", max: 26, fade: 10 }],
  }],
});
