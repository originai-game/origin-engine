import { file } from "@origingame/engine/author";
import { carveGrotto } from "../../lib/carve.ts";

// The grotto's rock as a model, for the navmesh to walk beside the island's
// terrain. The game carves the same mesh at start to draw it as an
// og.TerrainStamp and collide with it.
const grotto = carveGrotto();

export default file.model({ kind: "geometry", desc: { items: [
  { name: "rock", input: { kind: "material", desc: { color: [0.46, 0.42, 0.36], roughness: 1 } } },
  { name: "grotto", input: { kind: "part", desc: { material: "rock", geometry: { kind: "bufferGeometry", desc: {
    positions: Array.from(grotto.positions), normals: Array.from(grotto.normals), indices: Array.from(grotto.indices),
  } } } } },
] } });
