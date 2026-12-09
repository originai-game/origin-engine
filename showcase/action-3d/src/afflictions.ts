// What weighs on the knight and what wards him: statuses (og.Status) whose
// modifiers (og.Modifier) move his armour and speed (og.Stat). A cinder sets
// him burning (stacks to three, -2 armour a stack); the overhead's landing
// rattles him (refreshed, half his speed); a draught or a parry wards him (the
// strongest ward holds, its strength in armour). Armour blunts a cinder.
// Commands put each on him for the probe and scripts. While he burns, flames
// lick about him.
import { defineResource, defineSystem, f32, og, u32, type CommandDesc, type CommandHandler, type Entity, type Status, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** The knight's stats and what the statuses do to them. */
export const VIGOUR = { armour: 10, speed: 4, greaves: 1, burnArmour: -2, burnStacks: 3, burnTicks: 180, burnPeriod: 30, rattleTicks: 60, rattleSlow: -0.5, rattleReach: 3, parryWard: 8, parryWardTicks: 240 } as const;

/** The statuses on the knight as the stats must read them, for the HUD and tests. */
export const Afflictions = defineResource("Afflictions", { burnStacks: u32(0), rattled: u32(0), rattles: u32(0), ward: f32(0), armour: f32(0), speed: f32(0) });

const stat = (world: World, name: string) => world.find(`knight/${name}`)!;

export function startAfflictions(world: World): void {
  const k = world.find("knight")!;
  for (const [name, base] of [["armour", VIGOUR.armour], ["speed", VIGOUR.speed]] as const) {
    const e = must(world.spawn({ name: `knight/${name}`, parent: k, bare: true }));
    must(world.insert(e, og.Stat, { base }));
  }
  // The greaves: a lasting +1 speed, with no status to end it.
  const greaves = must(world.spawn({ name: "knight/greaves", parent: k, bare: true }));
  must(world.insert(greaves, og.Modifier, { stat: stat(world, "speed"), op: "add", amount: VIGOUR.greaves }));
}

/** Put a status on `target`, with a modifier of the knight's `stat` when it is the knight. */
function afflict(world: World, target: Entity, status: Partial<Status>, modifier?: { stat: string; op: "add" | "percent"; amount: number }): void {
  const s = must(world.spawn({ parent: target, bare: true }));
  must(world.insert(s, og.Status, { stacks: 1, ...status }));
  if (modifier === undefined || target !== world.find("knight")) return;
  const m = must(world.spawn({ parent: s, bare: true }));
  must(world.insert(m, og.Modifier, { stat: stat(world, modifier.stat), op: modifier.op, amount: modifier.amount }));
}

/** Set `target` burning: a stack more (three at most), each biting every half second. */
export function ignite(world: World, target: Entity): void {
  afflict(world, target, { kind: "burning", stacking: "stack", maxStacks: VIGOUR.burnStacks, ticks: VIGOUR.burnTicks, periodTicks: VIGOUR.burnPeriod }, { stat: "armour", op: "add", amount: VIGOUR.burnArmour });
}

/** Rattle the knight: half speed for a second, refreshed by the next. */
export function rattle(world: World): void {
  must(world.resource(Afflictions)).rattles += 1;
  afflict(world, world.find("knight")!, { kind: "rattled", stacking: "refresh", ticks: VIGOUR.rattleTicks }, { stat: "speed", op: "percent", amount: VIGOUR.rattleSlow });
}

/** Ward the knight: `strength` armour for `ticks` (0 for good), unless a stronger ward holds. */
export function ward(world: World, strength: number, ticks: number): void {
  afflict(world, world.find("knight")!, { kind: "ward", stacking: "strongest", strength, ticks }, { stat: "armour", op: "add", amount: strength });
}

/** The knight's armour now. */
export function armour(world: World): number {
  return og.abilities.statValue(world, stat(world, "armour"), VIGOUR.armour);
}

/** The knight's running speed now (m/s). */
export function speed(world: World): number {
  return og.abilities.statValue(world, stat(world, "speed"), VIGOUR.speed + VIGOUR.greaves);
}

export const Vigour = defineSystem(
  "Vigour",
  { reads: [og.Status, og.Stat, og.Modifier, og.Parent, og.Parried], writes: [Afflictions, og.Status, og.Modifier, og.Parent, og.Vfx, og.Transform], after: ["RevenantBrain"] },
  (_q, _time, world) => {
    const a = must(world.resource(Afflictions));
    const k = world.find("knight");
    if (k === null) return;
    for (const p of world.events(og.Parried)) if (p.target === k) ward(world, VIGOUR.parryWard, VIGOUR.parryWardTicks);
    const on = new Map(og.abilities.statuses(world, k).map((s) => [s.kind, s]));
    a.burnStacks = on.get("burning")?.stacks ?? 0;
    const flames = world.find("knight/flames");
    if (a.burnStacks > 0 && flames === null) {
      const f = must(world.spawn({ name: "knight/flames", parent: k, position: { x: 0, y: 0.9, z: 0 } }));
      must(world.insert(f, og.Vfx, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/campfire")), scale: 0.4, seed: world.tick, startTick: world.tick, despawn: false }));
    } else if (a.burnStacks === 0 && flames !== null) must(world.despawn(flames));
    a.rattled = on.has("rattled") ? 1 : 0;
    a.ward = on.get("ward")?.strength ?? 0;
    a.armour = armour(world);
    a.speed = speed(world);
    og.assert.always(a.burnStacks <= VIGOUR.burnStacks, "a burn stacks to three at most", { stacks: a.burnStacks });
    // The stats as the statuses on him make them: adds, then percents.
    og.assert.always(a.armour === VIGOUR.armour + VIGOUR.burnArmour * a.burnStacks + a.ward, "armour is its base and the statuses' adds", { armour: a.armour, burn: a.burnStacks, ward: a.ward });
    og.assert.always(a.speed === (VIGOUR.speed + VIGOUR.greaves) * (1 + VIGOUR.rattleSlow * a.rattled), "speed is its base, the greaves, then the rattle", { speed: a.speed, rattled: a.rattled });
  },
);

export const afflictionCommands: Record<string, CommandHandler> = {
  burn: (world) => ignite(world, world.find("knight")!),
  rattle: (world) => rattle(world),
  ward: (world, [strength = "5", ticks = "0"]) => ward(world, Number(strength), Number(ticks)),
};

export const afflictionHelp: Record<string, CommandDesc> = {
  burn: { usage: "", doc: "Set the knight burning, a stack more." },
  rattle: { usage: "", doc: "Rattle the knight: half speed for a second." },
  ward: { usage: "[strength] [ticks]", doc: "Ward the knight (0 ticks: until a stronger ward)." },
};

export function afflictionFacts(world: World) {
  const a = must(world.resource(Afflictions));
  return { burnStacks: a.burnStacks, rattled: a.rattled, rattles: a.rattles, ward: a.ward, armour: a.armour, speed: a.speed };
}
