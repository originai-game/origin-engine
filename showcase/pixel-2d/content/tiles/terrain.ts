import { file } from "@origingame/engine/author";

// The terrain tiles (art/tiles.ts) cut out of their magenta border by the
// chroma key: the tile set content/tiles/terrain-set.ts reads them from
// this flipbook's packed #sheet, 8 x 6 tiles of 64 source pixels.
export default file.flipbook({
  sources: [{ source: "assets/tiles/terrain.png", clip: "tiles" }],
  key: { color: [255, 0, 255], tolerance: 0.05, holes: true },
  padding: 0,
  filter: "nearest",
});
