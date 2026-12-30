import { file } from "@origingame/engine/author";
// A car of two boxes: what fifty cars cost when a car is next to nothing.
const box = (width: number, height: number, depth: number) => ({ kind: "boxGeometry" as const, desc: { width, height, depth } });
const at = (y: number, z: number) => [{ transform: { position: [0, y, z] as [number, number, number] } }];
export default file.model({ kind: "geometry", desc: { items: [
  { name: "paint", input: { kind: "material", desc: { color: [0.33, 0.02, 0.02], roughness: 0.35 } } },
  { name: "glass", input: { kind: "material", desc: { color: [0.03, 0.035, 0.04], roughness: 0.1 } } },
  { name: "body", input: { kind: "part", desc: { material: "paint", geometry: box(1.8, 0.55, 4.1), placements: at(0.45, 0) } } },
  { name: "cabin", input: { kind: "part", desc: { material: "glass", geometry: box(1.5, 0.5, 2.1), placements: at(0.97, -0.2) } } },
] } });
