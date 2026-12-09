// The ember in the blade: the knight's embers (an og.Stat pool of 50) pay 20
// a time to kindle his sword (og.Ability: one charge, back 1.5 s after it
// went, refused while the embers are under its cost). A kindled blade burns
// along its length and sets the revenant burning where it cuts; every parry
// rakes 10 embers back.
import { defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { ignite } from "./afflictions.ts";
import { sound } from "./audio.ts";
import { must } from "./must.ts";

const KINDLE = { embers: 50, cost: 20, rechargeTicks: 90, burnTicks: 240, parryEmbers: 10 } as const;

export const Kindling = defineResource("Kindling", { kindled: u32(0), ignited: u32(0) });

export function startKindle(world: World): void {
  must(og.input.defineAction(world, { name: "kindle", label: "Kindle", actionMap: "gameplay", bufferTicks: 6, bindings: [{ control: "KeyG" }, { control: "pad.left" }] }));
  const k = world.find("knight")!;
  const embers = must(world.spawn({ name: "knight/embers", parent: k, bare: true }));
  must(world.insert(embers, og.Stat, { base: KINDLE.embers }));
  const kindle = must(world.spawn({ name: "knight/kindle", parent: k, bare: true }));
  must(world.insert(kindle, og.Ability, { owner: k, action: "kindle", maxCharges: 1, charges: 1, rechargeTicks: KINDLE.rechargeTicks, pool: embers, cost: KINDLE.cost, blockTag: "State" }));
}

const kindled = (world: World) => og.abilities.statuses(world, world.find("knight")!).some((s) => s.kind === "kindled");

export const Kindle = defineSystem(
  "Kindle",
  { reads: [og.AbilityUsed, og.HitEvent, og.Parried, og.Ability, og.Stat], writes: [Kindling, og.Status, og.Parent, og.Stat, og.Modifier, og.Vfx, og.Transform], after: ["og.combat"], state: "session", value: "playing" },
  (_q, _time, world) => {
    const kin = must(world.resource(Kindling));
    const k = world.find("knight")!;
    const embers = world.find("knight/embers")!;
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability !== world.find("knight/kindle")) continue;
      const s = must(world.spawn({ parent: k, bare: true }));
      must(world.insert(s, og.Status, { kind: "kindled", stacking: "refresh", stacks: 1, ticks: KINDLE.burnTicks }));
      kin.kindled += 1;
      sound(world, "swing-heavy", 0.6);
      og.assert.reachable("the knight kindles his blade");
    }
    // A kindled cut sets the revenant alight.
    const foe = world.find("revenant-0");
    for (const hit of world.events(og.HitEvent)) {
      if (hit.owner !== k || hit.target !== foe || hit.hurt === 0 || !kindled(world)) continue;
      ignite(world, foe);
      kin.ignited += 1;
    }
    for (const p of world.events(og.Parried)) {
      if (p.target !== k) continue;
      const pool = must(world.get(embers, og.Stat));
      must(world.set(embers, og.Stat, { base: Math.min(KINDLE.embers, pool.base + KINDLE.parryEmbers) }));
    }
    // The flame on the blade lasts as the status does.
    const flame = world.find("knight/sword/flame");
    if (kindled(world) && flame === null) {
      const f = must(world.spawn({ name: "knight/sword/flame", parent: world.find("knight/sword")!, position: { x: 0, y: 0, z: 0.5 } }));
      must(world.insert(f, og.Vfx, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/campfire")), scale: 0.22, seed: kin.kindled, startTick: world.tick, despawn: false }));
    } else if (!kindled(world) && flame !== null) must(world.despawn(flame));
    const ability = must(world.get(world.find("knight/kindle")!, og.Ability));
    og.assert.always(ability.charges <= ability.maxCharges, "the kindle's charges never pass the most", { charges: ability.charges });
    og.assert.always(must(world.get(embers, og.Stat)).base >= 0, "embers are never spent past nothing");
  },
);

export function kindleFacts(world: World) {
  const kin = must(world.resource(Kindling));
  const ability = world.find("knight/kindle");
  return {
    kindles: kin.kindled,
    kindleCharges: ability === null ? 0 : must(world.get(ability, og.Ability)).charges,
    embers: og.abilities.statValue(world, world.find("knight/embers"), 0),
    kindled: kindled(world) ? 1 : 0,
    ignited: kin.ignited,
  };
}
