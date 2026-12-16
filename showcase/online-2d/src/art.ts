// The art's measures: each prop's cell in base/props/props (texels), the
// trees' and buildings' textures, and the farm map's layout (content/tiles/farm-map.ts
// generates the same layout; content cannot import game code).
export const PROPS = {
  parsnip_0: { w: 10, h: 10 },
  parsnip_1: { w: 15, h: 14 },
  parsnip_2: { w: 18, h: 18 },
  tomato: { w: 16, h: 20 },
  pumpkin: { w: 20, h: 20 },
  cauliflower: { w: 20, h: 18 },
  wheat_a: { w: 19, h: 25 },
  wheat_b: { w: 20, h: 25 },
  sunflower: { w: 19, h: 32 },
  bush_a: { w: 26, h: 23 },
  bush_b: { w: 26, h: 23 },
  rock: { w: 18, h: 14 },
  stump: { w: 18, h: 15 },
  fence_h: { w: 18, h: 16 },
  fence_post: { w: 8, h: 19 },
  lamp: { w: 14, h: 36 },
  crate: { w: 20, h: 22 },
  barrel: { w: 15, h: 21 },
  chest: { w: 22, h: 21 },
  scarecrow: { w: 29, h: 34 },
  sign: { w: 15, h: 20 },
  mailbox: { w: 15, h: 23 },
  flowers_a: { w: 14, h: 11 },
  flowers_b: { w: 14, h: 11 },
  flowers_c: { w: 14, h: 11 },
  hay: { w: 24, h: 22 },
  well: { w: 32, h: 39 },
} as const;
// Each tree's texture in assets/trees/ (texels) and where it stands in it, from its bottom left.
export const TREES = {
  tree: { w: 36, h: 66, anchor: { x: 0.4848090, y: 0.0000000 } },
  pine: { w: 30, h: 56, anchor: { x: 0.4857143, y: 0.0000000 } },
} as const;
// Homestead landmarks in assets/buildings/ (texels) and their anchor from bottom left.
export const BUILDINGS = {
  farmhouse: { w: 86, h: 70, anchor: { x: 0.5, y: 0 } },
  barn: { w: 71, h: 78, anchor: { x: 0.5, y: 0 } },
  stall: { w: 46, h: 46, anchor: { x: 0.5, y: 0 } },
  pond: { w: 88, h: 53, anchor: { x: 0.5, y: 0.5 } },
} as const;
export const MAP = { w: 48, h: 30, pathX: [22, 23], pathY: [17, 18], plots: [[8, 5, 10, 8], [27, 5, 12, 8], [8, 21, 10, 6]] } as const;
