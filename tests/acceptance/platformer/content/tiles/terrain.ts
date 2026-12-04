import { file } from "@origingame/engine/author";

// The four tiles cut out of their magenta border by the chroma key: the
// tileset reads them from this flipbook's packed #sheet.
export default file.flipbook({
  sources: [{ source: "assets/tiles/terrain.png", clip: "tiles" }],
  key: { color: [255, 0, 255], tolerance: 0.05 },
  padding: 0,
  filter: "nearest",
});
