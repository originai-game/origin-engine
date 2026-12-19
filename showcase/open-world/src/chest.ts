import { defineResource, defineSystem, Entity, og, u32, type World } from "@origingame/engine";
import { groundAt, type Settlement } from "./island.ts";
import { Satchel, relicRow } from "./relics.ts";
import { cottagePlot } from "./scenery.ts";
import { Relic } from "./schema/relics.ts";

const CHEST_SLOTS = 3;
/** The shards the keeper left in the chest. */
const CHEST_SHARDS = 4;
/** The shards lying in the hearth's cache (content/caches/ember.ts). */
const HEARTH_SHARDS = 30;
/** Shards a deposit puts in the chest, and a split takes off its stack. */
const DEPOSIT = 6;
const SPLIT = 3;
/** Two shards forge a sigil. */
const FORGE = { shards: 2, sigils: 1 };
/** The omens: five draws of the hearth's loot, never the charm (its weight is 0). */
const OMEN_DRAWS = 5;

/** The keeper's chest by the cottage, and what its commands did: moves and forgings refused, the last split, merge and omens. */
export const Chest = defineResource("Chest", {
  chest: Entity(),
  shards: u32(0),
  charm: u32(0),
  refused: u32(0),
  split: u32(0),
  merged: u32(0),
  omens: u32(0),
  omenSum: u32(0),
});

/** The keeper's chest stands before the cottage's door holding the keeper's charm and a few shards; using it stashes shards. */
export function startChest(world: World, settlement: Settlement): void {
  const plot = cottagePlot(settlement);
  const chest = world.resource(Chest);
  if (plot === null || !chest.ok) return;
  // Two metres out from the plot's front edge, toward the road.
  const dx = plot.front.x - plot.middle.x;
  const dz = plot.front.z - plot.middle.z;
  const reach = Math.hypot(dx, dz) || 1;
  const x = plot.front.x + (dx / reach) * 2;
  const z = plot.front.z + (dz / reach) * 2;
  const model = og.load.gltf(world, "base/models/chest");
  const spawned = world.spawn({ name: "keeper-chest", position: { x, y: groundAt(world, x, z), z }, quaternion: og.transform.face(plot.front, plot.middle) });
  if (!spawned.ok) throw new Error(spawned.reason);
  const e = spawned.value;
  if (model.ok) world.instantiate(model.value, { name: "keeper-chest/body", parent: e });
  world.insert(e, og.Collider, { shape: "box", size: { x: 0.94, y: 0.52, z: 0.49 }, offset: { x: 0, y: 0.26, z: 0 }, layers: 1 });
  world.insert(e, og.Container, { slots: CHEST_SLOTS, stack: "maxStack" });
  world.insert(e, og.Interactable, {});
  must(og.inventory.add(world, e, relicRow(world, "charm"), 1));
  must(og.inventory.add(world, e, relicRow(world, "shard"), CHEST_SHARDS));
  chest.value.chest = e;
}

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** The first slot of a container holding a row, or null. */
function slotOf(world: World, container: Entity, id: string): Entity | null {
  const row = relicRow(world, id);
  return og.inventory.slots(world, container).find((s) => {
    const stack = world.get(s, og.ItemStack);
    return stack.ok && stack.value.item === row && stack.value.count > 0;
  }) ?? null;
}

function chestAndSatchel(world: World) {
  const chest = world.resource(Chest);
  const satchel = world.resource(Satchel);
  if (!chest.ok || !satchel.ok || chest.value.chest === 0) return null;
  return { chest: chest.value.chest, satchel: satchel.value.satchel, c: chest.value };
}

/** The satchel's first shard stack, whole, into the chest: onto its shards, then into an empty slot. */
function stash(world: World): void {
  const at = chestAndSatchel(world);
  const slot = at === null ? null : slotOf(world, at.satchel, "shard");
  if (at === null || slot === null) return;
  const stack = must(world.get(slot, og.ItemStack));
  if (!og.inventory.move(world, slot, at.chest, stack.count).ok) at.c.refused += 1;
}

/** Two shards in the satchel forge a sigil there: refused, changing nothing, while there is no room for it. */
function forge(world: World): void {
  const at = chestAndSatchel(world);
  if (at === null) return;
  const desc = { inputs: [{ item: relicRow(world, "shard"), count: FORGE.shards }], outputs: [{ item: relicRow(world, "sigil"), count: FORGE.sigils }] };
  if (!og.inventory.craft(world, at.satchel, desc).ok) at.c.refused += 1;
}

