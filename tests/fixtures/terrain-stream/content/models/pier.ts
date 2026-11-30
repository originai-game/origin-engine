import { file } from "@origingame/engine/author";

// A pier on a bridge's parapet: a 0.55 m ashlar shaft over the parapet's
// 0.45 m wall, a capstone and a weathering block (model units mm, Z up,
// from the road's line).
const on = (z: number) => ({ origin: [0, 0, z], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] }) as const;
export default file["model-program"]({
  name: "pier",
  ops: [
    { op: "box", name: "shaft", width: 550, depth: 550, height: 1240, uvs: true, on: on(0) },
    { op: "box", name: "cap", width: 670, depth: 670, height: 110, uvs: true, on: on(1240) },
    { op: "box", name: "top", width: 480, depth: 480, height: 90, uvs: true, on: on(1350) },
    { op: "material", ids: [0, 1, 2], map: "assets/textures/ashlar.png", mapSize: 1600, color: [0.6, 0.56, 0.5], roughness: 0.9 },
  ],
});
