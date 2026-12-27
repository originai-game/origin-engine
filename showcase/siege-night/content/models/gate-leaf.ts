import { file } from "@origingame/engine/author";
import { GATE } from "../../lib/plan.ts";

// One leaf of the gate: iron-strapped oak that splits along its planks.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "oak", input: { kind: "material", desc: { map: "assets/textures/gate-diff.jpg", roughness: 0.8 } } },
      { name: "leaf", input: { kind: "part", desc: { material: "oak", placements: [{ transform: { position: [0, GATE.height / 2, 0] } }], geometry: { kind: "boxGeometry", desc: { width: GATE.width / 2 - 0.02, height: GATE.height, depth: 0.22 } } } } },
    ],
    fracture: { style: "wood", grain: "y", chunks: 26, seed: 3, interior: { color: [0.3, 0.19, 0.1], roughness: 0.9 } },
  },
});
