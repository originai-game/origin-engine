import { file } from "@origingame/engine/author";

// A painted kitchen cupboard, 1.0 × 0.55 × 1.95 m, back to the wall (+y).
const on = (x: number, y: number, z: number) => ({ origin: [x, y, z], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] }) as const;
export default file["model-program"]({
  name: "cupboard",
  ops: [
    { op: "box", name: "plinth", width: 960, depth: 510, height: 90, uvs: true, on: on(0, 0, 0) },
    { op: "box", name: "body", width: 1000, depth: 550, height: 1800, uvs: true, on: on(0, 0, 90) },
    { op: "box", name: "cornice", width: 1060, depth: 590, height: 60, uvs: true, on: on(0, 0, 1890) },
    { op: "box", name: "door-l", width: 470, depth: 20, height: 1700, uvs: true, on: on(-245, -280, 140) },
    { op: "box", name: "door-r", width: 470, depth: 20, height: 1700, uvs: true, on: on(245, -280, 140) },
    { op: "material", ids: [0, 1, 2, 3, 4], map: "assets/textures/timber.source.jpg", mapSize: 1800, color: [0.55, 0.62, 0.58], roughness: 0.6 },
  ],
});
