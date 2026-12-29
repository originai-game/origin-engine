import { file } from "@origingame/engine/author";

const room = (id: string, x: number, z: number, width: number, depth: number) => ({ id, values: { kind: "spawn", position: [x, 0, z], size: [width, 2, depth], capacity: 8 } }) as const;
export default file.table({
  record: "og.Spot",
  rows: [
    { id: "door", values: { kind: "respawn", position: [-14, 0, 0] } },
    { id: "shrine", values: { kind: "respawn", position: [0, 0, 9], size: [8, 2, 6] } },
    { id: "stair", values: { kind: "exit", position: [16, 0, -12], size: [4, 2, 4] } },
    room("nave", 0, -10, 6, 6),
    room("vault", 13, -9, 8, 8),
    room("ossuary", 13, 6, 8, 6),
  ],
});
