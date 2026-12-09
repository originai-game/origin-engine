// The ember flask: three draughts (og.Ability charges that never return),
// drunk over a short wind-up that only a free moment starts. A draught puts
// out any cinder burning on him and wards him for ten seconds at once; its
// glow rises about him (og.vfx, content/fx/heal.ts) and heals him
// (og.combat.heal) on the effect's "healed" event, 1.2 s in.
import { defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { ward } from "./afflictions.ts";
import { HERO_TUNING } from "./hero.ts";
import { must } from "./must.ts";

const FLASK = { draughts: 3, heal: 45, drinkTicks: 24, ward: 5, wardTicks: 600, healAt: 1.2 } as const;

/** Draughts drunk, and the heals their glow resolved (og.VfxEvent "healed"). */
export const Draughts = defineResource("Draughts", { drunk: u32(0), healed: u32(0) });

export function startFlask(world: World): void {
  must(og.input.defineAction(world, { name: "flask", label: "Ember Flask", actionMap: "gameplay", bufferTicks: 6, bindings: [{ control: "KeyE" }, { control: "pad.up" }] }));
  const k = world.find("knight")!;
  const flask = must(world.spawn({ name: "knight/flask", parent: k, bare: true }));
  must(world.insert(flask, og.Ability, { owner: k, action: "flask", maxCharges: FLASK.draughts, charges: FLASK.draughts, lockTicks: 60, castTicks: FLASK.drinkTicks, blockTag: "State" }));
}

export const Flask = defineSystem(
  "Flask",
  { reads: [og.AbilityUsed, og.Status, og.VfxEvent], writes: [Draughts, og.Health, og.Hurt, og.Damaged, og.Died, og.Status, og.Modifier, og.Parent, og.Vfx, og.Transform], state: "session", value: "playing" },
  (_q, _time, world) => {
    const flask = world.find("knight/flask");
    const d = must(world.resource(Draughts));
    const k = world.find("knight")!;
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability !== flask) continue;
      for (const s of og.abilities.statuses(world, used.owner)) if (s.kind === "burning") must(world.despawn(s.status));
      ward(world, FLASK.ward, FLASK.wardTicks);
      must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/heal")), parent: used.owner }));
      must(og.audio.cue(world, "flask"));
      d.drunk += 1;
    }
    for (const e of world.events(og.VfxEvent)) {
      if (e.name !== "healed" || e.asset !== must(og.load.vfx(world, "base/fx/heal"))) continue;
      og.assert.always(Math.abs(e.time - FLASK.healAt) < 1e-3, "the draught takes hold at its glow's flash", { time: e.time });
      const healed = must(og.combat.heal(world, { target: k, amount: FLASK.heal }));
      og.assert.always(healed <= FLASK.heal, "a draught heals at most its measure", { healed });
      og.assert.always(must(world.get(k, og.Health)).value <= HERO_TUNING.health, "a draught never heals past full health");
      d.healed += 1;
      og.assert.always(d.healed <= d.drunk, "each draught heals once");
      og.assert.reachable("the ember flask heals");
    }
  },
);

export function flaskFacts(world: World) {
  const flask = world.find("knight/flask");
  const view = flask === null ? null : og.abilities.view(world, flask);
  const d = must(world.resource(Draughts));
  return { flasks: view?.charges ?? 0, flaskReady: view?.ready ? 1 : 0, draughts: d.drunk, healed: d.healed };
}
