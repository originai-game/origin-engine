import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { items: [
  { name: "hull", input: { kind: "material", desc: { color: [0.15, 0.8, 0.95], roughness: 0.55 } } },
  { name: "weapon", input: { kind: "material", desc: { color: [0.8, 0.88, 0.95], roughness: 0.35, metalness: 0.5 } } },
  { name: "body", input: { kind: "part", desc: { material: "hull", geometry: { kind: "boxGeometry", desc: { width: 0.7, height: 0.8, depth: 0.8 } } } } },
  { name: "barrel", input: { kind: "part", desc: { material: "weapon", geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.18, depth: 0.7 } }, placements: [{ transform: { position: [0, 0.2, -0.6] } }] } } },
] } });
