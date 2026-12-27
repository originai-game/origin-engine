import { file } from "@origingame/engine/author";

// Rock fallen from the gorge's walls: a block still square from its bed.
export default file.model({ kind: "geometry", desc: { options: { lods: [1, 0.3, 0.08] }, items: [
  { name: "stone", input: { kind: "material", desc: { color: [0.29, 0.23, 0.165], roughness: 0.9 } } },
  { name: "slab", input: { kind: "part", desc: { geometry: { kind: "rockGeometry", desc: { seed: 23, jointed: 0.8, size: { x: 1.2, y: 0.6, z: 0.9 } } }, material: "stone" } } },
] } });
