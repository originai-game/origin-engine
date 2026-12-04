import { file, ref } from "@origingame/engine/author";

// The sky backdrop in 12 x 4 tiles of 209 source pixels; the cook conforms
// them to 16 texels a metre at its map's unit (5 m a tile).
export default file.tileset({ texture: ref("base/backdrop/sky-image"), tileWidth: 209, tileHeight: 209, columns: 12, rows: 4, filter: "nearest" });
