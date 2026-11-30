import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { items: [
  { name: "hull", input: { kind: "material", desc: { color: [0.95, 0.18, 0.24], roughness: 0.65 } } },
  { name: "body", input: { kind: "part", desc: { material: "hull", geometry: { kind: "boxGeometry", desc: { width: 0.9, height: 0.8, depth: 0.9 } } } } },
] } });
