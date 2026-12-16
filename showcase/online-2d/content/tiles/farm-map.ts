import { file, procgen, ref } from "@origingame/engine/author";

// The farm's layout, as src/art.ts's MAP that src/farm.ts places props by
// (content cannot import game code): the path's columns and rows, and each
// plot's [x, y, width, height].
const MAP = { w: 48, h: 30, pathX: [22, 23], pathY: [17, 18], plots: [[8, 5, 10, 8], [27, 5, 12, 8], [8, 21, 10, 6]] } as const;

// The farm, generated: og.procgen.wfc over the farm-set's twelve tiles,
// each cell's domain set by the layout: the path's
// columns and rows take path tiles, a plot's first three columns watered
// soil and the rest soil, everything else grass and flowers. The weights
// are about the hand-made farm's mix. Tile IDs are zero-based; the palette
// packs them (tile + 1).
const GRASS = [0, 1, 2, 3, 4], SOIL = [5, 6], WATERED = [7], PATH = [8, 9, 10, 11];
const weights = [44, 29, 13, 15, 4, 10, 7, 1, 3, 3, 5, 5];
const tiles = weights.map(weight => ({ weight, up: 0, right: 0, down: 0, left: 0, rotations: false }));

const allowed: number[][] = [];
for (let y = 0; y < MAP.h; y++) {
  for (let x = 0; x < MAP.w; x++) {
    const plot = MAP.plots.find(([px, py, pw, ph]) => x >= px && x < px + pw && y >= py && y < py + ph);
    allowed.push(
      (MAP.pathX as readonly number[]).includes(x) || (MAP.pathY as readonly number[]).includes(y) ? PATH
        : plot ? (x < plot[0] + 3 ? WATERED : SOIL)
        : GRASS,
    );
  }
}
const farm = procgen.wfc({ seed: 1, width: MAP.w, height: MAP.h, tiles, allowed });
if (!farm.ok) throw new Error(farm.reason);

// Soft grass-tuft overhangs along path edges / crossroads and rounded turf borders round plots.
// Uses 1-based tile indices (0 = empty) on an overlay layer so "ground" tile IDs 0..11 stay untouched.
const onPath = (x: number, y: number) =>
  (MAP.pathX as readonly number[]).includes(x) || (MAP.pathY as readonly number[]).includes(y);
const edges: number[] = [];
for (let y = 0; y < MAP.h; y++) {
  for (let x = 0; x < MAP.w; x++) {
    let tile = 0;
    if (onPath(x, y)) {
      const nGrass = y > 0 && !onPath(x, y - 1);
      const sGrass = y < MAP.h - 1 && !onPath(x, y + 1);
      const wGrass = x > 0 && !onPath(x - 1, y);
      const eGrass = x < MAP.w - 1 && !onPath(x + 1, y);
      if (nGrass && !wGrass && !eGrass) tile = 12 + 1;
      else if (sGrass && !wGrass && !eGrass) tile = 13 + 1;
      else if (wGrass && !nGrass && !sGrass) tile = 14 + 1;
      else if (eGrass && !nGrass && !sGrass) tile = 15 + 1;
      else if (x === MAP.pathX[0] && y === MAP.pathY[0]) tile = 16 + 1;
      else if (x === MAP.pathX[1] && y === MAP.pathY[0]) tile = 17 + 1;
      else if (x === MAP.pathX[0] && y === MAP.pathY[1]) tile = 18 + 1;
      else if (x === MAP.pathX[1] && y === MAP.pathY[1]) tile = 19 + 1;
    } else {
      const plot = MAP.plots.find(([px, py, pw, ph]) => x >= px && x < px + pw && y >= py && y < py + ph);
      if (plot) {
        const [px, py, pw, ph] = plot;
        const n = y === py, s = y === py + ph - 1, w = x === px, e = x === px + pw - 1;
        if (n && w) tile = 24 + 1;
        else if (n && e) tile = 25 + 1;
        else if (s && w) tile = 26 + 1;
        else if (s && e) tile = 27 + 1;
        else if (n) tile = 20 + 1;
        else if (s) tile = 21 + 1;
        else if (w) tile = 22 + 1;
        else if (e) tile = 23 + 1;
      }
    }
    edges.push(tile);
  }
}

export default file.tilemap({
  width: MAP.w, height: MAP.h, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/farm-set")],
  layers: [
    { name: "ground", tileset: 0, cells: farm.value.tiles, palette: weights.map((_, tile) => tile + 1), z: 0 },
    { name: "edges", tileset: 0, cells: edges, z: 1 },
  ],
});
