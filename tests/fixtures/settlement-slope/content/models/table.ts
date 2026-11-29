import { file } from "@origingame/engine/author";

// A farmhouse table, 1.2 × 0.7 m: an oak top on four legs and rails
// (model units mm, Z up; +y is the side that meets a wall).
const on = (x: number, y: number, z: number) => ({ origin: [x, y, z], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] }) as const;
export default file["model-program"]({
  name: "table",
  ops: [
    { op: "box", name: "top", width: 1200, depth: 700, height: 40, uvs: true, on: on(0, 0, 720) },
    { op: "box", name: "leg-a", width: 70, depth: 70, height: 720, uvs: true, on: on(-525, -275, 0) },
    { op: "box", name: "leg-b", width: 70, depth: 70, height: 720, uvs: true, on: on(525, -275, 0) },
    { op: "box", name: "leg-c", width: 70, depth: 70, height: 720, uvs: true, on: on(-525, 275, 0) },
    { op: "box", name: "leg-d", width: 70, depth: 70, height: 720, uvs: true, on: on(525, 275, 0) },
    { op: "box", name: "rail-a", width: 980, depth: 25, height: 90, uvs: true, on: on(0, -275, 630) },
    { op: "box", name: "rail-b", width: 980, depth: 25, height: 90, uvs: true, on: on(0, 275, 630) },
    { op: "material", ids: [0, 1, 2, 3, 4, 5, 6], map: "assets/textures/boards.source.jpg", mapSize: 1800, color: [0.8, 0.7, 0.6], roughness: 0.55 },
  ],
});
