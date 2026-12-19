// The field's work. A farmer's `work` press acts on the cell ahead of its
// feet, by what the map holds there (og.tilemap): rough soil is tilled with
// the hoe, tilled soil watered from the can, watered soil sown with the
// bag's first seeds, a ripe crop harvested into the bag. The hoe and the can
// are og.Ability entities: the hoe's swing locks it a moment, the can holds
// a few pours and the well refills it (src/yard.ts). A crop grows a stage at
// each dawn its cell was watered, and the cell dries; rain waters every
// tilled cell (og.WeatherState.wetness).
import { og, TableRow, defineComponent, defineResource, defineSystem, f32, u32, type Entity, type World } from "@origingame/engine";
import { MAP, PROPS } from "./art.ts";
import { Dawn } from "./daylight.ts";
import { TILE, cellOf, farmMap, inPlot, prop, showProp, tileAt } from "./farm.ts";
import { Farmer, aheadOf, farmerOf, toolOf } from "./farmers.ts";
import { firstSeeds, good, goodOf } from "./goods.ts";
import { VERB, seatOrders } from "./input.ts";
import { must, rowY } from "./state.ts";

/** A crop on a cell: the seeds it grew from and the watered dawns it has seen. */
const Crop = defineComponent("Crop", { x: u32(), y: u32(), seed: TableRow(), age: u32() });

/** The field's tally: what was tilled, watered, sown and harvested, and how wet the ground was last tick. */
export const Field = defineResource("FarmField", { tilled: u32(), watered: u32(), sown: u32(), harvested: u32(), rained: u32(), wet: f32() });

/** Ground this wet counts as watered by the rain. */
const SOAKED = 0.5;

const cropAt = (world: World, x: number, y: number): Entity | null => world.find(`crop-${x}-${y}`);
const tile = (world: World, x: number, y: number, t: number) => must(og.tilemap.setTile(world, { entity: farmMap(world), layer: "ground", x, y, tile: t }));

/** A crop's look at `age`: a sprout, a young plant, then its ripe art. */
function stage(world: World, seed: TableRow, age: number): keyof typeof PROPS {
  const g = goodOf(world, seed);
  return (age >= g.days ? goodOf(world, good(world, g.grows)).art : age * 2 >= g.days ? "parsnip_1" : "parsnip_0") as keyof typeof PROPS;
}

/** Sow `seed` on cell (x, y): a crop standing on it. */
function sow(world: World, x: number, y: number, seed: TableRow, age = 0): void {
  const e = prop(world, stage(world, seed, age), x + 0.5, rowY(y) - 0.35, { shadow: 0.2 }, `crop-${x}-${y}`);
  must(world.insert(e, Crop, { x, y, seed, age }));
}

const ripe = (world: World, e: Entity) => {
  const c = must(world.get(e, Crop));
  return c.age >= goodOf(world, c.seed).days;
};

/** The crops the farm opens with: the plots past their watered columns, some ripe, some growing. */
export function startCrops(world: World): void {
  const kinds = ["pumpkin", "cauliflower", "parsnip", "tomato", "wheat", "sunflower"] as const;
  MAP.plots.forEach(([px, py, pw, ph], plot) => {
    for (let r = 0; r < ph; r++) {
      for (let c = 3; c < pw; c++) {
        const kind = kinds[(plot * 2 + ((r * 7 + c * 3) % 4)) % kinds.length]!;
        const seed = good(world, `${kind}_seeds`);
        const days = goodOf(world, seed).days;
        sow(world, px + c, py + r, seed, (r + c) % 3 === 0 ? 0 : days);
      }
    }
  });
}

/** Read the same cell and task for the work button and for the press itself. */
export function workAhead(world: World, seat: number) {
  const farmer = farmerOf(world, seat);
  if (farmer === null || must(world.get(farmer, Farmer)).away) return;
  const { x, y } = cellOf(world, aheadOf(world, farmer));
  if (!inPlot(x, y)) return;
  const t = tileAt(world, x, y);
  const crop = cropAt(world, x, y);
  if (crop !== null && ripe(world, crop)) return { action: "harvest", farmer, x, y, crop } as const;
  if (t === TILE.soilDark && crop === null) return { action: "till", farmer, x, y } as const;
  if (t === TILE.soil) return { action: "water", farmer, x, y } as const;
  if (t === TILE.watered && crop === null) return { action: "sow", farmer, x, y } as const;
  if (crop !== null) return { action: "growing", farmer, x, y } as const;
}

