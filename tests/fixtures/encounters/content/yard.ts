import { file } from "@origingame/engine/author";

const gate = (id: string, x: number, z: number, yaw: number, width: number, depth: number) => ({ id, values: { kind: "spawn", position: [x, 0, z], yaw, size: [width, 2, depth], capacity: 12 } }) as const;
export default file.table({
  record: "og.Spot",
  rows: [
    { id: "yard", values: { kind: "hold", size: [22, 3, 18] } },
    { id: "well", values: { kind: "respawn", position: [0, 0, 2] } },
    gate("west", -22, 14, 1.57, 8, 8),
    gate("east", 22, 14, -1.57, 8, 8),
    gate("north", -14, -22, 0, 12, 6),
  ],
});
