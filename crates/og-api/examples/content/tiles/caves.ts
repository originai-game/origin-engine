import { file, procgen, ref } from "@origingame/engine/author";

// Caves by cellular automaton: 47% of cells start as wall, then five steps
// of the 4-5 rule (an open cell with 5 wall neighbours walls up, a wall with
// 4 stays). Each cell depends on its index alone, so a chunk at another
// x, y continues this map seamlessly. The palette writes 0 open as room
// floor (tile 2) and 1 wall as wall (tile 1).
const caves = procgen.caves({ seed: 4, x: 0, y: 0, width: 64, height: 40, fill: 0.47, steps: 5, birth: 5, survive: 4 });
if (!caves.ok) throw new Error(caves.reason);

export default file.tilemap({
  width: 64, height: 40, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "rock", tileset: 0, cells: caves.value.cells, palette: [2, 1], collision: true }],
});
