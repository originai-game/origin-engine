import { file, ref } from "@origingame/engine/author";

// The forest backdrop in 6 x 3 tiles of 418 source pixels; the cook conforms
// them to 16 texels a metre at its map's unit (6 m a tile).
export default file.tileset({ texture: ref("base/backdrop/forest-image"), tileWidth: 418, tileHeight: 418, columns: 6, rows: 3, filter: "nearest" });
