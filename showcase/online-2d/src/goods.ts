// What the farmers carry and keep. Each farmer's bag is an og.Container
// (og.inventory: stacks of rows of the goods table, content/goods/goods.ts,
// read with og.table); coins are a row too, so a purse is a count. The
// farm chest in the yard is a container both farmers share (src/yard.ts).
import { og, defineComponent, defineSystem, u32, type Entity, type TableRow, type World } from "@origingame/engine";
import { Farmer, farmerOf, localSeat } from "./farmers.ts";
import { GoodRow } from "./schema/goods.ts";
import { VERB, seatOrders } from "./input.ts";
import { GOODS, SEATS, must } from "./state.ts";

/** Slots in a farmer's bag and in the farm chest. */
const BAG = 8;
const CHEST = 16;

/** What a farmer starts with. */
const KIT = [["coin", 20], ["parsnip_seeds", 6], ["wheat_seeds", 4]] as const;

/** A row of the goods table by id. */
export const good = (world: World, id: string): TableRow => must(og.table.row(world, GOODS, id));

/** A row's values. */
export const goodOf = (world: World, row: TableRow) => must(og.table.get(world, row, GoodRow));

export function startGoods(world: World): void {
  must(og.table.load(world, GOODS, GoodRow));
}

/** A farmer's bag, and whether its kit is in it yet (a bag given in a system fills on the next tick). */
const Bag = defineComponent("FarmBag", { packed: u32(), waiting: u32() });

export function addPacks(world: World, bag: Entity, quantity: number): boolean {
  const outputs = ["pumpkin_seeds", "sunflower_seeds"].map((id) => ({ item: good(world, id), count: 3 * quantity }));
  return og.inventory.craft(world, bag, { inputs: [], outputs }).ok;
}

/** Make an entity the farm chest. */
export function makeChest(world: World, chest: Entity): void {
  must(world.insert(chest, og.Container, { slots: CHEST, stack: "maxStack" }));
}

/** The coins in a container. */
export const coins = (world: World, holder: Entity): number => og.inventory.count(world, holder, good(world, "coin"));

/** The first seeds in a bag, slot by slot, or null. */
export function firstSeeds(world: World, bag: Entity): TableRow | null {
  for (const slot of og.inventory.slots(world, bag)) {
    const s = must(world.get(slot, og.ItemStack));
    if (s.count > 0 && goodOf(world, s.item).days > 0) return s.item;
  }
  return null;
}

/** Every crop stack in `from` moved into `to`: what fits goes, what does not stays. */
export function stowCrops(world: World, from: Entity, to: Entity): number {
  let moved = 0;
  for (const slot of og.inventory.slots(world, from)) {
    const s = must(world.get(slot, og.ItemStack));
    if (s.count === 0 || goodOf(world, s.item).worth === 0) continue;
    if (og.inventory.move(world, slot, to, s.count).ok) moved += s.count;
  }
  return moved;
}

/** A container's stacks with their names' string keys, for facts and the HUD. */
export function contents(world: World, holder: Entity): Array<{ item: TableRow; name: string; count: number }> {
  return og.inventory.slots(world, holder)
    .map((slot) => must(world.get(slot, og.ItemStack)))
    .filter((s) => s.count > 0)
    .map((s) => ({ item: s.item, name: goodOf(world, s.item).name, count: s.count }));
}

/** A farmer that joined gets its bag, then its kit, on every peer on the same ticks. */
export const PackBags = defineSystem(
  "PackBags",
  { access: { resources: [og.Lockstep], read: [Farmer], write: [og.Container, og.ItemStack, Bag] } },
  (_q, _t, world) => {
    const packs = seatOrders(world, VERB.pack);
    for (let seat = 0; seat < SEATS; seat++) {
      const f = farmerOf(world, seat);
      if (f === null) continue;
      const incoming = packs.filter((o) => o.player === seat && o.count > 0 && o.count <= 99).reduce((n, o) => n + o.count, 0);
      const bag = world.get(f, Bag);
      if (!bag.ok) {
        must(world.insert(f, og.Container, { slots: BAG, stack: "maxStack" }));
        must(world.insert(f, Bag, { waiting: incoming }));
        continue;
      }
      let waiting = bag.value.waiting + incoming;
      if (!bag.value.packed && og.inventory.slots(world, f).length > 0) {
        for (const [id, n] of KIT) must(og.inventory.add(world, f, good(world, id), n));
        must(world.set(f, Bag, { packed: 1 }));
      }
      while (waiting > 0 && addPacks(world, f, 1)) waiting--;
      if (waiting !== bag.value.waiting) must(world.set(f, Bag, { waiting }));
    }
  },
);

/** An order's reward lands in the bag of the seat it came from. */
export const Gifts = defineSystem(
  "Gifts",
  { access: { resources: [og.Lockstep], write: [og.Container, og.ItemStack] } },
  (_q, _t, world) => {
    for (const o of seatOrders(world, VERB.gift)) {
      const f = farmerOf(world, o.player);
      if (f !== null && o.item !== null && o.player < SEATS) must(og.inventory.add(world, f, o.item, o.count));
    }
  },
);

export function goodsFacts(world: World) {
  const out: Record<string, number> = {};
  for (let seat = 0; seat < SEATS; seat++) {
    const f = farmerOf(world, seat);
    if (f === null || !world.has(f, og.Container)) continue;
    const held = contents(world, f);
    out[`coins${seat}`] = coins(world, f);
    out[`seeds${seat}`] = held.filter((s) => goodOf(world, s.item).days > 0).reduce((n, s) => n + s.count, 0);
    out[`crops${seat}`] = held.filter((s) => goodOf(world, s.item).worth > 0).reduce((n, s) => n + s.count, 0);
  }
  out.localSeeds = out[`seeds${localSeat(world)}`] ?? 0;
  const chest = world.find("chest");
  if (chest !== null && world.has(chest, og.Container)) out.chest = contents(world, chest).reduce((n, s) => n + s.count, 0);
  return out;
}
