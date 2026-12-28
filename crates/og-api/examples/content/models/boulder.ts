import { file, ref } from "@origingame/engine/author";

// A stone about a metre across, broken along its beds, of the rock around it.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "stone", input: { kind: "material", desc: { surface: ref("base/textures/rock") } } },
  { name: "boulder", input: { kind: "part", desc: {
    geometry: { kind: "rockGeometry", desc: { size: { x: 1.2, y: 0.8, z: 1 }, seed: 4 } },
    material: "stone",
  } } },
] } });
