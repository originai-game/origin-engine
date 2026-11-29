import { file } from "@origingame/engine/author";

// Open shelves, 1.0 × 0.35 × 1.8 m, back to the wall (+y).
const on = (x: number, y: number, z: number) => ({ origin: [x, y, z], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] }) as const;
const shelf = (name: string, z: number) => ({ op: "box", name, width: 940, depth: 330, height: 25, uvs: true, on: on(0, 0, z) }) as const;
export default file["model-program"]({
  name: "shelves",
  ops: [
    { op: "box", name: "side-l", width: 30, depth: 350, height: 1800, uvs: true, on: on(-485, 0, 0) },
    { op: "box", name: "side-r", width: 30, depth: 350, height: 1800, uvs: true, on: on(485, 0, 0) },
    { op: "box", name: "back", width: 940, depth: 15, height: 1800, uvs: true, on: on(0, 168, 0) },
    shelf("shelf-0", 80), shelf("shelf-1", 520), shelf("shelf-2", 960), shelf("shelf-3", 1400), shelf("shelf-4", 1775),
    { op: "material", ids: [0, 1, 2, 3, 4, 5, 6, 7], map: "assets/textures/boards.source.jpg", mapSize: 1800, color: [0.72, 0.6, 0.48], roughness: 0.6 },
  ],
});
