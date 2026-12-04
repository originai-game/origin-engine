import { file, ref } from "@origingame/engine/author";

// The forest backdrop as a one-layer map of 6 m tiles (36 x 18 m), repeated
// along x and drawn at its parallax; the game places it (src/level.ts).
const W = 6;
const H = 3;
export default file.tilemap({
  width: W, height: H, tileWidth: 418, tileHeight: 418, unit: 6,
  tilesets: [ref("base/backdrop/forest-set")],
  layers: [{ name: "forest", tileset: 0, cells: Array.from({ length: W * H }, (_, i) => i + 1), parallax: [0.45, 0.3], repeatX: true, lit: false }],
});
