import { file, ref } from "@origingame/engine/author";

// Continue the starting cliff outside the playable level on wide displays.
export default file.tilemap({
  width: 16, height: 16, tileWidth: 64, tileHeight: 64, unit: 1,
  tilesets: [ref("base/tiles/terrain-set")],
  layers: [{ name: "cliff", tileset: 0, cells: Array.from({ length: 256 }, (_, i) => i < 16 ? 15 : 16) }],
});
