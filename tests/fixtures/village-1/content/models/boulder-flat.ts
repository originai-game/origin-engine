import { file, ref } from "@origingame/engine/author";

// A flatter stone, longer than wide.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "stone", input: { kind: "material", desc: { surface: ref("base/textures/rock") } } },
  { name: "slab-stone", input: { kind: "part", desc: { geometry: { kind: "rockGeometry", desc: { size: { x: 1, y: 0.62, z: 1.3 }, seed: 11 } }, material: "stone" } } },
] } });
