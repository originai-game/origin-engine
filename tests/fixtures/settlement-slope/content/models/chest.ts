import { file } from "@origingame/engine/author";

// A blanket chest, 0.9 × 0.45 × 0.52 m, back to the wall (+y).
const on = (x: number, y: number, z: number) => ({ origin: [x, y, z], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] }) as const;
export default file["model-program"]({
  name: "chest",
  ops: [
    { op: "box", name: "body", width: 900, depth: 450, height: 470, uvs: true, on: on(0, 0, 0) },
    { op: "box", name: "lid", width: 940, depth: 490, height: 50, uvs: true, on: on(0, 0, 470) },
    { op: "material", ids: [0, 1], map: "assets/textures/boards.source.jpg", mapSize: 1800, color: [0.62, 0.48, 0.36], roughness: 0.55 },
  ],
});
