import { file, procgen, ref } from "@origingame/engine/author";

// A small keyed dungeon from a room graph: the hall (0) opens on a side room
// (1) holding key 1, which opens the vault (2). Rooms are this file's
// prefabs (1 floor, 2 a door where a corridor may start); each edge is a
// corridor that touches no other room, and locked edges get a door cell.
// `solvable` and `order` report whether the keys let a player through.
const hall = { width: 7, height: 5, weight: 1, cells: new Uint8Array([
  1, 1, 1, 2, 1, 1, 1,
  1, 1, 1, 1, 1, 1, 1,
  2, 1, 1, 1, 1, 1, 2,
  1, 1, 1, 1, 1, 1, 1,
  1, 1, 1, 2, 1, 1, 1,
]) };
const closet = { width: 4, height: 4, weight: 1, cells: new Uint8Array(16).fill(1) };
const level = procgen.roomGraph({
  seed: 3, width: 40, height: 30, start: 0, gapMin: 2, gapMax: 5,
  prefabs: [hall, closet],
  nodes: [{ prefabs: [0] }, { prefabs: [1] }, { prefabs: [0] }],
  edges: [{ a: 0, b: 1, lock: 0 }, { a: 0, b: 2, lock: 1 }],
  keys: [{ key: 1, room: 1 }],
});
if (!level.ok) throw new Error(level.reason);
if (!level.value.solvable) throw new Error("the vault's key is behind its own door");

// Cells: 0 wall, 1 room floor, 2 corridor, 3 a locked door (drawn as wall
// here; the game spawns the door at level.value.doors).
export default file.tilemap({
  width: 40, height: 30, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "floor", tileset: 0, cells: level.value.cells, palette: [1, 2, 3, 1], collision: true }],
});
