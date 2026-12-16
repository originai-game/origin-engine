// The farm at dusk: a tilemap of grass, paths and plots of soil
// (base/tiles/farm-map), fences round the plots, the scarecrow, the yard's
// crates, trees of a texture each whose leaves og.Wind moves (og.Sprite.sway,
// trees/*.png.ogt) and wild flowers on the grass. Props come from loose PNGs
// the cook packs into one sheet (base/props/props). The map is world state:
// og.tilemap.setTile tills, waters and dries its cells (src/crops.ts).
import { og, math, defineResource, defineSystem, list, u32, type Entity, type World } from "@origingame/engine";
import { BUILDINGS, MAP, PROPS, TREES } from "./art.ts";
import { LAYER, TEX, must, rowOf, rowY } from "./state.ts";

/** The tiles of tiles/farm.ogt the game reads: grass, soil, watered soil and the path. */
export const TILE = { grass: [0, 1, 2, 3, 4], soil: 5, soilDark: 6, watered: 7, path: [8, 9, 10, 11] } as const;

type Opts = { shadow?: number; castShadow?: boolean; flipX?: boolean; glow?: number; layer?: number };

/** A prop of the packed sheet standing on its feet at (x, y), sorted by y. */
export function prop(world: World, name: keyof typeof PROPS, x: number, y: number, opts: Opts = {}, entityName?: string): Entity {
  // The same handles every call (og.load answers a path once loaded).
  const s = must(og.load.flipbook(world, "base/props/props"));
  const e = must(world.spawn({ ...(entityName ? { name: entityName } : {}), position: { x, y, z: 0 } }));
  must(world.insert(e, og.Sprite, { width: PROPS[name].w * TEX, height: PROPS[name].h * TEX, sortY: true, layer: LAYER.ground, ...opts }));
  must(world.insert(e, og.Flipbook, { sheet: s.sheet, clip: og.anim.clip(s, name), playing: false }));
  return e;
}

/** Show another prop of the sheet on a prop's entity (a crop growing). */
export function showProp(world: World, e: Entity, name: keyof typeof PROPS): void {
  const s = must(og.load.flipbook(world, "base/props/props"));
  must(world.set(e, og.Sprite, { width: PROPS[name].w * TEX, height: PROPS[name].h * TEX }));
  must(world.set(e, og.Flipbook, { clip: og.anim.clip(s, name) }));
}

/**
 * A tree standing on its feet at (x, y): a texture of its own, which the
 * cook cut into the parts og.Wind moves (its import settings' `sway`). In
 * still air it is its picture, as a prop of the sheet is.
 */
function tree(world: World, kind: keyof typeof TREES, x: number, y: number, name: string): void {
  const t = TREES[kind];
  const texture = must(og.load.texture(world, `base/trees/${kind}`));
  const e = must(world.spawn({ name, position: { x, y, z: 0 } }));
  must(world.insert(e, og.Sprite, { texture, width: t.w * TEX, height: t.h * TEX, anchor: t.anchor, sortY: true, shadow: 0.35, sway: 1 }));
  const trunk = must(world.spawn({ position: { x, y: y + 0.2, z: 0 } }));
  must(world.insert(trunk, og.Occluder2D, { width: 0.45, height: 0.35 }));
}

/** A homestead landmark standing at (x, y) in its own pixel-art texture. */
function building(world: World, kind: keyof typeof BUILDINGS, x: number, y: number, opts: { shadow?: number; sortY?: boolean; layer?: number } = {}, name?: string): Entity {
  const b = BUILDINGS[kind];
  const texture = must(og.load.texture(world, `base/buildings/${kind}`));
  const e = must(world.spawn({ ...(name ? { name } : {}), position: { x, y, z: 0 } }));
  must(world.insert(e, og.Sprite, { texture, width: b.w * TEX, height: b.h * TEX, anchor: b.anchor, sortY: opts.sortY ?? true, layer: opts.layer ?? LAYER.ground, ...(opts.shadow !== undefined ? { shadow: opts.shadow } : {}) }));
  return e;
}

/** The farm map's entity. */
export function farmMap(world: World): Entity {
  const farm = world.find("farm");
  if (farm === null) throw new Error("the farm map is not spawned");
  return farm;
}

/** The ground tile of map cell (x, y); -1 off the map or before the map is adopted. */
export function tileAt(world: World, x: number, y: number): number {
  return og.tilemap.getTile(world, farmMap(world), "ground", x, y);
}

/** The map cell under a world point. */
export function cellOf(world: World, p: { x: number; y: number }): { x: number; y: number } {
  const c = og.tilemap.cellAt(world, farmMap(world), { x: p.x, y: p.y, z: 0 });
  return { x: c.x, y: c.y };
}

/** Whether map cell (x, y) lies in a plot: only there does soil take a hoe. */
export function inPlot(x: number, y: number): boolean {
  return MAP.plots.some(([px, py, pw, ph]) => x >= px && x < px + pw && y >= py && y < py + ph);
}

/** The plots' cooked soil, read from the map once it is adopted. */
const Soil = defineResource("FarmSoil", { cells: list(u32(), 256) });

const plotCells = (): [number, number][] =>
  MAP.plots.flatMap(([px, py, pw, ph]) => Array.from({ length: pw * ph }, (_, i): [number, number] => [px + (i % pw), py + Math.floor(i / pw)]));

/** Once the map is adopted, the plots' soil is read. */
export const ReadSoil = defineSystem("ReadSoil", { reads: [og.Tilemap], writes: [Soil] }, (_q, _t, world) => {
  const soil = must(world.resource(Soil));
  if (soil.cells.length > 0 || tileAt(world, MAP.plots[0][0], MAP.plots[0][1]) < 0) return;
  soil.cells = plotCells().map(([x, y]) => tileAt(world, x, y));
});

