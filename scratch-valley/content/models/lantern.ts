import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { items: [
  { name: "lit", input: { kind: "material", desc: { color: [0, 0, 0], roughness: 1, emissive: [1, 0.6, 0.25], emissiveIntensity: 2000 } } },
  { name: "bulb", input: { kind: "part", desc: { material: "lit", geometry: { kind: "boxGeometry", desc: { width: 0.35, height: 0.35, depth: 0.35 } } } } },
] } });
