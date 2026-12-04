import { file, ref } from "@origingame/engine/author";

// The ruins backdrop in 10 x 4 tiles of 250 source pixels; the cook conforms
// them to 16 texels a metre at its map's unit (3 m a tile).
export default file.tileset({ texture: ref("base/backdrop/ruins-image"), tileWidth: 250, tileHeight: 250, columns: 10, rows: 4, filter: "nearest" });
