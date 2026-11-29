import { file } from "@origingame/engine/author";

// The dungeon's three tiles: wall, room floor, corridor floor.
export default file.tileset({ tileWidth: 16, tileHeight: 16, columns: 3, rows: 1, filter: "nearest" });
