import { file } from "@origingame/engine/author";

// A bridge's railing post.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "oak", input: { kind: "material", desc: { color: [0.3, 0.21, 0.13], roughness: 0.8 } } },
  { name: "post", input: { kind: "part", desc: { material: "oak", geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 0.9, depth: 0.14 } }, placements: [{ transform: { position: [0, 0.9, 0] } }] } } },
] } });
