import { file, procgen, ref } from "@origingame/engine/author";

// The overlapping wave function collapse model: a 64 × 48 map whose every
// 3 × 3 window appears in this 8 × 8 sample (or its mirror), so it looks
// locally like it: walled rooms with corridors. Solved in 16-cell chunks,
// each fitting the ones before it. Values are the tileset's tiles + 1.
const sample = new Uint32Array([
  1, 1, 1, 1, 1, 1, 1, 1,
  1, 2, 2, 2, 1, 1, 1, 1,
  1, 2, 2, 2, 3, 3, 3, 1,
  1, 2, 2, 2, 1, 1, 3, 1,
  1, 1, 1, 1, 1, 1, 3, 1,
  1, 1, 2, 2, 2, 2, 2, 1,
  1, 1, 2, 2, 2, 2, 2, 1,
  1, 1, 1, 1, 1, 1, 1, 1,
]);
const map = procgen.wfcOverlap({ seed: 7, sample, sampleWidth: 8, sampleHeight: 8, n: 3, symmetry: 2, periodicSample: true, width: 64, height: 48, chunk: 16 });
if (!map.ok) throw new Error(map.reason);

export default file.tilemap({
  width: 64, height: 48, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "ground", tileset: 0, cells: map.value.values, collision: true }],
});
