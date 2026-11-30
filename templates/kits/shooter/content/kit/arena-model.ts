import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { items: [
  { name: "floor", input: { kind: "material", desc: { color: [0.06, 0.09, 0.13], roughness: 0.95 } } },
  { name: "edge", input: { kind: "material", desc: { color: [0.2, 0.35, 0.45], roughness: 0.75 } } },
  { name: "breach", input: { kind: "material", desc: { color: [0.9, 0.15, 0.18], roughness: 0.7 } } },
  { name: "deck", input: { kind: "part", desc: { material: "floor", geometry: { kind: "boxGeometry", desc: { width: 21, height: 0.3, depth: 14 } }, placements: [{ transform: { position: [0, -0.15, 0] } }] } } },
  { name: "rail", input: { kind: "part", desc: { material: "edge", geometry: { kind: "boxGeometry", desc: { width: 0.2, height: 0.6, depth: 14 } }, placements: [{ transform: { position: [-10.4, 0.3, 0] } }, { transform: { position: [10.4, 0.3, 0] } }] } } },
  { name: "breach-line", input: { kind: "part", desc: { material: "breach", geometry: { kind: "boxGeometry", desc: { width: 20, height: 0.03, depth: 0.12 } }, placements: [{ transform: { position: [0, 0.02, 6] } }] } } },
] } });
