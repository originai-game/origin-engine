// The revenant's hurled cinder: kept at a distance it throws a burning coal
// (og.cast: a wind-up, a lobbed flight, an impact) at the knight, or at the
// column that stands in the way (og.physics.castRay). A cinder that lands on
// him hurts (og.combat.damage, blunted by his armour) and sets him burning
// (src/afflictions.ts). Whatever burns, the knight or a revenant his kindled
// blade set alight, takes a bite every half second for each stack.
import { defineResource, defineSystem, math, og, u32, type Entity, type World } from "@origingame/engine";
import { sound } from "./audio.ts";
import { LAYER_WORLD } from "./courtyard.ts";
import { armour, ignite } from "./afflictions.ts";
import { must } from "./must.ts";
import { Act, REVENANT, Revenant } from "./revenant.ts";

const CINDER = { damage: 14, burn: 3, reach: 1.4, speed: 11, windUp: 0.5 } as const;

export const Cinders = defineResource("Cinders", { hurled: u32(0), landed: u32(0), blocked: u32(0), burns: u32(0) });

export const CinderHurls = defineSystem(
  "CinderHurls",
  {
    reads: [og.AiActionStarted, og.CastHit, og.StatusTicked, og.Stat],
    writes: [Cinders, Revenant, og.Cast, og.Status, og.Modifier, og.Parent, og.Transform, og.Health, og.Hurt, og.Guard, og.Damaged, og.Died, og.PoiseBroken, og.Parried],
    after: ["RevenantBrain"],
    state: "session",
    value: "playing",
  },
  (_q, _time, world) => {
    const cinders = must(world.resource(Cinders));
    const foe = world.find("revenant-0");
    const k = world.find("knight");
    if (foe === null || k === null) return;
    for (const a of world.events(og.AiActionStarted)) {
      if (a.entity !== foe || a.name !== "hurl") continue;
      const from = must(world.get(foe, og.Transform)).position;
      const hand = { x: from.x, y: from.y + 1.9, z: from.z };
      const at = must(world.get(k, og.Transform)).position;
      const chest = { x: at.x, y: at.y + 1.1, z: at.z };
      // A column between them takes the cinder instead.
      const dir = { x: chest.x - hand.x, y: chest.y - hand.y, z: chest.z - hand.z };
      const dist = math.sqrt(dir.x * dir.x + dir.y * dir.y + dir.z * dir.z);
      const wall = must(og.physics.castRay(world, { origin: hand, direction: dir, maxDistance: dist, filter: { mask: LAYER_WORLD } }));
      const cast = must(world.spawn({ name: `cinder-${cinders.hurled}`, position: hand }));
      must(world.insert(cast, og.Cast, {
        cast: must(og.load.vfx(world, "base/vfx/cinematic-realism/dust")),
        travel: must(og.load.vfx(world, "base/vfx/cinematic-realism/embers")),
        impact: must(og.load.vfx(world, "base/vfx/cinematic-realism/impact")),
        ...(wall === null ? { target: k, aim: { x: 0, y: 1.1, z: 0 } } : { to: wall.point }),
        speed: CINDER.speed,
        arc: 1.2,
        delay: CINDER.windUp,
        scale: 0.6,
      }));
      if (wall !== null) cinders.blocked += 1;
      cinders.hurled += 1;
      must(world.set(foe, Revenant, { striking: true, ready: false, action: Act.Scream, actionTicks: 30 }));
      sound(world, "revenant-growl", 0.8);
      og.assert.reachable("the revenant hurls a cinder");
    }
    for (const hit of world.events(og.CastHit)) {
      must(world.set(foe, Revenant, { striking: false, cooldown: REVENANT.cooldown }));
      og.ai.finish(world, foe, true, "hurl");
      const at = must(world.get(k, og.Transform)).position;
      const dx = hit.point.x - at.x;
      const dz = hit.point.z - at.z;
      if (math.sqrt(dx * dx + dz * dz) > CINDER.reach) continue;
      cinders.landed += 1;
      const blunted = Math.max(0, CINDER.damage - armour(world) / 2);
      if (must(og.combat.damage(world, { target: k, amount: blunted, source: foe, point: hit.point, normal: { x: -hit.direction.x, y: 0, z: -hit.direction.z } }))) ignite(world, k);
    }
    for (const tick of world.events(og.StatusTicked)) {
      if (tick.kind !== "burning") continue;
      const source = tick.target === k ? foe : k;
      must(og.combat.damage(world, { target: tick.target, amount: CINDER.burn * tick.stacks, source, point: must(world.get(tick.target, og.Transform)).position, bypassInvulnerability: true }));
      cinders.burns += 1;
      og.assert.reachable(tick.target === k ? "the knight burns" : "the revenant burns");
    }
  },
);

export function cinderFacts(world: World) {
  const c = must(world.resource(Cinders));
  const foe = world.find("revenant-0");
  const burning = foe === null ? undefined : og.abilities.statuses(world, foe).find((s) => s.kind === "burning");
  return { cindersHurled: c.hurled, cindersLanded: c.landed, cindersBlocked: c.blocked, burns: c.burns, foeBurnStacks: burning?.stacks ?? 0 };
}
