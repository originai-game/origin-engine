import { file, ref } from "@origingame/engine/author";

// The sky backdrop as a one-layer map of 5 m tiles (60 x 20 m), repeated
// along x and drawn at its parallax; the game places it (src/level.ts).
const W = 12;
const H = 4;
export default file.tilemap({
  width: W, height: H, tileWidth: 209, tileHeight: 209, unit: 5,
  tilesets: [ref("base/backdrop/sky-set")],
  layers: [{ name: "sky", tileset: 0, cells: Array.from({ length: W * H }, (_, i) => i + 1), parallax: [0.04, 0], repeatX: true, lit: false }],
});
