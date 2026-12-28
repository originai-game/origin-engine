import { ref } from "@origingame/engine/author";
import type { Dressing } from "./dressing.ts";

// The stone bridge the lane to the fields crosses, and the stones of the
// stream: big ones standing in the current, smaller ones along its banks. The
// lanes themselves are the graded ground.
const stone = (asset: string) => ({
  target: { kind: "model", asset: ref(asset) }, role: "collide", colorVariation: 0.25,
  collider: { shape: "sphere", radius: 0.45, offset: [0, 0, 0] },
} as const);
const off = [{ kind: "mask", field: "road", within: 0.8 }] as const;
export const lanes: Dressing = {
  kinds: [stone("base/models/boulder"), stone("base/models/boulder-flat")],
  roads: { materials: ref("base/materials/bridge"), castShadows: true, parts: { stone: "bridge-stone", break: "bridge-stone", mortar: "bridge-stone" } },
  layers: [
    { kind: 0, seed: 5, radius: 1.6, density: [{ field: "water", min: 0, max: 0.6, fade: 0.8 }], clusterScale: 11, clusterThreshold: 0.45, minScale: 0.5, maxScale: 2.1, scaleSkew: 1, scaleJitter: 0.25, tilt: 20, sink: 0.22, exclude: [...off] },
    { kind: 1, seed: 6, radius: 0.9, density: [{ field: "water", min: 0, max: 1.6, fade: 1.2 }], clusterScale: 7, clusterThreshold: 0.42, minScale: 0.25, maxScale: 1, scaleSkew: 1, scaleJitter: 0.3, tilt: 25, sink: 0.15, align: 0.5, exclude: [...off] },
    { kind: 0, seed: 7, radius: 7, density: [{ field: "slope", min: 22, max: 60, fade: 8 }, { field: "water", min: 6, max: 9999, fade: 3 }], clusterScale: 28, clusterThreshold: 0.55, minScale: 0.6, maxScale: 3, scaleSkew: 1.6, scaleJitter: 0.3, align: 0.7, sink: 0.3, exclude: [...off, { kind: "mask", field: "layer5", threshold: 0.2 }] },
  ],
};
