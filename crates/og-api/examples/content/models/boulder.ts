import { file } from "@origingame/engine/author";

// A stone about a metre across, broken along its beds.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "boulder", input: { kind: "part", desc: {
    geometry: { kind: "rockGeometry", desc: { size: { x: 1.2, y: 0.8, z: 1 }, seed: 4 } },
    material: "stone",
  } } },
  { name: "stone", input: { kind: "material", desc: { color: [0.2, 0.19, 0.17], roughness: 0.9 } } },
] } });
