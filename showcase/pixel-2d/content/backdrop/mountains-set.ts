import { file, ref } from "@origingame/engine/author";

// The mountains backdrop in 10 x 3 tiles of 250 source pixels; the cook conforms
// them to 16 texels a metre at its map's unit (4 m a tile).
export default file.tileset({ texture: ref("base/backdrop/mountains-image"), tileWidth: 250, tileHeight: 250, columns: 10, rows: 3, filter: "nearest" });
