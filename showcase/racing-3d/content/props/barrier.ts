import { file } from "@origingame/engine/author";

// The run-off barrier past the first bend: a plank fence that splinters
// when a car leaves the road into it.
export default file.import({
  kind: "model",
  source: "assets/models/track/barrier.glb",
  fracture: { style: "wood", chunks: 24, seed: 3, children: 0, interior: { color: [0.78, 0.62, 0.4], roughness: 0.9 } },
});