/** Lay the plots' cooked soil again (before a restart: the map is the loaded one, edits and all). */
export function laySoil(world: World): void {
  const soil = must(world.resource(Soil));
  plotCells().forEach(([x, y], k) => {
    if (k < soil.cells.length) must(og.tilemap.setTile(world, { entity: farmMap(world), layer: "ground", x, y, tile: soil.cells[k]! }));
  });
  soil.cells = [];
}

export function startFarm(world: World): void {
  const map = must(og.load.tilemap(world, "base/tiles/farm-map"));
  const ground = must(world.spawn({ name: "farm", position: { x: 0, y: MAP.h, z: 0 } }));
  must(world.insert(ground, og.Tilemap, { map: map.map, layer: LAYER.map, collision: false }));

  // A fence round each plot, open where the path meets it.
  for (const [px, py, pw, ph] of MAP.plots) {
    const [x0, x1, top, bottom] = [px - 0.5, px + pw + 0.5, rowY(py) + 0.9, rowY(py + ph - 1) - 0.8];
    for (let x = x0 + 0.5; x < x1; x += 1) {
      prop(world, "fence_h", x, top, { castShadow: true });
      if (Math.abs(x - (px + 1.5)) > 0.6) prop(world, "fence_h", x, bottom, { castShadow: true });
    }
    for (let y = bottom + 0.5; y < top; y += 0.5) {
      const pathGate = py === 5 && Math.abs(y - 22.45) < 0.8;
      if (!(pathGate && px === 27)) prop(world, "fence_post", x0, y, { castShadow: true });
      if (!(pathGate && px === 8)) prop(world, "fence_post", x1, y, { castShadow: true });
    }
  }
  prop(world, "scarecrow", 33, rowY(8), { shadow: 0.3 }, "scarecrow");

  // Homestead landmarks: wooden farmhouse above the mailbox, merchant's seed stall, SE red barn and duck pond.
  building(world, "farmhouse", 29.8, 25.68, { shadow: 0.25 }, "farmhouse");
  building(world, "stall", 20.45, 21.35, { shadow: 0.25 }, "stall");
  building(world, "barn", 30.0, 5.2, { shadow: 0.25 }, "barn");
  building(world, "pond", 39.2, 6.6, { sortY: false, layer: LAYER.soil }, "pond");

  // Trees round the farm (tree-0 to tree-11), the sign and the yard's crates.
  const trees = [["tree", 4, 26], ["pine", 2, 21], ["tree", 19.5, 29], ["tree", 34.8, 26.8], ["pine", 42, 27], ["tree", 45, 20], ["pine", 44, 13], ["tree", 4, 13], ["pine", 6, 6], ["tree", 25.4, 6.0], ["pine", 40, 3], ["tree", 19.6, 15.2]] as const;
  trees.forEach(([k, x, y], i) => tree(world, k, x, y, `tree-${i}`));
  prop(world, "sign", 21.2, 14.2, { shadow: 0.25 });
  for (const [k, x, y] of [
    ["crate", 26.2, 15.6], ["barrel", 27.3, 15.8], ["hay", 29.6, 15.9], ["crate", 26.5, 14.9],
    ["hay", 26.4, 4.9], ["hay", 33.7, 5.3], ["barrel", 34.2, 6.0],
    ["rock", 36.3, 5.5], ["rock", 42.0, 7.6], ["bush_a", 41.8, 5.4], ["flowers_b", 36.7, 8.2],
  ] as const) prop(world, k, x, y, { shadow: 0.3, castShadow: true });

  // Wild flowers, bushes and stones on the grass, scattered by a seeded hash.
  const rnd = (s: number) => { const v = math.sin(s * 127.1) * 43758.5453; return v - Math.floor(v); };
  const wild = ["flowers_a", "flowers_b", "flowers_c", "bush_a", "bush_b", "rock", "stump", "flowers_a"] as const;
  const keepClear: ReadonlyArray<readonly [number, number, number, number]> = [
    [25.8, 33.8, 25.0, 30.0], // farmhouse
    [18.4, 22.0, 19.8, 24.8], // market stall & lamp
    [25.6, 34.8, 4.2, 10.6],  // barn & hay
    [35.4, 43.0, 4.0, 9.2],   // duck pond
    [24.0, 26.8, 19.6, 25.5], // well & mailbox
    [25.5, 30.5, 14.2, 16.8], // chest & crates
  ];
  for (let i = 0; i < 70; i++) {
    const x = 1 + rnd(i) * (MAP.w - 2);
    const y = 1 + rnd(i + 100) * (MAP.h - 2);
    const [c, r] = [Math.floor(x), rowOf(y)];
    const busy = (MAP.pathX as readonly number[]).includes(c)
      || (MAP.pathY as readonly number[]).includes(r)
      || MAP.plots.some(([px, py, pw, ph]) => c >= px - 1 && c <= px + pw && r >= py - 1 && r <= py + ph)
      || keepClear.some(([x0, x1, y0, y1]) => x >= x0 && x <= x1 && y >= y0 && y <= y1);
    if (!busy) prop(world, wild[i % wild.length]!, x, y, { flipX: i % 3 === 0 });
  }

  const cam = must(world.resource(og.Camera));
  cam.background = { r: 0.05, g: 0.06, b: 0.04 };
}

/** What the farm map holds now, for the tests. */
export function farmFacts(world: World) {
  if (world.find("farm") === null) return {};
  return { tile12_9: tileAt(world, 12, 9) };
}
