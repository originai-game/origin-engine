// Three encounters on one set of rules: hold a yard, clear a crypt, see a cart
// home. Each is its walls, its places, its waves and its goals; who spawns
// where and when, who wins and who comes back is og.systems.encounter's.
import { defineResource, Navigation, og, type AnyComponent, type Entity, type Value, type World } from "@origingame/engine";
import { bake, Breed, hero, loot, must, Prey, raise, type Level } from "./kit.ts";

/** An entity that is one record. */
function put<C extends AnyComponent>(world: World, component: C, value: Partial<Value<C>>, x = 0, z = 0): Entity {
  const e = must(world.spawn({ position: { x, y: 0, z } }));
  must(world.insert(e, component, value));
  return e;
}
function kinds(world: World) {
  const kind = (value: Partial<Value<typeof og.EncounterKind>>, breed: Partial<Value<typeof Breed>>) => {
    const e = put(world, og.EncounterKind, value);
    must(world.insert(e, Breed, breed));
    return e;
  };
  return {
    raider: kind({ cost: 1, weight: 3 }, { health: 24, speed: 3.4, damage: 4 }),
    brute: kind({ cost: 4, weight: 1, fromWave: 1, maxAlive: 3, radius: 0.6, height: 2.2 }, { health: 110, speed: 2.2, damage: 12 }),
  };
}
/** A respawn point at each `respawn` row of a table of spots, in its order. */
function respawns(world: World, table: string, save: string): void {
  must(og.table.rows(world, table)).filter((row) => must(og.table.get(world, row, og.Spot)).kind === "respawn")
    .forEach((spot, order) => put(world, og.RespawnPoint, { spot, order, save: order ? "" : save }));
}
const spot = (world: World, table: string, id: string) => must(og.table.row(world, table, id));
function encounter(world: World, value: Partial<Value<typeof og.Encounter>>, spawns: Partial<Value<typeof og.EncounterSpawns>>): Entity {
  const e = must(world.spawn({ name: "encounter", bare: true }));
  must(world.insert(e, og.Encounter, value));
  must(world.insert(e, og.EncounterSpawns, spawns));
  return e;
}

const LEVELS: Readonly<Record<"yard" | "crypt" | "escort", Level>> = {
  yard: { half: 30, walls: [[-7, -10, 10, 1], [7, -10, 10, 1], [0, 10, 24, 1], [-12, -6, 1, 9], [-12, 6, 1, 9], [12, -6, 1, 9], [12, 6, 1, 9]] },
  crypt: { half: 20, walls: [[0, -15.5, 40, 1], [0, 15.5, 40, 1], [-19.5, 0, 1, 30], [19.5, 0, 1, 30], [-6, -9, 1, 12], [-6, 9, 1, 12], [6, -4, 1, 22], [6, 13.5, 1, 3], [12, 0, 6, 1]] },
  escort: { half: 50, walls: [-40, -30, -20, -10, 0, 10, 20, 30, 40].flatMap((x) => { const out = x % 20 ? 3 : 0; return [[x, -8 - out, 5, 3], [x + 5, 8 + out, 5, 3]] as const; }) },
};
export const Navs = defineResource("Navs", { yard: Navigation(), crypt: Navigation(), escort: Navigation() });
export function prepare(world: World): void {
  const { yard, crypt, escort } = LEVELS;
  Object.assign(must(world.resource(Navs)), { yard: bake(world, yard), crypt: bake(world, crypt), escort: bake(world, escort) });
}

/** Hold the yard for 45 seconds: raiders gather outside its three gates, and press less on a hero who bleeds. */
function yard(world: World, nav: Navigation): void {
  hero(world, 0, 0);
  respawns(world, "base/yard", "yard");
  const { raider, brute } = kinds(world);
  const e = encounter(world, {
    waves: [put(world, og.EncounterWave, { kinds: [raider], budget: 6, group: 3, everyTicks: 90 }), put(world, og.EncounterWave, { kinds: [raider, brute], budget: 6, income: 0.8, incomeTicks: 900, group: 3, everyTicks: 150, restTicks: 180, nextAtAlive: 4 })],
    endless: true, growth: 1.2, maxAlive: 24, strandedTicks: 600,
  }, { table: "base/yard", place: "spawn", nav, minDistance: 12, sight: 40 });
  must(world.insert(e, og.EncounterPacing, { missingHealth: 0.6, recentHurt: 0.8, killRate: -0.2, eager: 1.4, calm: 0.4, restAt: 0.9, resumeAt: 0.5 }));
  put(world, og.Goal, { kind: "hold", encounter: e, spot: spot(world, "base/yard", "yard"), ticks: 2700, decay: 1 });
}

/** Clear the crypt's three rooms, find the key, then leave by the stair: a quest of og.story's that counts along. */
function crypt(world: World, nav: Navigation): void {
  hero(world, -14, 0);
  respawns(world, "base/crypt", "crypt");
  const { raider, brute } = kinds(world);
  const e = encounter(world, {
    waves: [6, 10, 16].map((budget) => put(world, og.EncounterWave, { kinds: [raider, brute], budget, group: 4, everyTicks: 45, restTicks: 60, nextAtAlive: 1 })), strandedTicks: 600,
  }, { table: "base/crypt", place: "spawn", nav, minDistance: 6, sight: 30 });
  const quest = "crypt", item = spot(world, "base/items", "key");
  must(og.story.startQuest(world, quest));
  const clear = put(world, og.Goal, { kind: "eliminate", encounter: e, quest, step: "dead" });
  const key = put(world, og.Goal, { kind: "collect", encounter: e, after: clear, item, target: 1, quest, step: "key" });
  put(world, og.Goal, { kind: "reach", encounter: e, after: key, spot: spot(world, "base/crypt", "stair"), quest, step: "stair" });
  loot(world, item, 14, 7);
}

/** See the cart to the far side: they come out of the ground cover on every hand, wherever the road has got to. */
function escort(world: World, nav: Navigation): void {
  hero(world, -44, 2);
  put(world, og.RespawnPoint, { save: "escort", size: { x: 6, y: 2, z: 10 } }, -44, 0);
  for (const x of [-15, 15]) put(world, og.RespawnPoint, { order: 1 + (x > 0 ? 1 : 0), size: { x: 4, y: 2, z: 10 } }, x, 0);
  const cart = must(world.spawn({ name: "cart", position: { x: -42, y: 0, z: 0 } }));
  must(world.insert(cart, og.Health, { value: 300, max: 300 }));
  must(world.insert(cart, og.NavAgent, { nav, target: { x: 44, y: 0, z: 0 }, seeking: true, speed: 1.6 }));
  must(world.insert(cart, Prey, {}));
  const { raider, brute } = kinds(world);
  const e = encounter(world, {
    waves: [put(world, og.EncounterWave, { kinds: [raider, brute], budget: 3, income: 0.35, incomeTicks: 36000, group: 3, everyTicks: 200, restTicks: 120 })], maxAlive: 14, strandedTicks: 600,
  }, { nav, minDistance: 10, maxDistance: 24, sight: 18 });
  put(world, og.Goal, { kind: "escort", encounter: e, subject: cart, size: { x: 6, y: 2, z: 10 } }, 43, 0);
}

const MODES = { yard, crypt, escort };
export type Mode = keyof typeof MODES;
export const isMode = (name: string | undefined): name is Mode => name !== undefined && name in MODES;
export function start(world: World, mode: Mode): void {
  raise(world, LEVELS[mode]);
  MODES[mode](world, must(world.resource(Navs))[mode]);
}
