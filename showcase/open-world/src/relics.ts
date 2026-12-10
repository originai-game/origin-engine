import { defineResource, defineSystem, Entity, og, u32, type TableRow, type World } from "@origingame/engine";
import { groundAt } from "./island.ts";
import { Relic } from "./schema/relics.ts";
import { Wayshrine } from "./schema/shrines.ts";

export const RELICS = "base/tables/relics";
export const SHRINES = "base/tables/shrines";
const SATCHEL_SLOTS = 4;


/** What the explorer has gathered, what still lies in the hearth's cache, and how much of the island's caches has streamed in. */
export const Satchel = defineResource("Satchel", {
  satchel: Entity(),
  picked: u32(0),
  relics: u32(0),
  shards: u32(0),
  sigils: u32(0),
  hearthLying: u32(0),
  /** Of those, the shards. */
  lyingShards: u32(0),
  cellsLoaded: u32(0),
  cellLoads: u32(0),
});

/** A relic's row by its id in base/tables/relics. */
export function relicRow(world: World, id: string): TableRow {
  const row = og.table.row(world, RELICS, id);
  return row.ok ? row.value : (0 as TableRow);
}

/** How many of a relic the explorer's satchel holds. */
export function satchelCount(world: World, item: TableRow): number {
  const satchel = world.resource(Satchel);
  return satchel.ok && satchel.value.satchel !== 0 ? og.inventory.count(world, satchel.value.satchel, item) : 0;
}

/** The tables, the satchel and a cache by each wayshrine holding the relic that kindles it: far ones stream in as cells. */
export function startRelics(world: World): void {
  const relics = og.table.load(world, RELICS, Relic);
  if (!relics.ok) throw new Error(relics.reason);
  const shrines = og.table.load(world, SHRINES, Wayshrine);
  if (!shrines.ok) throw new Error(shrines.reason);

  const satchel = world.spawn({ name: "satchel" });
  if (!satchel.ok) throw new Error(satchel.reason);
  world.insert(satchel.value, og.Container, { slots: SATCHEL_SLOTS, stack: "maxStack" });
  const state = world.resource(Satchel);
  if (state.ok) state.value.satchel = satchel.value;

  const rows = og.table.rows(world, SHRINES);
  for (const row of rows.ok ? rows.value : []) {
    const shrine = og.table.get(world, row, Wayshrine);
    const relic = shrine.ok ? og.table.name(world, shrine.value.relic) : null;
    if (!shrine.ok || !relic?.ok) continue;
    const scene = og.load.scene(world, `base/caches/${relic.value.id}`);
    if (!scene.ok) throw new Error(scene.reason);
    const { cacheX: x, cacheZ: z, streamed } = shrine.value;
    const cache = world.spawn({ name: `cache-${relic.value.id}`, position: { x, y: groundAt(world, x, z), z } });
    if (!cache.ok) continue;
    if (streamed) {
      world.insert(cache.value, og.Volume, { size: { x: 6, y: 6, z: 6 } });
      world.insert(cache.value, og.StreamCell, { scene: scene.value, load: 24, unload: 34, persist: true });
    } else {
      const placed = world.instantiate(scene.value, { parent: cache.value });
      if (!placed.ok) throw new Error(placed.reason);
      tintCache(world, cache.value);
    }
  }
}

/** The explorer gathers what it walks over into the satchel, and anchors the caches' streaming. */
export function startGathering(world: World): void {
  const explorer = world.find("explorer");
  const satchel = world.find("satchel");
  if (explorer === null || satchel === null) return;
  world.insert(explorer, og.Collector, { container: satchel });
  world.insert(explorer, og.StreamAnchor, { maxSpeed: 11 });
}

export const RelicLedger = defineSystem(
  "RelicLedger",
  {
    reads: [og.PickedUp, og.CellEvent, og.ItemStack, og.Pickup],
    writes: [Satchel, og.Container, og.ItemStack, og.PointLight],
    // The ledger counts this tick's pickups once og.inventory has made them.
    after: ["og.inventory"],
  },
  (_q, _time, world) => {
    const satchel = world.resource(Satchel);
    if (!satchel.ok) return;
    const s = satchel.value;
    for (const cell of world.events(og.CellEvent)) {
      s.cellLoads += cell.loaded ? 1 : 0;
      s.cellsLoaded = cell.loaded ? s.cellsLoaded + 1 : Math.max(0, s.cellsLoaded - 1);
      og.assert.reachable("a relic cache streams in near the explorer");
      if (cell.loaded) tintCache(world, cell.cell);
    }
    const shard = relicRow(world, "shard");
    for (const picked of world.events(og.PickedUp)) {
      s.picked += picked.count;
      og.assert.reachable("the explorer gathers a relic", { count: picked.count });
    }
    s.shards = og.inventory.count(world, s.satchel, shard);
    s.sigils = og.inventory.count(world, s.satchel, relicRow(world, "sigil"));
    let relics = 0;
    for (const slot of og.inventory.slots(world, s.satchel)) {
      const stack = world.get(slot, og.ItemStack);
      if (!stack.ok || stack.value.count === 0) continue;
      const relic = og.table.get(world, stack.value.item, Relic);
      if (relic.ok && relic.value.maxStack === 1) relics += stack.value.count;
    }
    s.relics = relics;
    // What still lies in the hearth's cache: once nothing does, it was gathered whole.
    const hearth = world.find("cache-ember");
    s.hearthLying = 0;
    s.lyingShards = 0;
    // The cache's scene stands under it: its lanterns are the scene root's children.
    for (const lantern of (hearth === null ? [] : world.children(hearth)).flatMap((root) => world.children(root))) {
      const lying = world.get(lantern, og.ItemStack);
      if (!lying.ok || !world.get(lantern, og.Pickup).ok) continue;
      s.hearthLying += lying.value.count;
      if (lying.value.item === shard) s.lyingShards += lying.value.count;
    }
    og.assert.sometimes(s.picked > 0 && s.hearthLying === 0, "everything lying in the hearth's cache was gathered");
  },
);

/** A cache's lanterns glow in their relic's colour from base/tables/relics. */
function tintCache(world: World, cell: Entity): void {
  const cache = (world.nameOf(cell) ?? "").slice("cache-".length);
  for (const id of ["relic", "shard", "hoard"]) {
    const lantern = world.find(`${id}-${cache}`);
    const glow = world.find(`${id}-${cache}/glow`);
    const stack = lantern === null ? null : world.get(lantern, og.ItemStack);
    if (lantern === null || glow === null || !stack?.ok) continue;
    const relic = og.table.get(world, stack.value.item, Relic);
    if (relic.ok) world.set(glow, og.PointLight, { color: { r: relic.value.glow.r, g: relic.value.glow.g, b: relic.value.glow.b } });
  }
}

export function relicFacts(world: World) {
  const s = world.resource(Satchel);
  return {
    picked: s.ok ? s.value.picked : 0,
    relics: s.ok ? s.value.relics : 0,
    shards: s.ok ? s.value.shards : 0,
    sigils: s.ok ? s.value.sigils : 0,
    hearthLying: s.ok ? s.value.hearthLying : 0,
    cellsLoaded: s.ok ? s.value.cellsLoaded : 0,
    cellLoads: s.ok ? s.value.cellLoads : 0,
  };
}
