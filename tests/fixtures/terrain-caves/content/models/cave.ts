import { file } from "@origingame/engine/author";
import { carve } from "../../lib/cave.ts";

// The caves' surface as a model, for the navmesh to walk next to the
// terrain. The game carves the same mesh at run time to draw it as an
// og.TerrainStamp and collide with it.
const cave = carve();

export default file.model({ kind: "geometry", desc: { items: [
  { name: "rock", input: { kind: "material", desc: { color: [0.46, 0.42, 0.36], roughness: 1 } } },
  { name: "cave", input: { kind: "part", desc: { material: "rock", geometry: { kind: "bufferGeometry", desc: {
    positions: Array.from(cave.positions), normals: Array.from(cave.normals), indices: Array.from(cave.indices),
  } } } } },
] } });
