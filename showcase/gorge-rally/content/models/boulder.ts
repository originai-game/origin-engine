import { file } from "@origingame/engine/author";

// Rock fallen from the gorge's walls: a worn boulder.
export default file.model({ kind: "geometry", desc: { options: { lods: [1, 0.3, 0.08] }, items: [
  { name: "stone", input: { kind: "material", desc: { color: [0.27, 0.225, 0.175], roughness: 0.9 } } },
  { name: "boulder", input: { kind: "part", desc: { geometry: { kind: "rockGeometry", desc: { seed: 22 } }, material: "stone" } } },
] } });