function work(world: World, seat: number): void {
  const task = workAhead(world, seat);
  if (!task) return;
  const { farmer, x, y } = task;
  const field = must(world.resource(Field));
  if (task.action === "harvest") {
    const { crop } = task;
    const c = must(world.get(crop, Crop));
    const harvest = good(world, goodOf(world, c.seed).grows);
    if (!og.inventory.add(world, farmer, harvest, 1).ok) return;
    must(world.despawn(crop));
    tile(world, x, y, TILE.soilDark);
    field.harvested += 1;
    og.assert.reachable("a ripe crop is harvested", { seat, x, y });
    return;
  }
  if (task.action === "till") {
    const hoe = toolOf(world, seat, "hoe")!;
    if (!og.abilities.ready(world, hoe)) return;
    must(og.abilities.use(world, hoe));
    tile(world, x, y, TILE.soil);
    field.tilled += 1;
    og.assert.reachable("a cell is tilled", { seat, x, y });
    return;
  }
  if (task.action === "water") {
    const can = toolOf(world, seat, "can")!;
    if (!og.abilities.ready(world, can)) return;
    must(og.abilities.use(world, can));
    tile(world, x, y, TILE.watered);
    field.watered += 1;
    og.assert.reachable("a cell is watered", { seat, x, y });
    return;
  }
  if (task.action === "sow") {
    const seed = firstSeeds(world, farmer);
    if (seed === null) return;
    must(og.inventory.remove(world, farmer, seed, 1));
    sow(world, x, y, seed);
    field.sown += 1;
    og.assert.reachable("seeds are sown", { seat, x, y });
  }
}

/** Each seat's work presses, on the tick every peer applies them. */
export const Work = defineSystem(
  "Work",
  { reads: [og.Input, og.Gamepad], writes: [Field, og.AbilityUsed], access: { resources: [og.Lockstep], read: [Farmer, og.PlayerInput, og.Parent], write: [Crop, og.Tilemap, og.Ability, og.Stat, og.Container, og.ItemStack, og.Sprite, og.Flipbook, og.Transform] } },
  (_q, _t, world) => {
    for (const o of seatOrders(world, VERB.work)) work(world, o.player);
  },
);

/** At each dawn a watered crop grows a stage and its cell dries; rain waters every tilled cell. */
export const Grow = defineSystem(
  "Grow",
  { reads: [Dawn, og.WeatherState], writes: [Crop, Field], access: { write: [og.Tilemap, og.Sprite, og.Flipbook] } },
  (q, _t, world) => {
    const field = must(world.resource(Field));
    const wet = must(world.resource(og.WeatherState)).wetness;
    if (wet >= SOAKED && field.wet < SOAKED) {
      let soaked = 0;
      for (const [px, py, pw, ph] of MAP.plots) {
        for (let y = py; y < py + ph; y++) for (let x = px; x < px + pw; x++) {
          if (tileAt(world, x, y) === TILE.soil) {
            tile(world, x, y, TILE.watered);
            soaked += 1;
          }
        }
      }
      field.rained += 1;
      og.assert.reachable("rain waters the field", { soaked });
    }
    field.wet = wet;
    for (const _ of world.events(Dawn)) {
      for (const a of q.archetypes()) {
        for (let i = 0; i < a.count; i++) {
          const e = a.entity(i);
          const c = must(world.get(e, Crop));
          if (tileAt(world, c.x, c.y) !== TILE.watered) continue;
          if (!ripe(world, e)) {
            must(world.set(e, Crop, { age: c.age + 1 }));
            showProp(world, e, stage(world, c.seed, c.age + 1));
            og.assert.reachable("a watered crop grows at dawn");
          }
        }
      }
      for (const [px, py, pw, ph] of MAP.plots) {
        for (let y = py; y < py + ph; y++) for (let x = px; x < px + pw; x++) if (tileAt(world, x, y) === TILE.watered) tile(world, x, y, TILE.soil);
      }
    }
  },
);

export function cropFacts(world: World) {
  const f = must(world.resource(Field));
  const can = toolOf(world, 0, "can");
  return {
    tilled: f.tilled,
    watered: f.watered,
    sown: f.sown,
    harvested: f.harvested,
    rained: f.rained,
    pours0: can === null ? 0 : must(world.get(can, og.Ability)).charges,
  };
}