/** The chest's actions, as the satchel panel and the probe run them. */
export const chestCommands = {
  // The keeper's charm into the satchel: refused, neither side changing, when no slot of the satchel takes it.
  take_charm(world: World) {
    const at = chestAndSatchel(world);
    const charm = at === null ? null : slotOf(world, at.chest, "charm");
    if (at === null || charm === null) return;
    if (!og.inventory.move(world, charm, at.satchel, 1).ok) at.c.refused += 1;
  },
  // Some shards from the satchel's first stack onto the chest's.
  deposit(world: World) {
    const at = chestAndSatchel(world);
    const slot = at === null ? null : slotOf(world, at.satchel, "shard");
    if (at === null || slot === null) return;
    if (!og.inventory.move(world, slot, at.chest, DEPOSIT).ok) at.c.refused += 1;
  },
  // The chest's shards split into its empty slot, then merged back.
  sort_chest(world: World) {
    const at = chestAndSatchel(world);
    const slot = at === null ? null : slotOf(world, at.chest, "shard");
    if (at === null || slot === null) return;
    const to = og.inventory.split(world, slot, SPLIT);
    if (!to.ok) {
      at.c.refused += 1;
      return;
    }
    at.c.split = must(world.get(to.value, og.ItemStack)).count;
    at.c.merged = must(og.inventory.merge(world, to.value, slot));
  },
  stash,
  forge,
  // Five draws of the hearth's loot on og.Rng: their count and sum are read as omens, nothing is added.
  omens(world: World) {
    const at = chestAndSatchel(world);
    if (at === null) return;
    const loot = og.inventory.roll(world, {
      rolls: OMEN_DRAWS,
      entries: [
        { item: relicRow(world, "shard"), weight: 3, min: 1, max: 10 },
        { item: relicRow(world, "sigil"), weight: 1, min: 2, max: 2 },
        { item: relicRow(world, "charm"), weight: 0, min: 1, max: 1 },
      ],
    });
    at.c.omens = loot.length;
    at.c.omenSum = loot.reduce((n, l) => n + l.count, 0);
    og.assert.always(loot.every((l) => l.item !== relicRow(world, "charm")), "a loot line of weight 0 is never drawn");
  },
};

/**
 * Using the chest stashes shards. Every tick: nothing is made or lost but by forging (the shards in the satchel and the
 * chest and two for each sigil are what was gathered and what the keeper left), the one charm is in one of them, no
 * stack is past its row's limit and every slot is its container's child.
 */
export const ChestKeeping = defineSystem(
  "ChestKeeping",
  { reads: [og.Interacted, Satchel, og.Parent], writes: [Chest, og.Container, og.ItemStack, og.ItemInstance], after: ["og.interact", "og.inventory", "RelicLedger"] },
  (_q, _time, world) => {
    const at = chestAndSatchel(world);
    const satchel = world.resource(Satchel);
    if (at === null || !satchel.ok) return;
    for (const used of world.events(og.Interacted)) if (used.target === at.chest) stash(world);
    const shard = relicRow(world, "shard");
    const charm = relicRow(world, "charm");
    at.c.shards = og.inventory.count(world, at.chest, shard);
    at.c.charm = og.inventory.count(world, at.chest, charm);
    const inSatchel = og.inventory.count(world, at.satchel, shard);
    const sigils = og.inventory.count(world, at.satchel, relicRow(world, "sigil"));
    og.assert.always(inSatchel + at.c.shards + FORGE.shards * sigils + satchel.value.lyingShards === HEARTH_SHARDS + CHEST_SHARDS, "shards are kept but by forging", {
      satchel: inSatchel,
      chest: at.c.shards,
      sigils,
      lying: satchel.value.lyingShards,
    });
    og.assert.always(at.c.charm + og.inventory.count(world, at.satchel, charm) === 1, "the keeper's charm is in the chest or the satchel");
    for (const container of [at.satchel, at.chest]) {
      for (const slot of og.inventory.slots(world, container)) {
        const stack = must(world.get(slot, og.ItemStack));
        const limit = stack.count > 0 ? must(og.table.get(world, stack.item, Relic)).maxStack : 0;
        og.assert.always(stack.count <= limit, "no stack past its relic's limit", { slot: stack.slot, count: stack.count, limit });
        og.assert.always(must(world.get(slot, og.Parent)).entity === container, "a slot is its container's child");
      }
    }
  },
);

export function chestFacts(world: World) {
  const chest = world.resource(Chest);
  const c = chest.ok ? chest.value : null;
  return {
    chestShards: c?.shards ?? 0,
    chestCharm: c?.charm ?? 0,
    refused: c?.refused ?? 0,
    split: c?.split ?? 0,
    merged: c?.merged ?? 0,
    omens: c?.omens ?? 0,
    omenSum: c?.omenSum ?? 0,
  };
}
