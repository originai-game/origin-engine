// Contract tests for Step 0.2 gameplay mechanisms:
// - og.combat.damage / og.combat.heal (Health.max clamp, revive, Hurt i-frames & bypass)
// - og.projectiles motion, gravity, lifetimeTicks, and stopOnCollider against solid walls
// - og.StatusTicked periodic ticks (DoT/HoT) and Ability.owner defaulting to og.Parent
// - Collector.container defaulting to self when carrying og.Container
import { beforeAll, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { og, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";
import { cookProject, ogBin } from "./support/og-bin.ts";
import { testTempDir } from "./support/temp.ts";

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

test("a system that calls og.combat.damage without the writes it lists is refused at the call", () => {
  // The target has no og.Guard and no og.Hurt: this call would touch og.Health and og.Damaged alone.
  const outcome = (name: string, writes: NonNullable<Parameters<typeof defineSystem>[1]["writes"]>): string => {
    const Strike = defineSystem(name, { writes }, (_q, _t, world) => {
      must(og.combat.damage(world, { target: world.find("target") as Entity, amount: 1 }));
    });
    const engine = start(
      og.game({
        systems: [...og.systems.combat, Strike],
        start(world: World) {
          must(world.insert(must(world.spawn({ name: "target" })), og.Health, { value: 10, max: 10 }));
        },
      }),
    );
    try {
      const r = engine.advance(1);
      return r.ok ? `health ${must(engine.world.get(engine.world.find("target") as Entity, og.Health)).value}` : r.reason;
    } catch (e) {
      return (e as Error).message;
    } finally {
      engine.destroy();
    }
  };
  expect(outcome("StrikeShort", [og.Health, og.Hurt, og.Damaged, og.Died])).toMatch(
    /system 'StrikeShort' calls og\.combat\.damage without og\.Guard, og\.Parried, og\.PoiseBroken among its writes/,
  );
  expect(outcome("StrikeWhole", [og.Health, og.Hurt, og.Guard, og.Damaged, og.Parried, og.PoiseBroken, og.Died])).toBe("health 9");
});

test("a system is refused a component it did not declare, and an og function the reads it lists, by name", () => {
  const outcome = (name: string, desc: Parameters<typeof defineSystem>[1], run: (world: World, bag: Entity) => unknown): string => {
    let answer: unknown;
    const Probe = defineSystem(name, desc, (_q, _t, world) => {
      answer = run(world, world.find("bag") as Entity);
    });
    const engine = start(
      og.game({
        systems: [...og.systems.inventory, Probe],
        start(world: World) {
          must(world.insert(must(world.spawn({ name: "bag" })), og.Container, { slots: 2 }));
        },
      }),
    );
    try {
      const r = engine.advance(1);
      return r.ok ? `answered ${JSON.stringify(answer)}` : r.reason;
    } catch (e) {
      return (e as Error).message;
    } finally {
      engine.destroy();
    }
  };
  // The refusal is never read as a bag without slots.
  expect(outcome("CountBlind", {}, (world, bag) => og.inventory.slots(world, bag).length)).toMatch(
    /system 'CountBlind' calls og\.inventory\.slots without og\.Container, og\.ItemStack among its reads/,
  );
  expect(outcome("CountSeeing", { reads: [og.Container, og.ItemStack] }, (world, bag) => og.inventory.slots(world, bag).length)).toBe("answered 2");
  expect(outcome("GetBlind", {}, (world, bag) => world.get(bag, og.Container).ok)).toMatch(
    /system 'GetBlind' did not declare read access to 'og\.Container' \(read refused\): add it to the system's access\.read/,
  );
  expect(outcome("SetReading", { reads: [og.Container] }, (world, bag) => world.set(bag, og.Container, { slots: 3 }).ok)).toMatch(
    /system 'SetReading' did not declare write access to 'og\.Container' \(write refused\): add it to the system's access\.write/,
  );
  expect(outcome("SetWriting", { writes: [og.Container] }, (world, bag) => world.set(bag, og.Container, { slots: 3 }).ok)).toBe("answered true");
});

test("a door's leaf stands open as it is spawned open, then turns by its swing or slides by its slide, however its frame lies", () => {
  const h = Math.SQRT1_2;
  const engine = start(
    og.game({
      systems: [...og.systems.interact],
      start(world: World) {
        // Lying on its back: its own +y is the world's +z.
        const door = must(world.spawn({ name: "door", position: { x: 1, y: 2, z: 3 } }));
        must(world.set(door, og.Transform, { quaternion: { x: h, y: 0, z: 0, w: h } }));
        must(world.insert(door, og.Door, { open: true, swing: -1.5, leafTicks: 10 }));
        // A drawer, turned to look along the world's +x.
        const drawer = must(world.spawn({ name: "drawer", position: { x: 1, y: 2, z: 3 } }));
        must(world.set(drawer, og.Transform, { quaternion: { x: 0, y: h, z: 0, w: h } }));
        must(world.insert(drawer, og.Door, { open: true, slide: 0.4, leafTicks: 10 }));
      },
    }),
  );
  const w = engine.world;
  const door = w.find("door") as Entity;
  const turn = () => {
    const { x, y, z, w: r } = must(w.get(door, og.Transform)).quaternion;
    return [x, y, z, r];
  };
  const close = (got: number[], want: number[]) => got.forEach((v, i) => expect(v).toBeCloseTo(want[i]!, 5));
  const drawer = w.find("drawer") as Entity;
  const slid = () => {
    const { x, y, z } = must(w.get(drawer, og.Transform)).position;
    return [x, y, z];
  };
  const [s, c] = [Math.sin(-0.75), Math.cos(-0.75)];
  const open = () => {
    expect(must(w.get(door, og.Door)).ajar).toBe(1);
    close(slid(), [1.4, 2, 3]);
    close(turn(), [h * c, h * s, h * s, h * c]);
  };
  must(engine.advance(1));
  open();
  const save = must(w.snapshot());
  must(w.set(door, og.Door, { open: false }));
  must(w.set(drawer, og.Door, { open: false }));
  must(engine.advance(5));
  expect(must(w.get(door, og.Door)).ajar).toBeCloseTo(0.5, 5);
  close(slid(), [1.2, 2, 3]);
  must(engine.advance(6));
  expect(must(w.get(door, og.Door)).ajar).toBe(0);
  close(turn(), [h, 0, 0, h]);
  close(slid(), [1, 2, 3]);
  must(w.restore(save));
  open();
  must(engine.advance(1));
  open();
  engine.destroy();
});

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

test("damage over time is no blow, and og.combat pushes and holds the og.NavAgent of what a blow staggers", () => {
  const Seen = defineResource("OverTimeSeen", { blows: u32(), bites: u32() });
  const Watch = defineSystem("WatchOverTime", { reads: [og.Damaged], writes: [Seen], after: ["og.combat"] }, (_q, _t, world) => {
    const seen = must(world.resource(Seen));
    for (const d of world.events(og.Damaged)) d.overTime ? (seen.bites += 1) : (seen.blows += 1);
  });
  const engine = start(
    og.game({
      resources: [Seen],
      systems: [...og.systems.combat, Watch],
      start(world: World) {
        const foe = must(world.spawn({ name: "foe" }));
        must(world.insert(foe, og.Health, { value: 100, max: 100 }));
        must(world.insert(foe, og.Hurt, { invulnerableTicks: 10, staggerTicks: 20, knockback: 4 }));
        must(world.insert(foe, og.NavAgent, {}));
      },
    }),
  );
  const w = engine.world;
  const foe = w.find("foe") as Entity;
  const from = { x: 1, y: 0, z: 0 };

  // A burn's bite takes health and leaves the target as it was: no i-frames, no stagger, no push.
  expect(must(og.combat.damage(w, { target: foe, amount: 5, normal: from, overTime: true }))).toBeTrue();
  expect(must(w.get(foe, og.Hurt))).toMatchObject({ invulnerableUntil: 0, staggeredUntil: 0 });
  expect(engine.advance(2).ok).toBeTrue();
  expect(must(w.get(foe, og.NavAgent))).toMatchObject({ pushVelocity: { x: 0, y: 0, z: 0 }, heldUntil: 0 });
  expect(must(w.resource(Seen))).toMatchObject({ bites: 1, blows: 0 });

  // So a blow right after it lands, and a bite inside the blow's i-frames lands too.
  expect(must(og.combat.damage(w, { target: foe, amount: 10, normal: from }))).toBeTrue();
  const until = must(w.get(foe, og.Hurt)).staggeredUntil;
  expect(until).toBe(w.tick + 20);
  expect(must(og.combat.damage(w, { target: foe, amount: 5, overTime: true }))).toBeTrue();
  expect(must(w.get(foe, og.Health)).value).toBeCloseTo(80, 4);

  // The blow's knockback goes to the agent og.nav drives, which is held for the stagger.
  expect(engine.advance(1).ok).toBeTrue();
  const agent = must(w.get(foe, og.NavAgent));
  expect(agent.pushVelocity.x).toBeLessThan(-3);
  expect(agent.heldUntil).toBe(until);

  // A game that staggers it itself is held as well.
  must(w.set(foe, og.Hurt, { staggeredUntil: w.tick + 50 }));
  const longer = w.tick + 50;
  expect(engine.advance(1).ok).toBeTrue();
  expect(must(w.get(foe, og.NavAgent)).heldUntil).toBe(longer);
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

test("scenes and prefabs cook and bind TableRow and intra-tree Entity references, rejecting bad targets", () => {
  const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
  const dir = mkdtempSync(join(tmpdir(), "og-scene-refs-"));
  const ogExe = ogBin();
  try {
    mkdirSync(join(dir, "src/schema"), { recursive: true });
    mkdirSync(join(dir, "content"), { recursive: true });
    mkdirSync(join(dir, "tests"), { recursive: true });
    writeFileSync(join(dir, "og-project.json"), JSON.stringify({ engine: "0.9.0" }) + "\n");
    writeFileSync(
      join(dir, "package.json"),
      JSON.stringify({ name: "scene-refs", type: "module", dependencies: { "@origingame/engine": `file:${join(repoRoot, "packages/engine")}` } }) + "\n",
    );
    writeFileSync(
      join(dir, "tsconfig.json"),
      JSON.stringify({
        compilerOptions: {
          target: "ES2022",
          module: "ESNext",
          moduleResolution: "bundler",
          strict: true,
          noEmit: true,
          paths: { "@origingame/engine": [join(repoRoot, "packages/engine/types/index.d.ts")], "@origingame/engine/author": [join(repoRoot, "packages/engine/src/author.d.ts")], "@origingame/engine/schema": [join(repoRoot, "packages/engine/src/schema.d.ts")] },
        },
        include: ["project.ts", "src/**/*", "content/**/*", "tests/**/*"],
      }) + "\n",
    );
    writeFileSync(
      join(dir, "project.ts"),
      `import { defineProject, ref } from "@origingame/engine/author";
export default defineProject({
  name: "Scene Refs",
  id: "scene-refs",
  entry: "src/main.ts",
  schemas: ["src/schema/items.ts"],
  scenes: { main: ref("base/stage") },
  scene: "main",
});
`,
    );
    writeFileSync(
      join(dir, "src/schema/items.ts"),
      `import { defineComponent, u32 } from "@origingame/engine/schema";
export const RefItem = defineComponent("RefItem", { maxStack: u32(10) });
`,
    );
    writeFileSync(
      join(dir, "content/items.ts"),
      `import { file } from "@origingame/engine/author";
export default file.table({ record: "RefItem", rows: [{ id: "herb", values: { maxStack: 5 } }] });
`,
    );
    writeFileSync(
      join(dir, "content/fighter.ts"),
      `import { file } from "@origingame/engine/author";
export default file.prefab({
  entity: {
    name: "fighter",
    components: {
      "og.Attack": { starters: [{ entity: "toLight" }], volumes: [{ entity: "blade" }] },
    },
    children: [
      { name: "blade", components: { "og.HitVolume": { shape: "box", team: 1 } } },
      { name: "light", components: { "og.AttackMove": { startup: 2, active: 2, recovery: 4, damage: 10, volumes: 1 } } },
      { name: "toLight", components: { "og.AttackLink": { action: "attack", to: { entity: "../light" } } } },
    ],
  },
});
`,
    );
    writeFileSync(
      join(dir, "content/stage.ts"),
      `import { file, ref } from "@origingame/engine/author";
export default file.scene({
  name: "Stage",
  entities: [
    { name: "fighter-a", prefab: ref("base/fighter") },
    { name: "fighter-b", prefab: ref("base/fighter") },
    {
      name: "hero",
      components: {
        "og.Container": { slots: 4, stack: "maxStack" },
        "og.Collector": {},
        "og.RigidBody": { kind: "kinematic" },
        "og.Collider": { shape: "box", size: [0.5, 0.5, 0.5] },
      },
    },
    {
      name: "herb-drop",
      components: {
        "og.Transform": { position: [0, 0, 0] },
        "og.Collider": { shape: "box", size: [0.5, 0.5, 0.5], sensor: true },
        "og.ItemStack": { item: { table: ref("base/items"), row: "herb" }, count: 2 },
        "og.Pickup": { partial: false },
      },
    },
    {
      name: "porter",
      components: {
        "og.Transform": { position: [20, 0, 0] },
        "og.Container": { slots: 1, stack: "maxStack" },
        "og.Collector": {},
        "og.RigidBody": { kind: "kinematic" },
        "og.Collider": { shape: "box", size: [0.5, 0.5, 0.5] },
      },
    },
    {
      name: "herb-pile",
      components: {
        "og.Transform": { position: [20, 0, 0] },
        "og.Collider": { shape: "box", size: [0.5, 0.5, 0.5], sensor: true },
        "og.ItemStack": { item: { table: ref("base/items"), row: "herb" }, count: 7 },
        "og.Pickup": { partial: true },
      },
    },
    { name: "gate", components: { "og.Door": { toggle: { entity: "plate" } } } },
    { name: "plate", components: { "og.Toggle": { on: true } } },
  ],
});
`,
    );
    writeFileSync(
      join(dir, "src/main.ts"),
      `import { og, defineResource, defineSystem, u32 } from "@origingame/engine";
import { RefItem } from "./schema/items.ts";
export { RefItem } from "./schema/items.ts";
export const Taken = defineResource("Taken", { events: u32(), herbs: u32(), byHero: u32(), byPorter: u32(), fromPile: u32() });
export const WatchPickups = defineSystem("WatchPickups", { reads: [og.PickedUp], writes: [Taken] }, (_q, _t, world) => {
  const taken = world.resource(Taken);
  const herb = og.table.row(world, "base/items", "herb");
  if (!taken.ok || !herb.ok) throw new Error("no tally or no herb");
  for (const ev of world.events(og.PickedUp)) {
    taken.value.events += 1;
    if (ev.item === herb.value) taken.value.herbs += 1;
    if (ev.collector === world.find("hero")) taken.value.byHero += ev.count;
    if (ev.collector === world.find("porter")) taken.value.byPorter += ev.count;
    if (ev.pickup === world.find("herb-pile")) taken.value.fromPile += ev.count;
  }
});
export default og.game({
  resources: [Taken],
  systems: [...og.systems.combat, ...og.systems.inventory, ...og.systems.interact, WatchPickups],
  facts(world) {
    const taken = world.resource(Taken);
    if (!taken.ok) throw new Error("missing Taken");
    const fa = world.find("fighter-a")!, fb = world.find("fighter-b")!;
    const aa = world.get(fa, og.Attack), ab = world.get(fb, og.Attack);
    if (!aa.ok || !ab.ok) throw new Error("missing Attack");
    const linkA = world.get(world.find("fighter-a/toLight")!, og.AttackLink);
    const linkB = world.get(world.find("fighter-b/toLight")!, og.AttackLink);
    if (!linkA.ok || !linkB.ok) throw new Error("missing AttackLink");
    const gate = world.get(world.find("gate")!, og.Door);
    if (!gate.ok) throw new Error("missing Door");
    const herb = og.table.row(world, "base/items", "herb");
    const herbRow = herb.ok ? og.table.get(world, herb.value, RefItem) : null;
    const hero = world.find("hero")!;
    return {
      aStartersOk: aa.value.starters[0] === world.find("fighter-a/toLight") ? 1 : 0,
      bStartersOk: ab.value.starters[0] === world.find("fighter-b/toLight") ? 1 : 0,
      aVolumesOk: aa.value.volumes[0] === world.find("fighter-a/blade") ? 1 : 0,
      bVolumesOk: ab.value.volumes[0] === world.find("fighter-b/blade") ? 1 : 0,
      isolated: aa.value.volumes[0] !== ab.value.volumes[0] ? 1 : 0,
      aLinkOk: linkA.value.to === world.find("fighter-a/light") ? 1 : 0,
      bLinkOk: linkB.value.to === world.find("fighter-b/light") ? 1 : 0,
      gateToggleOk: gate.value.toggle === world.find("plate") && gate.value.open ? 1 : 0,
      pickedUpHerbs: herb.ok ? og.inventory.count(world, hero, herb.value) : 0,
      herbMaxStack: herbRow && herbRow.ok ? herbRow.value.maxStack : 0,
      missingRows: og.table.missing(world).length,
      pickups: taken.value.events,
      pickupsOfHerbs: taken.value.herbs,
      takenByHero: taken.value.byHero,
      takenByPorter: taken.value.byPorter,
      takenFromPile: taken.value.fromPile,
    };
  },
});
`,
    );
    writeFileSync(
      join(dir, "tests/refs.og.ts"),
      `import { test, expect } from "bun:test";
import { runPlaytest } from ${JSON.stringify(join(repoRoot, "packages/engine/src/playtest.ts"))};
test("binds TableRow (auto-loading its table), Collector self, and intra-prefab/intra-scene Entity refs", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: [
      "wait:0.2;expect:state:aStartersOk==1",
      "expect:state:bStartersOk==1",
      "expect:state:aVolumesOk==1",
      "expect:state:bVolumesOk==1",
      "expect:state:isolated==1",
      "expect:state:aLinkOk==1",
      "expect:state:bLinkOk==1",
      "expect:state:gateToggleOk==1",
      "expect:state:pickedUpHerbs==2",
      "expect:state:herbMaxStack==5",
      // og.PickedUp: once a pickup, with what was moved: 5 of the pile's 7 fit the porter's one slot.
      "expect:state:pickups==2",
      "expect:state:pickupsOfHerbs==2",
      "expect:state:takenByHero==2",
      "expect:state:takenByPorter==5",
      "expect:state:takenFromPile==5",
      "expect:state:missingRows==0",
      "wait:0.1;quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
`,
    );

    const runTest = spawnSync(ogExe, ["test", "--no-check", dir], {
      encoding: "utf8",
      env: { ...process.env, OG_RENDERER: "none" },
    });
    expect(runTest.status, `${runTest.stdout}\n${runTest.stderr}`).toBe(0);

    // TableRow binding whose table schema component was not declared in the game must surface a clear diagnostic warning.
    writeFileSync(
      join(dir, "src/main.ts"),
      `import { og } from "@origingame/engine";
export default og.game({
  systems: [...og.systems.inventory],
});
`,
    );
    writeFileSync(
      join(dir, "tests/refs.og.ts"),
      `import { test, expect } from "bun:test";
import { runPlaytest } from ${JSON.stringify(join(repoRoot, "packages/engine/src/playtest.ts"))};
test("reports undeclared table component schema on TableRow bind", async () => {
  const run = await runPlaytest({ commands: "wait:0.2;quit" });
  expect(run.quit).toBe(true);
  expect(run.warnings.some((w) => w.includes("base/items") && w.includes("RefItem")), JSON.stringify(run.warnings)).toBe(true);
}, 30_000);
`,
    );
    const missingSchema = spawnSync(ogExe, ["test", "--no-check", dir], {
      encoding: "utf8",
      env: { ...process.env, OG_RENDERER: "none" },
    });
    expect(missingSchema.status, `${missingSchema.stdout}\n${missingSchema.stderr}`).toBe(0);

    // Invalid table row must fail cook.
    writeFileSync(
      join(dir, "content/stage.ts"),
      `import { file, ref } from "@origingame/engine/author";
export default file.scene({
  name: "Stage",
  entities: [
    { name: "bad-drop", components: { "og.ItemStack": { item: { table: ref("base/items"), row: "does-not-exist" }, count: 1 } } },
  ],
});
`,
    );
    const badRow = spawnSync(ogExe, ["cook", "--json", dir], { encoding: "utf8" });
    expect(badRow.status).not.toBe(0);
    expect(`${badRow.stdout}\n${badRow.stderr}`).toContain("has no row 'does-not-exist'");

    // Invalid entity reference must fail cook.
    writeFileSync(
      join(dir, "content/stage.ts"),
      `import { file } from "@origingame/engine/author";
export default file.scene({
  name: "Stage",
  entities: [
    { name: "gate", components: { "og.Door": { toggle: { entity: "no-such-plate" } } } },
  ],
});
`,
    );
    const badEntity = spawnSync(ogExe, ["cook", "--json", dir], { encoding: "utf8" });
    expect(badEntity.status).not.toBe(0);
    expect(`${badEntity.stdout}\n${badEntity.stderr}`).toContain("unknown entity reference 'no-such-plate'");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}, 120_000);


test("og.cast waits its delay, flies to its target, sends og.CastHit where it lands and despawns", () => {
  const Tally = defineResource("CastTally", { hits: u32(), target: u32(), x: u32() });
  const Watch = defineSystem("WatchCast", { reads: [og.CastHit], writes: [Tally], after: ["og.cast"] }, (_q, _t, world) => {
    const t = must(world.resource(Tally));
    for (const hit of world.events(og.CastHit)) {
      t.hits += 1;
      t.target = hit.target === world.find("foe") ? 1 : 0;
      t.x = Math.round(hit.point.x);
    }
  });
  const engine = start(
    og.game({
      resources: [Tally],
      systems: [...og.systems.cast, Watch],
      start(world: World) {
        must(world.spawn({ name: "foe", position: { x: 6, y: 0, z: 0 } }));
        const bolt = must(world.spawn({ name: "bolt", position: { x: 0, y: 0, z: 0 } }));
        must(world.insert(bolt, og.Cast, { target: world.find("foe") as Entity, aim: { x: 0, y: 1, z: 0 }, speed: 12, arc: 2, delay: 0.1 }));
      },
    }),
  );
  const w = engine.world;
  const bolt = w.find("bolt") as Entity;
  // The wind-up: begun, not yet moved.
  expect(engine.advance(3).ok).toBeTrue();
  expect(must(w.get(bolt, og.Cast)).begun).toBeTrue();
  expect(must(w.get(bolt, og.Transform)).position.x).toBe(0);
  // In flight: on its way, lifted by the arc above the straight line to (6, 1, 0).
  expect(engine.advance(18).ok).toBeTrue();
  const mid = must(w.get(bolt, og.Transform)).position;
  expect(mid.x).toBeGreaterThan(1);
  expect(mid.x).toBeLessThan(5);
  expect(mid.y).toBeGreaterThan(mid.x / 6 + 0.5);
  // Landed: one hit at the target's aim point, and the cast is gone.
  const landed = engine.advance(30);
  expect(landed.ok ? "" : landed.reason).toBe("");
  expect(w.find("bolt")).toBeNull();
  const t = must(w.resource(Tally));
  expect(t.hits).toBe(1);
  expect(t.target).toBe(1);
  expect(t.x).toBe(6);
  engine.destroy();
});

test("Wave 3: >1500 Attack and Ability entities run without 1024 cap via og.play.entitiesWith", () => {
  const engine = start(
    og.game({
      systems: [...og.systems.combat, ...og.systems.abilities],
      start(world: World) {
        for (let i = 0; i < 1550; i++) {
          const e = must(world.spawn({}));
          must(world.insert(e, og.Attack, {}));
          must(world.insert(e, og.Ability, { maxCharges: 1, charges: 0, rechargeTicks: 2 }));
        }
      },
    }),
  );
  expect(engine.advance(2).ok).toBeTrue();
  const attackers = must(og.play.entitiesWith(engine.world, "og.Attack"));
  expect(attackers.length).toBe(1550);
  const firstAbility = must(engine.world.get(attackers[0]!, og.Ability));
  expect(firstAbility.charges).toBe(1);
  engine.destroy();
});

test("Wave 3: Ability castTicks, channelTicks, requireTag/blockTag, and interruptible", () => {
  const Tally = defineResource("Wave3AbilityTally", { used: u32() });
  const Watch = defineSystem("WatchWave3Ability", { reads: [og.AbilityUsed], writes: [Tally], after: ["og.abilities"] }, (_q, _t, world) => {
    must(world.resource(Tally)).used += world.events(og.AbilityUsed).length;
  });
  const engine = start(
    og.game({
      resources: [Tally],
      systems: [...og.systems.abilities, Watch],
      start(world: World) {
        const hero = must(world.spawn({ name: "hero" }));
        const ab = must(world.spawn({ name: "fireball", parent: hero }));
        must(world.insert(ab, og.Ability, {
          maxCharges: 2,
          charges: 2,
          castTicks: 3,
          channelTicks: 2,
          interruptible: true,
          requireTag: "State.Armed",
          blockTag: "State.Stunned",
        }));
      },
    }),
  );
  const w = engine.world;
  const hero = w.find("hero") as Entity;
  const ab = w.find("fireball") as Entity;

  // Missing required tag -> blocked.
  expect(og.abilities.ready(w, ab)).toBeFalse();
  expect(og.abilities.use(w, ab).ok).toBeFalse();

  // Add required tag -> cast starts, interrupted mid-cast by blockTag.
  must(og.play.tagAdd(w, hero, "State.Armed.Staff"));
  expect(og.abilities.ready(w, ab)).toBeTrue();
  expect(og.abilities.use(w, ab).ok).toBeTrue();
  expect(must(w.get(ab, og.Ability)).castingTicks).toBe(3);
  expect(engine.advance(1).ok).toBeTrue();
  expect(must(w.get(ab, og.Ability)).castingTicks).toBe(2);
  must(og.play.tagAdd(w, hero, "State.Stunned"));
  expect(engine.advance(1).ok).toBeTrue();
  expect(must(w.get(ab, og.Ability)).castingTicks).toBe(0);
  expect(must(w.resource(Tally)).used).toBe(0);

  // Clear stun -> cast completes after 3 ticks, emits AbilityUsed (observed next tick), enters 2-tick channel.
  must(og.play.tagRemove(w, hero, "State.Stunned"));
  expect(og.abilities.use(w, ab).ok).toBeTrue();
  expect(engine.advance(3).ok).toBeTrue();
  expect(must(w.get(ab, og.Ability)).channelingTicks).toBe(2);
  expect(engine.advance(2).ok).toBeTrue();
  expect(must(w.resource(Tally)).used).toBe(1);
  expect(must(w.get(ab, og.Ability)).channelingTicks).toBe(0);
  engine.destroy();
});

test("an owner casts one ability at a time; an instant one is not held", () => {
  const engine = start(
    og.game({
      systems: [...og.systems.abilities],
      start(world: World) {
        const hero = must(world.spawn({ name: "hero" }));
        const other = must(world.spawn({ name: "other" }));
        for (const [name, owner, castTicks] of [["fire", hero, 4], ["frost", hero, 4], ["dash", hero, 0], ["theirs", other, 4]] as const) {
          const a = must(world.spawn({ name, parent: owner }));
          must(world.insert(a, og.Ability, { maxCharges: 1, charges: 1, castTicks }));
        }
      },
    }),
  );
  const w = engine.world;
  const ability = (name: string) => w.find(name) as Entity;
  expect(og.abilities.use(w, ability("fire")).ok).toBeTrue();
  // The same hands are busy: the second spell is refused, by name.
  expect(og.abilities.ready(w, ability("frost"))).toBeFalse();
  const refused = og.abilities.use(w, ability("frost"));
  expect(refused.ok ? "" : refused.reason).toContain("its owner is casting");
  // Neither an ability without a cast time nor another owner's is held.
  expect(og.abilities.use(w, ability("dash")).ok).toBeTrue();
  expect(og.abilities.use(w, ability("theirs")).ok).toBeTrue();
  expect(engine.advance(4).ok).toBeTrue();
  expect(must(w.get(ability("fire"), og.Ability)).charges).toBe(0);
  expect(og.abilities.use(w, ability("frost")).ok).toBeTrue();
  engine.destroy();
});

test("Wave 3: HitVolume zones/multipliers, Guard parry/poise, and Hurt auto-knockback", () => {
  const Tally = defineResource("Wave3CombatTally", {
    damagedAmount: u32(),
    damagedZone: u32(),
    parried: u32(),
    poiseBroken: u32(),
  });
  const Watch = defineSystem(
    "WatchWave3Combat",
    { reads: [og.Damaged, og.Parried, og.PoiseBroken], writes: [Tally], after: ["og.combat"] },
    (_q, _t, world) => {
      const t = must(world.resource(Tally));
      for (const d of world.events(og.Damaged)) {
        t.damagedAmount += Math.round(d.amount);
        t.damagedZone = d.zone;
      }
      t.parried += world.events(og.Parried).length;
      t.poiseBroken += world.events(og.PoiseBroken).length;
    },
  );
  const engine = start(
    og.game({
      resources: [Tally],
      systems: [...og.systems.combat, Watch],
      start(world: World) {
        // Target with head (2.5x, zone 1) and body (1.0x, zone 0) hurt volumes.
        const dummy = must(world.spawn({ name: "dummy", position: { x: 0, y: 0, z: 0 } }));
        must(world.insert(dummy, og.Health, { value: 100, max: 100 }));
        must(world.insert(dummy, og.Hurt, { knockback: 5, applyKnockback: true }));
        must(world.insert(dummy, og.Velocity, {}));
        const body = must(world.spawn({ parent: dummy }));
        must(world.insert(body, og.HurtVolume, { owner: dummy, team: 2, shape: "sphere", radius: 1, zone: 0, multiplier: 1.0 }));
        const head = must(world.spawn({ parent: dummy }));
        must(world.insert(head, og.HurtVolume, { owner: dummy, team: 2, shape: "sphere", radius: 1, zone: 1, multiplier: 2.5 }));

        const bolt = must(world.spawn({ name: "bolt", position: { x: 0, y: 0, z: 0 } }));
        must(world.insert(bolt, og.HitVolume, { shape: "sphere", radius: 0.5, team: 1, active: true }));
        must(world.insert(bolt, og.Projectile, { damage: 20, pierce: 1 }));

        // Defender with Guard for parry + poise break tests.
        const knight = must(world.spawn({ name: "knight" }));
        must(world.insert(knight, og.Health, { value: 100, max: 100 }));
        must(world.insert(knight, og.Hurt, { staggerTicks: 5 }));
        must(world.insert(knight, og.Guard, { blocking: false, parryTicks: 4, damageScale: 0.25, poise: 30, maxPoise: 30, poiseRegen: 0, poiseBreakTicks: 20 }));

        const attacker = must(world.spawn({ name: "attacker" }));
        must(world.insert(attacker, og.Hurt, { staggerTicks: 10 }));
      },
    }),
  );
  const w = engine.world;
  const dummy = w.find("dummy") as Entity;
  const knight = w.find("knight") as Entity;
  const attacker = w.find("attacker") as Entity;

  // Tick 1: og.play emits HitEvent (headshot 2.5x wins over torso 1.0x); Tick 2: og.combat resolves it; Tick 3: Watch observes Damaged.
  expect(engine.advance(3).ok).toBeTrue();
  expect(must(w.get(dummy, og.Health)).value).toBeCloseTo(50, 3);
  expect(must(w.resource(Tally)).damagedZone).toBe(1);

  // og.combat pushes the target with og.Damaged.knockback the tick after the hit, whoever dealt it.
  must(og.combat.damage(w, { target: dummy, amount: 10, normal: { x: 1, y: 0, z: 0 } }));
  expect(must(w.get(dummy, og.Velocity)).linear.x).toBeCloseTo(0, 3);
  expect(engine.advance(1).ok).toBeTrue();
  expect(must(w.get(dummy, og.Velocity)).linear.x).toBeCloseTo(-5, 3);

  // Guard rising edge opens 4-tick parry window -> perfect parry deals 0 damage and staggers attacker.
  must(w.set(knight, og.Guard, { blocking: true }));
  expect(engine.advance(1).ok).toBeTrue();
  expect(must(og.combat.damage(w, { target: knight, source: attacker, amount: 25 }))).toBeFalse();
  expect(must(w.get(knight, og.Health)).value).toBeCloseTo(100, 3);
  expect(must(w.get(attacker, og.Hurt)).staggeredUntil).toBeGreaterThan(w.tick);

  // Wait for parry window to expire -> blocked hit deals 25% damage (10) and breaks poise (30 - 40 <= 0).
  expect(engine.advance(5).ok).toBeTrue();
  expect(must(og.combat.damage(w, { target: knight, source: attacker, amount: 40 }))).toBeTrue();
  expect(must(w.get(knight, og.Health)).value).toBeCloseTo(90, 3);
  expect(must(w.get(knight, og.Guard)).poise).toBe(0);
  expect(must(w.get(knight, og.Guard)).blocking).toBeFalse();
  expect(engine.advance(1).ok).toBeTrue();
  expect(must(w.resource(Tally)).parried).toBe(1);
  expect(must(w.resource(Tally)).poiseBroken).toBe(1);
  engine.destroy();
});

test("a guarded strike is reported where it meets og.Guard.volume", () => {
  const Met = defineResource("GuardVolumeMet", { parries: u32(), px: f32(), py: f32(), pz: f32(), blocks: u32(), bx: f32(), by: f32(), bz: f32() });
  const Watch = defineSystem("WatchGuardVolume", { reads: [og.Parried, og.Damaged], writes: [Met], after: ["og.combat"] }, (_q, _t, world) => {
    const m = must(world.resource(Met));
    for (const p of world.events(og.Parried)) Object.assign(m, { parries: m.parries + 1, px: p.point.x, py: p.point.y, pz: p.point.z });
    for (const d of world.events(og.Damaged)) Object.assign(m, { blocks: m.blocks + 1, bx: d.point.x, by: d.point.y, bz: d.point.z });
  });
  const engine = start(
    og.game({
      resources: [Met],
      systems: [...og.systems.combat, Watch],
      start(world: World) {
        const knight = must(world.spawn({ name: "knight", position: { x: 5, y: 0, z: -2 } }));
        must(world.insert(knight, og.Health, { value: 100, max: 100 }));
        must(world.insert(knight, og.Hurt, {}));
        const body = must(world.spawn({ parent: knight, position: { x: 0, y: 1, z: 0 } }));
        must(world.insert(body, og.HurtVolume, { owner: knight, team: 2, shape: "sphere", radius: 0.5 }));
        // A blade held level across the front: a capsule along x, 1.5 m up and 0.6 m out.
        const blade = must(world.spawn({ name: "blade", parent: knight, position: { x: 0, y: 1.5, z: 0.6 } }));
        must(world.insert(blade, og.HitVolume, { shape: "capsule", radius: 0.1, height: 1, quaternion: { x: 0, y: 0, z: Math.SQRT1_2, w: Math.SQRT1_2 }, team: 2, owner: knight }));
        must(world.insert(knight, og.Guard, { parryTicks: 6, damageScale: 0.5, volume: blade }));
        for (const [name, x, y, z] of [["first", 5.2, 1.3, -1.5], ["second", 4.7, 0.9, -1.3]] as const) {
          const bolt = must(world.spawn({ name, position: { x, y, z } }));
          must(world.insert(bolt, og.HitVolume, { shape: "sphere", radius: 0.3, team: 1 }));
          must(world.insert(bolt, og.Projectile, { damage: 20, pierce: 1 }));
        }
      },
    }),
  );
  const w = engine.world;
  const knight = w.find("knight") as Entity;

  // The guard goes up; a bolt meets the body inside the parry window.
  must(w.set(knight, og.Guard, { blocking: true }));
  expect(engine.advance(1).ok).toBeTrue();
  must(w.set(w.find("first") as Entity, og.HitVolume, { active: true }));
  expect(engine.advance(3).ok).toBeTrue();
  const parried = must(w.resource(Met));
  expect(parried.parries).toBe(1);
  // The blade's axis is nearest the bolt at (5.2, 1.5, -1.4); its surface is 0.1 m from there towards the bolt's centre.
  expect(parried.px).toBeCloseTo(5.2, 4);
  expect(parried.py).toBeCloseTo(1.5 - 0.1 * (0.2 / Math.hypot(0.2, 0.1)), 4);
  expect(parried.pz).toBeCloseTo(-1.4 - 0.1 * (0.1 / Math.hypot(0.2, 0.1)), 4);

  // Past the window the guard only blocks: the hit's point is on the blade too.
  expect(engine.advance(6).ok).toBeTrue();
  must(w.set(w.find("second") as Entity, og.HitVolume, { active: true }));
  expect(engine.advance(3).ok).toBeTrue();
  const blocked = must(w.resource(Met));
  expect(blocked.parries).toBe(1);
  expect(blocked.blocks).toBe(1);
  expect(must(w.get(knight, og.Health)).value).toBeCloseTo(90, 3);
  expect(blocked.bx).toBeCloseTo(4.7, 4);
  expect(blocked.by).toBeCloseTo(1.5 - 0.1 * (0.6 / Math.hypot(0.6, 0.1)), 4);
  expect(blocked.bz).toBeCloseTo(-1.4 + 0.1 * (0.1 / Math.hypot(0.6, 0.1)), 4);
  engine.destroy();
});

test("Wave 3: og.play tags/attrs/smart-objects/EQS/tickets/facts/rules and og.inventory equip", () => {
  const engine = start(
    og.game({
      systems: [...og.systems.inventory],
      start(world: World) {
        const hero = must(world.spawn({ name: "hero", position: { x: 0, y: 0, z: 0 } }));
        const bench = must(world.spawn({ name: "bench", position: { x: 2, y: 0, z: 0 } }));
        const sword = must(world.spawn({ name: "sword" }));
        must(world.insert(sword, og.Equipment, { slot: "mainHand", attr: "attackPower", bonus: 15, bone: "hand_r" }));

        must(og.play.attrDefine(world, { entity: hero, name: "attackPower", base: 10, min: 0, max: 100 }));
        must(og.play.attrDefine(world, { entity: hero, name: "stamina", base: 50, min: 0, max: 100 }));
        must(og.play.smartRegister(world, {
          entity: bench,
          tag: "Affordance.Bench",
          slots: [{ offset: { x: 0, y: 0, z: 0 }, forward: { x: 0, y: 0, z: 1 }, requiredTags: ["Role.Hero"], blockedTags: [] }],
        }));
        must(og.play.factSet(world, 0 as Entity, "weather", "rain"));
        must(og.play.factSet(world, hero, "hpPct", 20));
        must(og.play.ruleAdd(world, {
          id: "generic",
          concept: "bark_hurt",
          priority: 0,
          criteria: [{ key: "weather", op: "eq", value: "rain" }],
          response: "hurt_rain",
        }));
        must(og.play.ruleAdd(world, {
          id: "critical",
          concept: "bark_hurt",
          priority: 0,
          criteria: [
            { key: "weather", op: "eq", value: "rain" },
            { key: "hpPct", op: "max", value: 25 },
          ],
          response: "hurt_critical_rain",
        }));
      },
    }),
  );
  const w = engine.world;
  const hero = w.find("hero") as Entity;
  const bench = w.find("bench") as Entity;
  const sword = w.find("sword") as Entity;

  // Attributes + Equipment equip/unequip.
  expect(og.play.attrGet(w, hero, "attackPower")).toBeCloseTo(10, 4);
  expect(og.inventory.equip(w, hero, sword).ok).toBeTrue();
  expect(og.play.attrGet(w, hero, "attackPower")).toBeCloseTo(25, 4);
  expect(must(w.get(sword, og.Equipment)).equippedBy).toBe(hero);
  expect(must(w.get(sword, og.Parent)).entity).toBe(hero);
  expect(og.inventory.unequip(w, sword).ok).toBeTrue();
  expect(og.play.attrGet(w, hero, "attackPower")).toBeCloseTo(10, 4);
  expect(w.has(sword, og.Parent)).toBeFalse();

  // Stamina spend & restore.
  expect(must(og.play.attrSpend(w, hero, "stamina", 20))).toBeTrue();
  expect(og.play.attrCurrent(w, hero, "stamina")).toBeCloseTo(30, 4);
  expect(must(og.play.attrRestore(w, hero, "stamina", 15))).toBeCloseTo(15, 4);

  // Smart objects: blocked without required tag, then claimable once tag added.
  expect(must(og.play.smartFind(w, { center: { x: 0, y: 0, z: 0 }, radius: 5, tag: "Affordance", user: hero })).length).toBe(0);
  must(og.play.tagAdd(w, hero, "Role.Hero"));
  const found = must(og.play.smartFind(w, { center: { x: 0, y: 0, z: 0 }, radius: 5, tag: "Affordance", user: hero }));
  expect(found.length).toBe(1);
  expect(found[0]!.object).toBe(bench);
  expect(must(og.play.smartClaim(w, bench, hero, -1, 2))).toBe(0);
  // After 2 moving ticks, timed claim expires automatically.
  expect(engine.advance(2).ok).toBeTrue();
  expect(must(og.play.smartFind(w, { center: { x: 0, y: 0, z: 0 }, radius: 5, tag: "Affordance", user: hero })).length).toBe(1);

  // EQS + Attack tickets + Surface matrix + Facts/Rules.
  const pts = must(og.play.eqsQuery(w, {
    origin: { x: 0, y: 0, z: 0 },
    target: { x: 0, y: 0, z: 5 },
    targetForward: { x: 0, y: 0, z: 1 },
    mode: "ring",
    innerRadius: 2,
    outerRadius: 4,
    rings: 2,
    pointsPerRing: 8,
    idealDistance: 3,
    distanceWeight: 1,
    facingWeight: -1,
    limit: 4,
  }));
  expect(pts.length).toBe(4);
  expect(must(og.play.ticketRequest(w, hero, bench, 1, 1, 2))).toBeTrue();
  expect(must(og.play.ticketRequest(w, hero, sword, 1, 1, 2))).toBeFalse();
  expect(must(og.play.ticketRelease(w, hero, bench))).toBeTrue();
  expect(must(og.play.ticketRequest(w, hero, sword, 1, 1, 2))).toBeTrue();

  expect(og.play.ruleMatch(w, hero, "bark_hurt")?.response).toBe("hurt_critical_rain");

  // Snapshot + restore preserves og.play state.
  const snap = must(w.snapshot());
  must(og.play.factSet(w, hero, "hpPct", 95));
  expect(og.play.ruleMatch(w, hero, "bark_hurt")?.response).toBe("hurt_rain");
  expect(w.restore(snap).ok).toBeTrue();
  expect(og.play.ruleMatch(w, hero, "bark_hurt")?.response).toBe("hurt_critical_rain");
  engine.destroy();
});

test("og.PathFollower goes along a path by its length, wraps or finishes at an end, and faces along it", () => {
  const engine = start(
    og.game({
      start(world: World) {
        // An L of a 3 m and a 4 m leg: even steps of distance are not even steps of its points.
        const path = must(og.path.create(world, { kind: "linear", points: [{ x: 0, y: 0, z: 0 }, { x: 3, y: 0, z: 0 }, { x: 3, y: 0, z: 4 }] }));
        const follow = (name: string, desc: object) =>
          must(world.insert(must(world.spawn({ name })), og.PathFollower, { path, speed: 6, ...desc }));
        follow("loops", { distance: 6.5 });
        follow("ends", { distance: 6.5, loop: false });
        follow("returns", { distance: 0.5, loop: false, speed: -6 });
        follow("holds", { distance: 2, playing: false });
        follow("shifted", { distance: 3.5, offset: { x: 1, y: 0, z: 0 } });
        follow("aligned", { distance: 0.5, offset: { x: 1, y: 0, z: 0 }, align: true });
      },
    }),
  );
  const w = engine.world;
  const at = (name: string) => {
    const e = w.find(name) as Entity;
    const { position, quaternion } = must(w.get(e, og.Transform));
    return { x: position.x, z: position.z, yaw: 2 * Math.atan2(quaternion.y, quaternion.w), ...must(w.get(e, og.PathFollower)) };
  };
  // 6 m/s at 60 ticks a second: 0.1 m a tick.
  expect(engine.advance(4).ok).toBeTrue();
  expect(at("ends").z).toBeCloseTo(3.9, 3);
  expect(at("ends").finished).toBeFalse();
  expect(at("returns").x).toBeCloseTo(0.1, 3);
  expect(at("returns").finished).toBeFalse();
  expect(engine.advance(6).ok).toBeTrue();
  expect(at("loops").distance).toBeCloseTo(0.5, 3);
  expect(at("loops").x).toBeCloseTo(0.5, 3);
  expect(at("loops").z).toBeCloseTo(0, 3);
  expect(at("loops").finished).toBeFalse();
  expect(at("ends")).toMatchObject({ x: 3, z: 4, distance: 7, finished: true });
  expect(at("returns")).toMatchObject({ x: 0, z: 0, distance: 0, finished: true });
  expect(at("holds")).toMatchObject({ x: 0, z: 0, distance: 2 });
  // The offset is in world axes, or with align in the path's: its right is world +Z on the first leg, -X on the second.
  expect(at("shifted").x).toBeCloseTo(4, 3);
  expect(at("shifted").z).toBeCloseTo(1.5, 3);
  expect(at("shifted").yaw).toBeCloseTo(0, 3);
  expect(at("aligned").x).toBeCloseTo(1.5, 3);
  expect(at("aligned").z).toBeCloseTo(1, 3);
  expect(at("aligned").yaw).toBeCloseTo(Math.PI / 2, 3);
  expect(engine.advance(30).ok).toBeTrue();
  expect(at("aligned").x).toBeCloseTo(2, 3);
  expect(at("aligned").z).toBeCloseTo(1.5, 3);
  expect(at("aligned").yaw).toBeCloseTo(0, 3);
  // Writing the distance moves it there.
  must(w.set(w.find("ends") as Entity, og.PathFollower, { distance: 2 }));
  expect(engine.advance(1).ok).toBeTrue();
  expect(at("ends").x).toBeCloseTo(2.1, 3);
  expect(at("ends").finished).toBeFalse();
  engine.destroy();
});

test("a timeline sends each marker it plays over and its end once; a seek passes markers in silence", () => {
  const root = testTempDir("og-timeline-events-");
  try {
    const write = (path: string, text: string) => {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), text);
    };
    write("og-project.json", '{ "engine": "0.1.1" }\n');
    write("project.ts", `import { defineProject } from "@origingame/engine/author";
export default defineProject({ name: "Timeline events", id: "timeline-events", entry: "main.ts", create: { form: "3d" }, tick: 60 });
`);
    write("main.ts", 'import { og } from "@origingame/engine";\nexport default og.game({ start(world) { og.load.timeline(world, "base/cutscene"); } });\n');
    write("content/cutscene.ts", `import { file } from "@origingame/engine/author";
export default file.timeline({ name: "Cutscene", duration: 0.5, tracks: [
  { kind: "marker", keys: [{ time: 0.125, value: { name: "door" } }, { time: 0.375, value: { name: "bell" } }] },
] });
`);
    cookProject(root, resolve(dirname(fileURLToPath(import.meta.url)), "../../.."));

    // What each timeline sent, by the entity its events name.
    const sent: Record<string, string[]> = { once: [], loops: [], jumps: [] };
    const Watch = defineSystem("WatchTimelines", { reads: [og.TimelineMarker, og.TimelineEnded] }, (_q, _t, world) => {
      const names = new Map(Object.keys(sent).map((name) => [world.find(name), name]));
      for (const m of world.events(og.TimelineMarker)) sent[names.get(m.entity)!]!.push(`${m.name}@${m.time}`);
      for (const end of world.events(og.TimelineEnded)) sent[names.get(end.entity)!]!.push("end");
    });
    const engine = must(createEngine(og.game({
      systems: [Watch],
      start(world: World) {
        const asset = must(og.load.timeline(world, "base/cutscene"));
        for (const name of Object.keys(sent)) {
          const e = must(world.spawn({ name }));
          must(world.insert(e, og.Timeline, { asset, loop: name === "loops" }));
          must(og.timeline.play(world, e));
        }
        must(og.timeline.seek(world, world.find("jumps") as Entity, 0.25));
      },
    }) as unknown as GameToken, { root }));
    try {
      // Every one has played its first 0.2 s: `jumps` from 0.25 s on.
      expect(engine.advance(12).ok).toBeTrue();
      expect(sent).toEqual({ once: ["door@0.125"], loops: ["door@0.125"], jumps: ["bell@0.375"] });
      // 75 ticks are two and a half passes: past the third's first marker, short of its second.
      expect(engine.advance(63).ok).toBeTrue();
      const pass = ["door@0.125", "bell@0.375"];
      expect(sent).toEqual({ once: [...pass, "end"], loops: [...pass, ...pass, "door@0.125"], jumps: ["bell@0.375", "end"] });
      expect(must(engine.world.get(engine.world.find("once") as Entity, og.Timeline)).playing).toBeFalse();
      expect(must(engine.world.get(engine.world.find("loops") as Entity, og.Timeline)).playing).toBeTrue();
    } finally {
      engine.destroy();
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("og.exhaust burns under full throttle at high revs, and pops as the driver lifts off or shifts", () => {
  // Hung in the air, so that the revs are what the test makes them.
  const car = (vehicle: object, speed: number) => {
    const engine = start(
      og.game({
        systems: [...og.systems.exhaust],
        start(world: World) {
          const e = must(world.spawn({ name: "car", position: { x: 0, y: 50, z: 0 } }));
          must(world.insert(e, og.RigidBody, { mass: 1200, gravityScale: 0 }));
          must(world.insert(e, og.Collider, { shape: "box" }));
          must(world.insert(e, og.Velocity, { linear: { x: 0, y: 0, z: speed } }));
          must(world.insert(e, og.Vehicle, { aeroDrag: 0, ...vehicle }));
          must(world.insert(must(world.spawn({ name: "pipe", parent: e })), og.Exhaust, { rest: 0.1 }));
        },
      }),
    );
    return (fields: object, ticks: number) => {
      must(engine.world.set(engine.world.find("car") as Entity, og.Vehicle, fields));
      expect(engine.advance(ticks).ok).toBeTrue();
      const { lit, pops } = must(engine.world.get(engine.world.find("pipe") as Entity, og.Exhaust));
      return { lit, pops };
    };
  };
  const fast = car({ maxSpeed: 40 }, 32);
  expect(fast({ throttle: 0.5 }, 4)).toEqual({ lit: 0, pops: 0 });
  // Lifting off after no pull is silent; after one it pops once.
  expect(fast({ throttle: 0 }, 4)).toEqual({ lit: 0, pops: 0 });
  expect(fast({ throttle: 1 }, 4)).toEqual({ lit: 1, pops: 0 });
  expect(fast({ throttle: 0 }, 30)).toEqual({ lit: 0, pops: 1 });
  const slow = car({ maxSpeed: 40 }, 8);
  expect(slow({ throttle: 1 }, 4)).toEqual({ lit: 0, pops: 0 });
  expect(slow({ throttle: 0 }, 4)).toEqual({ lit: 0, pops: 0 });
  // A manual gearbox at the top of its revs: each change of gear pops.
  const geared = car({ model: "drivetrain", automatic: false, engineInertia: 0.1, clutchStrength: 600, gear: 1 }, 0);
  expect(geared({ throttle: 1 }, 120)).toEqual({ lit: 1, pops: 0 });
  expect(geared({ gear: 2 }, 2).pops).toBe(1);
});
