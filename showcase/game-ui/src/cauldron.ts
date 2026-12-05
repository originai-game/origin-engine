// The healer's cauldron by the well: a three-slot container the wayfarer
// fills from the satchel and brews in, by the recipes of base/kit/recipes
// (rows that name rows of base/kit/items). The probe's commands are the
// satchel's actions: put, take, split, brew, roll the guardian's loot, and
// edit the recipes live. Every tick the Check system holds the two
// containers to their rows' limits and records when the last Strike was
// pressed within its tick.
import { og, defineComponent, defineResource, defineSystem, f32, u32, TableRow, type Entity, type Result, type World } from "@origingame/engine";
import { ItemRow, RecipeRow } from "./schema/items.ts";

function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** The recipe a cauldron brews: a row of base/kit/recipes. */
export const Brew = defineComponent("Brew", { recipe: TableRow() });

/** What the game read back: the satchel's actions' answers and the recipes as read. */
const Ledger = defineResource("CauldronLedger", {
  refused: u32(),
  split: u32(),
  merged: u32(),
  brewed: u32(),
  rolled: u32(),
  rollSum: u32(),
  rollKeys: u32(),
  reloads: u32(),
  sameHandle: u32(),
  refusals: u32(),
  refusedField: u32(),
  missing: u32(),
  strikes: u32(),
  strikeAt: f32(),
});

const item = (world: World, id: string) => must(og.table.row(world, "base/kit/items", id));
const recipe = (world: World, id: string) => must(og.table.row(world, "base/kit/recipes", id));
const stackOf = (world: World, slot: Entity) => must(world.get(slot, og.ItemStack));
/** The first slot of `container` holding `row`, or null. */
const slotOf = (world: World, container: Entity, row: string) =>
  og.inventory.slots(world, container).find((s) => stackOf(world, s).item === item(world, row)) ?? null;

const Check = defineSystem("CauldronCheck", { reads: [og.Container, og.ItemStack, og.Parent, Brew], writes: [Ledger] }, (_q, time, world) => {
  const l = must(world.resource(Ledger));
  l.missing = og.table.missing(world).length;
  const strike = og.input.action(world, "kit.attack");
  if (strike?.justPressed) {
    l.strikes += 1;
    l.strikeAt = strike.pressedAt;
    og.assert.always(Math.abs(strike.pressedAt) <= time.dt, "a press lies within a tick of its tick", { at: strike.pressedAt });
  }
  for (const name of ["kit-player", "cauldron"]) {
    const c = world.find(name);
    if (c === null) continue;
    for (const s of og.inventory.slots(world, c)) {
      const st = stackOf(world, s);
      const limit = st.count > 0 ? must(og.table.get(world, st.item, ItemRow)).maxStack : 0;
      og.assert.always(st.count <= limit, "no stack past its row's limit", { container: name, slot: st.slot, count: st.count, limit });
      og.assert.always(must(world.get(s, og.Parent)).entity === c, "a slot is its container's child", { container: name });
    }
  }
});

/** The recipes with their ids in another order and the tonic needing three herbs; `drop` leaves the tonic out. */
function edited(world: World, drop: boolean) {
  const herb = item(world, "herb"), elixir = item(world, "elixir");
  return {
    rows: [
      { id: "poultice", values: { name: "kit.rpg.recipe.poultice", input: herb, uses: 3, output: elixir, count: 2 } },
      ...(drop ? [] : [{ id: "tonic", values: { name: "kit.rpg.recipe.tonic", input: herb, uses: 3, output: elixir, count: 1 } }]),
    ],
  };
}

