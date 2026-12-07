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
import { og, defineResource, defineSystem, u32 } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";
import { ogBin } from "./support/og-bin.ts";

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
    { name: "gate", components: { "og.Door": { toggle: { entity: "plate" } } } },
    { name: "plate", components: { "og.Toggle": { on: true } } },
  ],
});
`,
    );
    writeFileSync(
      join(dir, "src/main.ts"),
      `import { og } from "@origingame/engine";
import { RefItem } from "./schema/items.ts";
export { RefItem } from "./schema/items.ts";
export default og.game({
  systems: [...og.systems.combat, ...og.systems.inventory, ...og.systems.interact],
  facts(world) {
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
      "0.2:expect:state:aStartersOk==1",
      "0.2:expect:state:bStartersOk==1",
      "0.2:expect:state:aVolumesOk==1",
      "0.2:expect:state:bVolumesOk==1",
      "0.2:expect:state:isolated==1",
      "0.2:expect:state:aLinkOk==1",
      "0.2:expect:state:bLinkOk==1",
      "0.2:expect:state:gateToggleOk==1",
      "0.2:expect:state:pickedUpHerbs==2",
      "0.2:expect:state:herbMaxStack==5",
      "0.2:expect:state:missingRows==0",
      "0.3:quit",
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
  const run = await runPlaytest({ commands: "0.2:quit" });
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
