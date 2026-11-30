import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { items: [
  { name: "round", input: { kind: "material", desc: { color: [1, 0.8, 0.2], roughness: 0.4 } } },
  { name: "shot", input: { kind: "part", desc: { material: "round", geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.16, depth: 0.45 } } } } },
] } });
