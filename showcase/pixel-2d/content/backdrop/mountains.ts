import { file, ref } from "@origingame/engine/author";

// The mountains backdrop as a one-layer map of 4 m tiles (40 x 12 m), repeated
// along x and drawn at its parallax; the game places it (src/level.ts).
const W = 10;
const H = 3;
export default file.tilemap({
  width: W, height: H, tileWidth: 250, tileHeight: 250, unit: 4,
  tilesets: [ref("base/backdrop/mountains-set")],
  layers: [{ name: "mountains", tileset: 0, cells: Array.from({ length: W * H }, (_, i) => i + 1), parallax: [0.12, 0.05], repeatX: true, lit: false }],
});
