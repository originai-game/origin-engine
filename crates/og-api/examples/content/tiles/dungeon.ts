import { file, procgen, ref } from "@origingame/engine/author";

// A dungeon generated into a tilemap: og.procgen.bsp splits 48 × 32 cells
// into rooms joined by corridors (a quarter of nearby rooms get a loop),
// and the palette turns each cell (0 wall, 1 room, 2 corridor) into a
// tile: 1 wall, 2 room floor, 3 corridor floor.
const dungeon = procgen.bsp({ seed: 9, width: 48, height: 32, minRoom: 4, maxRoom: 10, loops: 0.25 });
if (!dungeon.ok) throw new Error(dungeon.reason);

export default file.tilemap({
  width: 48, height: 32, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "floor", tileset: 0, cells: dungeon.value.cells, palette: [1, 2, 3], collision: true }],
});
