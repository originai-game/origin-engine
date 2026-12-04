import { file, ref } from "@origingame/engine/author";

// The level's tiles, read from the keyed flipbook's #sheet; the cook
// conforms them to 16 texels a tile (ArtPixels.unit at the level's map
// unit 1). Tile ids (art/tiles.ts):
//   0-15   moss earth, a bitmask16 terrain: the id is its N 1, E 2, S 4, W 8 mask
//   16-31  ruin stone, the same
//   32-34  bridge planks (a one-way layer), 35 a bridge post
//   36-37  brambles, 38-47 earth and stone fill
const mask16 = (base: number) => Object.fromEntries(Array.from({ length: 16 }, (_, m) => [String(m), base + m]));
const full = { collision: { kind: "full" } } as const;
// A plank's deck: the top quarter of its 64-pixel cell.
const deck = { collision: { kind: "rect", x: 0, y: 0, w: 64, h: 16 } } as const;

export default file.tileset({
  texture: ref("base/tiles/terrain#sheet"),
  tileWidth: 64,
  tileHeight: 64,
  columns: 8,
  rows: 6,
  filter: "nearest",
  tiles: {
    ...Object.fromEntries(Array.from({ length: 32 }, (_, i) => [String(i), full])),
    "32": deck,
    "33": deck,
    "34": deck,
    ...Object.fromEntries(Array.from({ length: 10 }, (_, i) => [String(38 + i), full])),
  },
  terrains: [
    { name: "earth", mode: "bitmask16", rules: mask16(0), default: 15, edgeFilled: true },
    { name: "stone", mode: "bitmask16", rules: mask16(16), default: 31, edgeFilled: true },
  ],
});
