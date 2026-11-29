import { file } from "@origingame/engine/author";

// A single bed, 1.0 × 2.0 m, its headboard against the wall (+y): an oak
// frame, a linen mattress, a pillow and a wool blanket.
const on = (x: number, y: number, z: number) => ({ origin: [x, y, z], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] }) as const;
export default file["model-program"]({
  name: "bed",
  ops: [
    { op: "box", name: "frame", width: 1000, depth: 2000, height: 330, uvs: true, on: on(0, 0, 0) },
    { op: "box", name: "headboard", width: 1000, depth: 60, height: 1000, uvs: true, on: on(0, 970, 0) },
    { op: "box", name: "footboard", width: 1000, depth: 50, height: 520, uvs: true, on: on(0, -975, 0) },
    { op: "material", ids: [0, 1, 2], map: "assets/textures/boards.source.jpg", mapSize: 1800, color: [0.7, 0.58, 0.48], roughness: 0.55 },
    { op: "box", name: "mattress", width: 930, depth: 1880, height: 170, on: on(0, 15, 330) },
    { op: "material", ids: [3], color: [0.86, 0.84, 0.78], roughness: 0.95 },
    { op: "box", name: "pillow", width: 680, depth: 380, height: 110, on: on(0, 700, 500) },
    { op: "material", ids: [4], color: [0.92, 0.9, 0.86], roughness: 0.95 },
    { op: "box", name: "blanket", width: 960, depth: 1250, height: 40, on: on(0, -330, 495) },
    { op: "material", ids: [5], color: [0.42, 0.12, 0.09], roughness: 1 },
  ],
});
