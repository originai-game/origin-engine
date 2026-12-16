import { file, ref } from "@origingame/engine/author";

// The level: 150 x 22 cells of one metre (map unit 1, so the cook conforms
// its tiles to 16 texels). Rows go down from the map's top-left corner; the
// game places that corner at y 22, so row r's top edge is at y 22 - r.
//
// Left to right: the meadow (a mound to hop), the bramble pit under a
// one-way bridge, a field with slimes, the ruins' stone step and ledge, the
// lava pool, the shrine (the checkpoint), the rubble heap and the guardian's
// arena, walled in by stone with its door at the foot of the wall.
//
// Earth and stone are bitmask16 terrain layers (cells 1 filled, 0 empty);
// the tile set picks each cell's edge tile. The bridge is a layer of its
// own on collision layer 2, which the hero's controller treats as one-way.
// The objects are the game's spawn points (src/level.ts), at the surface
// they stand on: x the cell's centre, y the cell's top (y up, negative).
const W = 150;
const H = 22;
const at = (x: number, y: number) => y * W + x;

const earth = new Uint8Array(W * H);
const stone = new Uint8Array(W * H);
const bridge = new Uint32Array(W * H);
const decor = new Uint32Array(W * H);

/** The earth's top row in each column (H: none). */
const surface = (x: number): number => {
  if (x < 2) return 6;
  if (x < 24) return 17;
  if (x < 30) return 15;
  if (x < 34) return 17;
  if (x < 46) return 20; // the pit floor
  if (x < 87) return 17;
  if (x < 97) return 20; // the lava pool's floor
  if (x < 141) return 17;
  return 5;
};
for (let x = 0; x < W; x++) for (let y = surface(x); y < H; y++) earth[at(x, y)] = 1;

const fillStone = (x0: number, x1: number, y0: number, y1: number) => {
  for (let x = x0; x <= x1; x++) for (let y = y0; y <= y1; y++) stone[at(x, y)] = 1;
};
fillStone(66, 71, 14, 16); // the ruins' low step, three metres up
fillStone(74, 80, 11, 12); // the high ledge, three more, over a gap to walk under
fillStone(83, 84, 14, 16); // a broken column on the field
fillStone(141, 149, 5, 16); // the arena's wall, on earth
for (let x = 141; x < W; x++) for (let y = 5; y <= 16; y++) earth[at(x, y)] = 0;

// The bridge over the pit, level with the ground either side: its ends, its
// planks, and a post under each end.
const TILE = { plankL: 32, plank: 33, plankR: 34, post: 35, bramble: 36 };
bridge[at(34, 17)] = TILE.plankL + 1;
for (let x = 35; x <= 44; x++) bridge[at(x, 17)] = TILE.plank + 1;
bridge[at(45, 17)] = TILE.plankR + 1;
for (const x of [34, 45]) for (const y of [18, 19]) decor[at(x, y)] = TILE.post + 1;
// The pits' back wall: stone fill behind the bramble pit and lower lava basin, no collision.
const back = new Uint32Array(W * H);
for (let x = 34; x <= 45; x++) for (let y = 17; y <= 19; y++) back[at(x, y)] = 44 + 1 + ((x * 3 + y) % 4);
for (let x = 87; x <= 96; x++) for (let y = 18; y <= 19; y++) back[at(x, y)] = 44 + 1 + ((x * 3 + y) % 4);
// Brambles along the pit floor (the game hurts whoever lands in them).
for (let x = 35; x <= 44; x++) decor[at(x, 19)] = TILE.bramble + 1 + (x % 2);

