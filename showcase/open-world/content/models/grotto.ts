import { file } from "@origingame/engine/author";
import { carveGrotto } from "../../lib/carve.ts";

// One island-space mesh for the navmesh, TerrainStamp and collider.
const grotto = carveGrotto();

export default file.model({ kind: "geometry", desc: { items: [
  { name: "rock", input: { kind: "material", desc: { color: [0.46, 0.42, 0.36], roughness: 1 } } },
  { name: "grotto", input: { kind: "part", desc: { material: "rock", geometry: { kind: "bufferGeometry", desc: {
    positions: Array.from(grotto.positions), normals: Array.from(grotto.normals), indices: Array.from(grotto.indices),
  } } } } },
] } });
