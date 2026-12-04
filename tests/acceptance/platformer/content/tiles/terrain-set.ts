import { file, ref } from "@origingame/engine/author";

// Grass, dirt, stone and brick, 256 source pixels a side; each collides over its whole cell.
export default file.tileset({
  texture: ref("base/tiles/terrain#sheet"),
  tileWidth: 256, tileHeight: 256, columns: 4, rows: 1, filter: "nearest",
  tiles: {
    "0": { collision: { kind: "full" } },
    "1": { collision: { kind: "full" } },
    "2": { collision: { kind: "full" } },
    "3": { collision: { kind: "full" } },
  },
});
