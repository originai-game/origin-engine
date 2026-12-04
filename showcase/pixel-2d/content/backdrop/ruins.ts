import { file, ref } from "@origingame/engine/author";

// The ruins backdrop as a one-layer map of 3 m tiles (30 x 12 m), repeated
// along x and drawn at its parallax; the game places it (src/level.ts).
const W = 10;
const H = 4;
export default file.tilemap({
  width: W, height: H, tileWidth: 250, tileHeight: 250, unit: 3,
  tilesets: [ref("base/backdrop/ruins-set")],
  layers: [{ name: "ruins", tileset: 0, cells: Array.from({ length: W * H }, (_, i) => i + 1), parallax: [0.25, 0.12], repeatX: true, lit: false }],
});
