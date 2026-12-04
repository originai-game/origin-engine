import { file, ref } from "@origingame/engine/author";

// 24 x 6 cells of 8 world units (map unit 8): a grass floor over dirt on the
// two bottom rows, a stone step at column 8 and a brick pillar two cells
// high at column 14. Cell values are tile index + 1; 0 is empty.
const W = 24;
const H = 6;
const cells = new Uint32Array(W * H);
for (let x = 0; x < W; x++) {
  cells[(H - 2) * W + x] = 1;
  cells[(H - 1) * W + x] = 2;
}
cells[(H - 3) * W + 8] = 3;
cells[(H - 3) * W + 14] = 4;
cells[(H - 4) * W + 14] = 4;

export default file.tilemap({
  width: W, height: H, tileWidth: 256, tileHeight: 256, unit: 8,
  tilesets: [ref("base/tiles/terrain-set")],
  layers: [{ name: "ground", tileset: 0, cells, collision: true }],
});