export const cauldron = {
  resources: [Ledger],
  systems: [Check],
  start(world: World) {
    must(og.table.load(world, "base/kit/recipes", RecipeRow));
    // Beside the healer by the well: two of its three slots hold bread and the ember.
    const pot = must(world.spawn({ name: "cauldron", position: { x: 1.4, y: 0.4, z: 0.9 } }));
    must(world.insert(pot, og.Container, { slots: 3, stack: "maxStack" }));
    must(world.insert(pot, Brew, { recipe: recipe(world, "tonic") }));
    must(og.inventory.add(world, pot, item(world, "bread"), 2));
    must(og.inventory.add(world, pot, item(world, "ember"), 1));
  },
  commands: {
    // `n` of the satchel's first stack of `row` into the cauldron: all of them or, with no room, none.
    cauldron_put: (world: World, args: readonly string[]) => {
      const from = slotOf(world, world.find("kit-player")!, args[0] ?? "");
      if (from === null) return;
      if (!og.inventory.move(world, from, world.find("cauldron")!, Number(args[1] ?? 1)).ok) must(world.resource(Ledger)).refused += 1;
    },
    // The cauldron's stack of `row`, whole, into the satchel.
    cauldron_take: (world: World, args: readonly string[]) => {
      const from = slotOf(world, world.find("cauldron")!, args[0] ?? "");
      if (from === null) return;
      if (!og.inventory.move(world, from, world.find("kit-player")!, stackOf(world, from).count).ok) must(world.resource(Ledger)).refused += 1;
    },
    // `n` split off the satchel's stack of `row` into a free slot, then merged back.
    satchel_split: (world: World, args: readonly string[]) => {
      const from = slotOf(world, world.find("kit-player")!, args[0] ?? "");
      if (from === null) return;
      const l = must(world.resource(Ledger));
      const to = must(og.inventory.split(world, from, Number(args[1] ?? 1)));
      l.split = stackOf(world, to).count;
      l.merged = must(og.inventory.merge(world, to, from));
    },
    // The cauldron's recipe, read through its handle across both tables: refused while no slot takes what it makes.
    cauldron_brew: (world: World) => {
      const pot = world.find("cauldron")!;
      const r = must(og.table.get(world, must(world.get(pot, Brew)).recipe, RecipeRow));
      const made = og.inventory.craft(world, pot, { inputs: [{ item: r.input, count: r.uses }], outputs: [{ item: r.output, count: r.count }] });
      const l = must(world.resource(Ledger));
      if (made.ok) l.brewed += 1;
      else l.refused += 1;
    },
    // Five draws of the guardian's loot table on og.Rng, recorded, nothing added; the key's weight is zero.
    loot_roll: (world: World) => {
      const loot = og.inventory.roll(world, {
        rolls: 5,
        entries: [
          { item: item(world, "herb"), weight: 3, min: 1, max: 3 },
          { item: item(world, "bread"), weight: 1, min: 2, max: 2 },
          { item: item(world, "key"), weight: 0, min: 1, max: 1 },
        ],
      });
      const l = must(world.resource(Ledger));
      l.rolled = loot.length;
      l.rollSum = loot.reduce((n, d) => n + d.count, 0);
      l.rollKeys = loot.filter((d) => d.item === item(world, "key")).length;
    },
    // A live edit of the recipes: the same ids reordered, the tonic dearer; the cauldron's handle still names the tonic.
    recipes_edit: (world: World) => {
      const before = recipe(world, "tonic");
      must(og.table.replace(world, "base/kit/recipes", edited(world, false), RecipeRow));
      const l = must(world.resource(Ledger));
      l.sameHandle = recipe(world, "tonic") === before ? 1 : 0;
      l.reloads += 1;
    },
    // A word in a number field: refused whole, naming the field; the recipes loaded before stay.
    recipes_bad: (world: World) => {
      const r = og.table.replace(world, "base/kit/recipes", { rows: [{ id: "tonic", values: { uses: "many" } }] }, RecipeRow);
      const l = must(world.resource(Ledger));
      if (!r.ok) {
        l.refusals += 1;
        l.refusedField = r.reason.includes("uses") ? 1 : 0;
      }
    },
    // The tonic's row gone: the cauldron's handle is what og.table.missing lists.
    recipes_drop: (world: World) => {
      must(og.table.replace(world, "base/kit/recipes", edited(world, true), RecipeRow));
    },
  },
  facts(world: World) {
    const l = world.resource(Ledger);
    const pot = world.find("cauldron");
    const hero = world.find("kit-player");
    if (!l.ok || pot === null || hero === null) return {};
    const v = l.value;
    const count = (c: Entity, row: string) => og.inventory.count(world, c, item(world, row));
    const brew = og.table.get(world, must(world.get(pot, Brew)).recipe, RecipeRow);
    return {
      potBread: count(pot, "bread"), potEmber: count(pot, "ember"), potHerb: count(pot, "herb"), potElixir: count(pot, "elixir"),
      bagBread: count(hero, "bread"), bagHerb: count(hero, "herb"), bagElixir: count(hero, "elixir"), bagEmber: count(hero, "ember"), bagLantern: count(hero, "lantern"),
      refused: v.refused, split: v.split, merged: v.merged, brewed: v.brewed,
      rolled: v.rolled, rollSum: v.rollSum, rollKeys: v.rollKeys,
      reloads: v.reloads, sameHandle: v.sameHandle, refusals: v.refusals, refusedField: v.refusedField, missing: v.missing,
      // The brew read through its handle, and its input row's limit two tables away.
      brewUses: brew.ok ? brew.value.uses : 0,
      brewInputStack: brew.ok ? must(og.table.get(world, brew.value.input, ItemRow)).maxStack : 0,
      brewName: brew.ok ? og.i18n.t(world, brew.value.name) : "",
      strikes: v.strikes, strikeAt: v.strikeAt,
    };
  },
};
