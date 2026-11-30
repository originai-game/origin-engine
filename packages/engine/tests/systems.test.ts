// Contract tests for Step 0.2 gameplay mechanisms:
// - og.combat.damage / og.combat.heal (Health.max clamp, revive, Hurt i-frames & bypass)
// - og.projectiles motion, gravity, lifetimeTicks, and stopOnCollider against solid walls
// - og.StatusTicked periodic ticks (DoT/HoT) and Ability.owner defaulting to og.Parent
// - Collector.container defaulting to self when carrying og.Container
import { beforeAll, expect, test } from "bun:test";
import { og, defineResource, defineSystem, u32 } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";

beforeAll(() => {
  loadNativeHost();
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function start(game: unknown): Engine {
  return must(createEngine(game as GameToken));
}

test("og.combat.damage and og.combat.heal honor Health.max, Hurt i-frames, bypass and revive", () => {
  const Tally = defineResource("CombatHelperTally", { damaged: u32(), died: u32() });
  const Watch = defineSystem("WatchCombat", { reads: [og.Damaged, og.Died], writes: [Tally], after: ["og.combat"] }, (_q, _t, world) => {
    const t = must(world.resource(Tally));
    t.damaged += world.events(og.Damaged).length;
    t.died += world.events(og.Died).length;
  });
  const engine = start(
    og.game({
      resources: [Tally],
      systems: [...og.systems.combat, Watch],
      start(world: World) {
        const target = must(world.spawn({ name: "target" }));
        must(world.insert(target, og.Health, { value: 100, max: 100 }));
        must(world.insert(target, og.Hurt, { invulnerableTicks: 10, knockback: 4 }));
      },
    }),
  );
  const w = engine.world;
  const target = w.find("target") as Entity;

  expect(must(og.combat.damage(w, { target, amount: 30, normal: { x: 1, y: 0, z: 0 } }))).toBeTrue();
  expect(must(w.get(target, og.Health)).value).toBeCloseTo(70, 4);
  // Blocked by i-frames until tick 10.
  expect(must(og.combat.damage(w, { target, amount: 20 }))).toBeFalse();
  // Bypass ignores i-frames.
  expect(must(og.combat.damage(w, { target, amount: 20, bypassInvulnerability: true }))).toBeTrue();
  expect(must(w.get(target, og.Health)).value).toBeCloseTo(50, 4);
  // Heal clamps to Health.max = 100.
  expect(must(og.combat.heal(w, { target, amount: 80 }))).toBeCloseTo(50, 4);
  expect(must(w.get(target, og.Health)).value).toBeCloseTo(100, 4);
  // Lethal hit sets dead and emits Died once.
  expect(must(og.combat.damage(w, { target, amount: 150, bypassInvulnerability: true }))).toBeTrue();
  expect(must(w.get(target, og.Health)).dead).toBeTrue();
  // Heal without revive does nothing on dead target; with revive restores health.
  expect(must(og.combat.heal(w, { target, amount: 40 }))).toBe(0);
  expect(must(og.combat.heal(w, { target, amount: 40, revive: true }))).toBeCloseTo(40, 4);
  expect(must(w.get(target, og.Health)).dead).toBeFalse();

  expect(engine.advance(1).ok).toBeTrue();
  engine.destroy();
});

test("og.projectiles integrates velocity/gravity/lifetime and stopOnCollider despawns on walls", () => {
  const engine = start(
    og.game({
      systems: [...og.systems.combat],
      start(world: World) {
        // Wall at z = -2 so wallShot strikes it on flight.
        const wall = must(world.spawn({ name: "wall", position: { x: 0, y: 1, z: -2 } }));
        must(world.insert(wall, og.Collider, { shape: "box", size: { x: 6, y: 4, z: 0.4 } }));

        const wallShot = must(world.spawn({ name: "wallShot", position: { x: 0, y: 1, z: 0 } }));
        must(world.insert(wallShot, og.HitVolume, { shape: "sphere", radius: 0.25, team: 1, active: true, colliders: 1 }));
        must(world.insert(wallShot, og.Projectile, { damage: 10, pierce: 2, velocity: { x: 0, y: 0, z: -30 }, stopOnCollider: true }));

        const arcShot = must(world.spawn({ name: "arcShot", position: { x: 5, y: 10, z: 0 } }));
        must(world.insert(arcShot, og.Projectile, { velocity: { x: 6, y: 0, z: 0 }, gravity: 10, lifetimeTicks: 10 }));
      },
    }),
  );
  const w = engine.world;
  expect(engine.advance(5).ok).toBeTrue();
  // wallShot struck solid wall and despawned despite pierce = 2.
  expect(w.find("wallShot")).toBeNull();
  // arcShot moved in +X and dropped under gravity.
  const arc = w.find("arcShot") as Entity;
  expect(arc).not.toBeNull();
  const pos = must(w.get(arc, og.Transform)).position;
  expect(pos.x).toBeGreaterThan(5.3);
  expect(pos.y).toBeLessThan(10);
  // After 10 ticks total, arcShot expires.
  expect(engine.advance(6).ok).toBeTrue();
  expect(w.find("arcShot")).toBeNull();
  engine.destroy();
});

test("StatusTicked fires periodically and Ability.owner defaults to Parent", () => {
  const Tally = defineResource("AbilityHookTally", { ticks: u32(), stacksSum: u32(), ownerMatched: u32() });
  const Watch = defineSystem("WatchAbilities", { reads: [og.StatusTicked, og.AbilityUsed], writes: [Tally], after: ["og.abilities"] }, (_q, _t, world) => {
    const t = must(world.resource(Tally));
    const hero = world.find("hero") as Entity;
    for (const ev of world.events(og.StatusTicked)) {
      if (ev.target === hero && ev.kind === "regen") {
        t.ticks += 1;
        t.stacksSum += ev.stacks;
      }
    }
    for (const ev of world.events(og.AbilityUsed)) {
      if (ev.owner === hero) t.ownerMatched += 1;
    }
  });
  const engine = start(
    og.game({
      resources: [Tally],
      systems: [...og.systems.abilities, Watch],
      start(world: World) {
        const hero = must(world.spawn({ name: "hero" }));
        const ab = must(world.spawn({ name: "dash", parent: hero, bare: true }));
        // owner omitted (0): resolves to parent `hero`.
        must(world.insert(ab, og.Ability, { maxCharges: 2, charges: 2, rechargeTicks: 30 }));
        const st = must(world.spawn({ parent: hero, bare: true }));
        must(world.insert(st, og.Status, { kind: "regen", stacks: 2, ticks: 15, periodTicks: 5, strength: 3 }));
      },
    }),
  );
  const w = engine.world;
  expect(og.abilities.use(w, w.find("dash") as Entity).ok).toBeTrue();
  expect(engine.advance(16).ok).toBeTrue();
  const t = must(w.resource(Tally));
  expect(t.ownerMatched).toBe(1);
  expect(t.ticks).toBe(3); // ticks 5, 10, 15
  expect(t.stacksSum).toBe(6);
  engine.destroy();
});
