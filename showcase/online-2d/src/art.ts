// The art's measures: each prop's cell in base/props/props (texels), the
// trees' textures, and the farm map's layout (content/tiles/farm-map.ts
// generates the same layout; content cannot import game code).
export const PROPS = {
  parsnip_0: { w: 7, h: 7 },
  parsnip_1: { w: 15, h: 9 },
  parsnip_2: { w: 12, h: 13 },
  tomato: { w: 12, h: 15 },
  pumpkin: { w: 18, h: 16 },
  cauliflower: { w: 18, h: 14 },
  wheat_a: { w: 15, h: 22 },
  wheat_b: { w: 14, h: 23 },
  sunflower: { w: 16, h: 32 },
  bush_a: { w: 24, h: 16 },
  bush_b: { w: 24, h: 16 },
  rock: { w: 18, h: 13 },
  stump: { w: 16, h: 13 },
  fence_h: { w: 18, h: 15 },
  fence_post: { w: 7, h: 18 },
  lamp: { w: 14, h: 35 },
  crate: { w: 18, h: 17 },
  barrel: { w: 16, h: 19 },
  chest: { w: 18, h: 15 },
  scarecrow: { w: 20, h: 32 },
  sign: { w: 16, h: 18 },
  mailbox: { w: 14, h: 20 },
  flowers_a: { w: 13, h: 9 },
  flowers_b: { w: 16, h: 10 },
  flowers_c: { w: 13, h: 10 },
  hay: { w: 20, h: 14 },
  well: { w: 26, h: 29 },
} as const;
// Each tree's texture in assets/trees/ (texels) and where it stands in it, from its bottom left.
export const TREES = {
  tree: { w: 44, h: 61, anchor: { x: 0.5000000, y: 0.0163934 } },
  pine: { w: 31, h: 49, anchor: { x: 0.4838710, y: 0.0204082 } },
} as const;
export const MAP = { w: 48, h: 30, pathX: [22, 23], pathY: [17, 18], plots: [[8, 5, 10, 8], [27, 5, 12, 8], [8, 21, 10, 6]] } as const;
