import { file, procgen, ref } from "@origingame/engine/author";

// A road network by wave function collapse: a grass tile and a straight
// road tile that also comes turned, so every road edge meets a road edge.
// Each cell's tile (0 grass, 1 road) and its turn pick one of three tiles.
const tiles = [
  { weight: 4, up: 0, right: 0, down: 0, left: 0, rotations: false },
  { weight: 1, up: 1, right: 0, down: 1, left: 0, rotations: true },
];
const roads = procgen.wfc({ seed: 6, width: 24, height: 16, tiles });
if (!roads.ok) throw new Error(roads.reason);
const { tiles: picked, rotations } = roads.value;

export default file.tilemap({
  width: 24, height: 16, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "ground", tileset: 0, cells: Array.from(picked, (tile, i) => tile === 0 ? 1 : rotations[i] % 2 === 0 ? 2 : 3) }],
});
