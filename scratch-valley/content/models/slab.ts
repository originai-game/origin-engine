import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { items: [
  { name: "white", input: { kind: "material", desc: { color: [0.7, 0.7, 0.7], roughness: 1 } } },
  { name: "wall", input: { kind: "part", desc: { material: "white", geometry: { kind: "boxGeometry", desc: { width: 24, height: 14, depth: 0.4 } }, placements: [{ transform: { position: [0, 7, 0] } }] } } },
  { name: "ground", input: { kind: "part", desc: { material: "white", geometry: { kind: "boxGeometry", desc: { width: 40, height: 0.4, depth: 40 } }, placements: [{ transform: { position: [0, -0.2, 0] } }] } } },
] } });
