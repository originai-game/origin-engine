import { file } from "@origingame/engine/author";

// The run-off barrier past the first bend: a row of planks that splinters
// when a car leaves the road into it.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "pine", input: { kind: "material", desc: { color: [0.62, 0.45, 0.26], roughness: 0.85 } } },
  { name: "planks", input: { kind: "part", desc: { material: "pine", placements: [{ transform: { position: [0, 0.6, 0] } }], geometry: { kind: "boxGeometry", desc: { width: 8, height: 1.2, depth: 0.2 } } } } },
], fracture: { style: "wood", chunks: 24, seed: 3, children: 0, interior: { color: [0.78, 0.62, 0.4], roughness: 0.9 } } } });