type Obj = { name: string; kind: string; x: number; row: number; properties?: Record<string, string> };
const objects: Obj[] = [
  { name: "hero", kind: "spawn", x: 6, row: 17 },
  // Slimes and how far each patrols either way.
  { name: "slime-1", kind: "slime", x: 54, row: 17, properties: { range: "5" } },
  { name: "slime-2", kind: "slime", x: 62, row: 17, properties: { range: "2.5" } },
  { name: "slime-3", kind: "slime", x: 77, row: 11, properties: { range: "2.5" } },
  // Embers to collect, a metre over the surface (on the ledges, over them).
  ...[10, 14, 18, 26, 28, 37, 40, 43, 50, 58].map((x, i) => ({ name: `ember-${i}`, kind: "ember", x, row: surface(x) - 1 })),
  { name: "ember-10", kind: "ember", x: 68.5, row: 13 },
  { name: "ember-11", kind: "ember", x: 77, row: 10 },
  { name: "ember-12", kind: "ember", x: 79, row: 10 },
  { name: "ember-13", kind: "ember", x: 91, row: 15 },
  // Wisps: glowing moths drifting about these points.
  { name: "wisp-1", kind: "wisp", x: 20, row: 12 },
  { name: "wisp-2", kind: "wisp", x: 41, row: 14 },
  { name: "wisp-3", kind: "wisp", x: 70, row: 8 },
  { name: "wisp-4", kind: "wisp", x: 82, row: 7 },
  { name: "wisp-5", kind: "wisp", x: 116, row: 11 },
  { name: "wisp-6", kind: "wisp", x: 134, row: 9 },
  // Lamps (each a light), the shrine and the guardian.
  ...[12, 49, 102, 113, 137].map((x, i) => ({ name: `lamp-${i}`, kind: "lamp", x, row: surface(x) })),
  { name: "shrine", kind: "shrine", x: 100, row: 17 },
  { name: "guardian", kind: "guardian", x: 128, row: 17 },
  // Scenery: [prop, x], standing on the surface.
  ...([
    ["signpost", 4], ["grass", 8], ["flower-bush", 16], ["stump", 21], ["grass", 25], ["redcaps", 28], ["ferns", 31],
    ["rocks", 47], ["grass", 52], ["glowcaps", 57], ["boulder", 60.5], ["ferns", 64], ["grass", 73],
    ["crate", 85.5], ["glowcaps", 98], ["ferns", 97.5], ["grass", 103],
    ["rocks", 108], ["fence", 110.5], ["grass", 118], ["redcaps", 122], ["flower-bush", 133], ["ferns", 139],
  ] as const).map(([prop, x], i) => ({ name: `prop-${i}`, kind: "prop", x, row: surface(Math.floor(x)), properties: { prop } })),
  // The bridge's planks, each a cell of the bridge layer and its tile, which crumble under a runner.
  ...Array.from({ length: 12 }, (_, i) => 34 + i).map((x) => ({
    name: `plank-${x}`, kind: "plank", x: x + 0.5, row: 17,
    properties: { x: String(x), y: "17", tile: String(bridge[at(x, 17)]! - 1) },
  })),
  // Ruin pillars on the stone.
  { name: "pillar-1", kind: "prop", x: 67, row: 14, properties: { prop: "pillar" } },
  { name: "pillar-2", kind: "prop", x: 79.5, row: 11, properties: { prop: "pillar" } },
];

// Varied interior earth, roots, stones and deeper subsoil (non-colliding overlay over strict interior cells).
const earthDetail = new Uint32Array(W * H);
for (let x = 0; x < W; x++) {
  const top = surface(x);
  for (let y = top + 1; y < H; y++) {
    if (earth[at(x, y)] !== 1) continue;
    const n = y === 0 || earth[at(x, y - 1)] === 1;
    const s = y === H - 1 || earth[at(x, y + 1)] === 1;
    const w = x === 0 || earth[at(x - 1, y)] === 1;
    const e = x === W - 1 || earth[at(x + 1, y)] === 1;
    if (!n || !s || !w || !e) continue;
    const depth = y - top;
    const r = (((x * 73856093) ^ (y * 19349663)) >>> 0) % 100;
    const tid =
      depth === 1
        ? (r < 42 ? 15 : r < 68 ? 38 : r < 82 ? 39 : r < 95 ? 40 : 41)
        : depth === 2
          ? (r < 30 ? 38 : r < 55 ? 39 : r < 72 ? 15 : r < 84 ? 41 : r < 94 ? 42 : 43)
          : (r < 55 ? 42 : r < 78 ? 38 : r < 90 ? 43 : 41);
    earthDetail[at(x, y)] = tid + 1;
  }
}

export default file.tilemap({
  width: W,
  height: H,
  tileWidth: 64,
  tileHeight: 64,
  unit: 1,
  tilesets: [ref("base/tiles/terrain-set")],
  layers: [
    { name: "pit-back", tileset: 0, cells: back, z: -1 },
    { name: "posts", tileset: 0, cells: decor.map((c) => (c === TILE.post + 1 ? c : 0)), z: 0 },
    { name: "earth", tileset: 0, cells: earth, terrain: "earth", collision: true, z: 1 },
    { name: "earth-detail", tileset: 0, cells: earthDetail, z: 2 },
    { name: "stone", tileset: 0, cells: stone, terrain: "stone", collision: true, z: 3 },
    { name: "bridge", tileset: 0, cells: bridge, collision: true, colliderLayers: 2, z: 4 },
    { name: "brambles", tileset: 0, cells: decor.map((c) => (c > TILE.post + 1 ? c : 0)), z: 5 },
  ],
  objects: objects.map((o) => ({ name: o.name, kind: o.kind, x: o.x, y: -o.row, ...(o.properties ? { properties: o.properties } : {}) })),
});
