// Contract tests of og.systems.encounter: what a wave spends and when the
// next comes, which places are refused and why, how the players' state paces
// it, the goals, each player's own return, and one hash however it is run.
import { beforeAll, expect, test } from "bun:test";
import { og, defineHook, type AnyComponent, type Entity, type Value, type Vector3, type World } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";

beforeAll(() => {
  loadNativeHost();
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const Dress = defineHook("Dress", og.EncounterMember, { on: "add", writes: [og.Health] }, (world, e) => {
  must(world.insert(e, og.Health, { value: 10, max: 10 }));
});

/** A 60 m floor with nothing on it but what `build` puts there. */
function start(build: (world: World) => void, tables = true): Engine {
  return must(
    createEngine(
      og.game({
        systems: [...og.systems.combat, ...og.systems.encounter],
        hooks: [Dress],
        seed: 7,
        start(world) {
          const floor = must(world.spawn({ position: { x: 0, y: -0.5, z: 0 } }));
          must(world.insert(floor, og.Collider, { shape: "box", size: { x: 60, y: 1, z: 60 } }));
          if (tables) spots(world, [{ x: 0, z: 20, capacity: 64 }]);
          build(world);
        },
      }) as unknown as GameToken,
    ),
  );
}

type SpotAt = { x: number; z: number; capacity?: number; size?: Vector3; kind?: string };
function spots(world: World, rows: SpotAt[]): void {
  must(og.table.replace(world, "spots", {
    rows: rows.map(({ x, z, capacity = 1, size = { x: 0, y: 0, z: 0 }, kind = "spawn" }, i) => ({ id: `s${i}`, values: { kind, position: { x, y: 0, z }, capacity, size } })),
  }, og.Spot));
}

function put<C extends AnyComponent>(world: World, component: C, value: Partial<Value<C>>, at?: Vector3): Entity {
  const e = must(world.spawn(at ? { position: at } : { bare: true }));
  must(world.insert(e, component, value));
  return e;
}

function player(world: World, x: number, z: number, value: Partial<Value<typeof og.Respawn>> = {}): Entity {
  const e = put(world, og.EncounterPlayer, {}, { x, y: 0, z });
  must(world.insert(e, og.Health, { value: 100, max: 100 }));
  must(world.insert(e, og.Respawn, value));
  return e;
}

function fight(world: World, waves: Partial<Value<typeof og.EncounterWave>>[], value: Partial<Value<typeof og.Encounter>> = {}, rule: Partial<Value<typeof og.EncounterSpawns>> = {}, kind: Partial<Value<typeof og.EncounterKind>> = {}): Entity {
  const k = put(world, og.EncounterKind, kind);
  const e = put(world, og.Encounter, { ...value, waves: waves.map((w) => put(world, og.EncounterWave, { kinds: [k], ...w })) });
  must(world.insert(e, og.EncounterSpawns, { table: "spots", place: "spawn", ...rule }));
  return e;
}

/** Those who live. */
const members = (w: World) => must(og.play.entitiesWith(w, "og.EncounterMember")).filter((m) => !must(w.get(m, og.Health)).dead);
const run = (engine: Engine, ticks: number) => {
  const r = engine.advance(ticks);
  if (!r.ok) throw new Error(r.reason);
};
const kill = (w: World, e: Entity) => must(og.combat.damage(w, { target: e, amount: 1e6 }));

test("a wave spends its budget in groups on time, under the cap, and the next begins when it is cleared down", () => {
  let e = 0 as Entity;
  const engine = start((world) => {
    player(world, 0, -20);
    e = fight(world, [{ budget: 7, group: 3, everyTicks: 30, restTicks: 10, nextAtAlive: 1 }, { budget: 4, group: 4 }], { maxAlive: 3 }, {}, { cost: 1.5 });
  });
  const w = engine.world;
  run(engine, 9);
  expect(members(w).length).toBe(0);
  run(engine, 1);
  expect(members(w).length).toBe(3);
  // At the cap the next group waits, and comes as soon as one falls, if it is due.
  must(w.despawn(members(w)[0]!));
  run(engine, 29);
  expect(members(w).length).toBe(2);
  run(engine, 1);
  expect(members(w).length).toBe(3);
  // 7 at 1.5 each buys four; the 1 left over buys none, so the wave is spent.
  must(w.despawn(members(w)[0]!));
  run(engine, 200);
  expect(og.encounter.view(w, e)).toMatchObject({ wave: 1, waves: 2, alive: 2, fallen: 2, state: "running" });
  kill(w, members(w)[0]!);
  run(engine, 3);
  // Two of the second wave, over the one left of the first: the budget's, not the group's.
  expect(og.encounter.view(w, e)).toMatchObject({ wave: 2, alive: 3, fallen: 3 });
  // Falling and being despawned count alike.
  for (const m of members(w)) must(w.despawn(m));
  run(engine, 2);
  expect(og.encounter.view(w, e)).toMatchObject({ state: "won", alive: 0, fallen: 6 });
  engine.destroy();
});

test("a place in a wall, in sight, too near or full is refused by name", () => {
  const refusal = (build: (world: World) => Partial<Value<typeof og.EncounterSpawns>>, rows: SpotAt[], group = 1, kind: Partial<Value<typeof og.EncounterKind>> = {}) => {
    let e = 0 as Entity;
    const engine = start((world) => {
      spots(world, rows);
      player(world, 0, 0);
      e = fight(world, [{ budget: group, group }], {}, build(world), kind);
    }, false);
    run(engine, 5);
    const v = must(engine.world.get(e, og.Encounter));
    const held = og.encounter.view(engine.world, e)!.held;
    engine.destroy();
    return { refusal: v.refusal, alive: v.alive, held };
  };
  const wall = (world: World, x: number, z: number) => void put(world, og.Collider, { shape: "box", size: { x: 6, y: 6, z: 1 } }, { x, y: 3, z });

  expect(refusal(() => ({}), [{ x: 0, z: 20 }])).toEqual({ refusal: "none", alive: 1, held: "" });
  expect(refusal((w) => (wall(w, 0, 20), {}), [{ x: 0, z: 20 }])).toMatchObject({ refusal: "blocked", alive: 0 });
  expect(refusal(() => ({ minDistance: 25 }), [{ x: 0, z: 20 }])).toMatchObject({ refusal: "near", alive: 0 });
  expect(refusal(() => ({ maxDistance: 15 }), [{ x: 0, z: 20 }])).toMatchObject({ refusal: "far", alive: 0 });
  expect(refusal(() => ({ sight: 30 }), [{ x: 0, z: 20 }])).toMatchObject({ refusal: "seen", alive: 0 });
  // Behind a wall, past what the player sees, or behind a player who looks along +z, the same place will do.
  expect(refusal((w) => (wall(w, 0, 10), { sight: 30 }), [{ x: 0, z: 20 }]).alive).toBe(1);
  expect(refusal(() => ({ sight: 15 }), [{ x: 0, z: 20 }]).alive).toBe(1);
  expect(refusal(() => ({ sight: 30, sightCone: 90 }), [{ x: 0, z: -20 }]).alive).toBe(1);
  expect(refusal(() => ({ sight: 30, sightCone: 90 }), [{ x: 0, z: 20 }])).toMatchObject({ refusal: "seen", alive: 0 });
  // One stands on a point of capacity 1; the second waits.
  expect(refusal(() => ({}), [{ x: 0, z: 20 }], 2)).toMatchObject({ refusal: "full", alive: 1 });
  const none = refusal(() => ({ place: "attic" }), [{ x: 0, z: 20 }]);
  expect(none).toMatchObject({ refusal: "noPlace", alive: 0 });
  expect(none.held).toContain("no og.Spot row of that kind");

  // Over a nav: off it, and on an island no path leaves.
  const nav = (world: World, cut: boolean, chair = false) => {
    const blocked = [{ min: { x: -3, y: 0, z: 17 }, max: { x: 3, y: 3, z: 23 } }];
    if (chair) blocked.push({ min: { x: -0.4, y: 0, z: -0.4 }, max: { x: 0.4, y: 3, z: 0.4 } });
    if (cut) blocked.splice(0, 1, { min: { x: -30, y: 0, z: 10 }, max: { x: 30, y: 3, z: 12 } });
    return must(og.nav.build(world, { min: { x: -30, y: 0, z: -30 }, max: { x: 30, y: 3, z: 30 }, blocked })).mesh;
  };
  expect(refusal((w) => ({ nav: nav(w, false) }), [{ x: 0, z: 20 }])).toMatchObject({ refusal: "unwalkable", alive: 0 });
  expect(refusal((w) => ({ nav: nav(w, true) }), [{ x: 0, z: 20 }])).toMatchObject({ refusal: "unreachable", alive: 0 });
  // Nor for a player sat on a chair the nav goes round.
  expect(refusal((w) => ({ nav: nav(w, true, true) }), [{ x: 0, z: 20 }])).toMatchObject({ refusal: "unreachable", alive: 0 });
  expect(refusal((w) => ({ nav: nav(w, false) }), [{ x: 10, z: 20 }]).alive).toBe(1);

  // A door is the one way through: shut, only a kind that opens doors comes from behind it.
  const door = (open: boolean, opensDoors: boolean, kind: "door" | "jump" = "door") => refusal((w) => {
    const mesh = nav(w, true);
    must(og.nav.setLink(w, mesh, 1, { start: { x: 0, y: 0, z: 9 }, end: { x: 0, y: 0, z: 13 }, kind, open }));
    return { nav: mesh };
  }, [{ x: 0, z: 20 }], 1, { opensDoors });
  expect(door(false, true)).toEqual({ refusal: "none", alive: 1, held: "" });
  expect(door(false, false)).toMatchObject({ refusal: "unreachable", alive: 0 });
  expect(door(true, false).alive).toBe(1);
  expect(door(false, true, "jump")).toMatchObject({ refusal: "unreachable", alive: 0 });
});

test("without a table they come from anywhere on the nav between the two distances, never overlapping, none in a wall", () => {
  let e = 0 as Entity;
  const box = { min: { x: 4, y: 0, z: -30 }, max: { x: 30, y: 3, z: 30 } };
  const engine = start((world) => {
    player(world, 0, 0);
    const nav = must(og.nav.build(world, { min: { x: -30, y: 0, z: -30 }, max: { x: 30, y: 3, z: 30 }, blocked: [box] })).mesh;
    e = fight(world, [{ budget: 40, group: 8, everyTicks: 5 }], {}, { table: "", nav, minDistance: 8, maxDistance: 20, tries: 64 }, { radius: 0.5 });
  });
  run(engine, 200);
  const at = members(engine.world).map((m) => must(engine.world.get(m, og.Transform)).position);
  expect(at.length).toBe(40);
  for (const [i, p] of at.entries()) {
    const d = Math.hypot(p.x, p.z);
    expect(d).toBeGreaterThanOrEqual(8);
    expect(d).toBeLessThanOrEqual(20);
    // The nav keeps its agent's 0.4 m from the wall.
    expect(p.x).toBeLessThanOrEqual(4 - 0.35);
    for (const q of at.slice(i + 1)) expect(Math.hypot(p.x - q.x, p.z - q.z)).toBeGreaterThanOrEqual(0.999);
  }
  expect(og.encounter.view(engine.world, e)!.alive).toBe(40);
  engine.destroy();
});

test("a hurt player is sent fewer, a rest stops them, and health lost lately is forgotten", () => {
  const came = (lose: number, pacing: Partial<Value<typeof og.EncounterPacing>>, ticks = 600) => {
    let e = 0 as Entity, p = 0 as Entity;
    const engine = start((world) => {
      p = player(world, 0, -20);
      must(world.set(p, og.EncounterPlayer, { fade: 1 }));
      e = fight(world, [{ income: 1, incomeTicks: 6000, everyTicks: 60 }]);
      must(world.insert(e, og.EncounterPacing, pacing));
    });
    run(engine, 1);
    must(og.combat.damage(engine.world, { target: p, amount: lose }));
    run(engine, ticks);
    const v = must(engine.world.get(e, og.Encounter));
    const s = must(engine.world.get(e, og.EncounterPacing));
    engine.destroy();
    return { spawned: v.spawned, stress: s.stress, resting: s.resting };
  };
  const half = { missingHealth: 1, eager: 1, calm: 0 };
  expect(came(0, half).spawned).toBeGreaterThanOrEqual(9);
  const slowed = came(50, half);
  expect(slowed.stress).toBeCloseTo(0.5, 2);
  expect(slowed.spawned).toBeGreaterThanOrEqual(4);
  expect(slowed.spawned).toBeLessThanOrEqual(5);
  expect(came(80, { missingHealth: 1, restAt: 0.7, resumeAt: 0.5 }, 200)).toMatchObject({ spawned: 0, resting: true });
  // A player who cannot heal is not left waiting for good, and that rest does not begin again at once.
  const waited = came(80, { missingHealth: 1, restAt: 0.7, resumeAt: 0.5, maxRestTicks: 60 }, 300);
  expect(waited).toMatchObject({ resting: false });
  expect(waited.spawned).toBeGreaterThanOrEqual(3);
  // The blow is a second old at most: five seconds on it weighs nothing, and the rest is over.
  const over = came(80, { recentHurt: 1, restAt: 0.7, resumeAt: 0.5 }, 300);
  expect(over.stress).toBeLessThan(0.01);
  expect(over.spawned).toBeGreaterThanOrEqual(3);
});

test("goals count, come one after another, and win or lose the encounter", () => {
  let e = 0 as Entity, hold = 0 as Entity, reach = 0 as Entity, p = 0 as Entity, extra = 0 as Entity;
  const engine = start((world) => {
    p = player(world, 0, 0);
    e = fight(world, [{ budget: 1, restTicks: 40 }], {}, {});
    hold = put(world, og.Goal, { kind: "hold", encounter: e, ticks: 20, decay: 2, contested: true, size: { x: 4, y: 2, z: 4 } }, { x: 0, y: 0, z: 0 });
    reach = put(world, og.Goal, { kind: "reach", encounter: e, after: hold, size: { x: 4, y: 2, z: 4 } }, { x: 9, y: 0, z: 0 });
    extra = put(world, og.Goal, { kind: "survive", encounter: e, ticks: 1e6, limitTicks: 25, optional: true });
  });
  const w = engine.world;
  const goal = (g: Entity) => must(w.get(g, og.Goal));
  run(engine, 10);
  expect(goal(hold)).toMatchObject({ state: "active", count: 10 });
  expect(goal(reach).state).toBe("waiting");
  must(w.set(p, og.Transform, { position: { x: 9, y: 0, z: 0 } }));
  run(engine, 3);
  expect(goal(hold).count).toBe(4);
  must(w.set(p, og.Transform, { position: { x: 0, y: 0, z: 0 } }));
  run(engine, 16);
  expect(goal(hold).state).toBe("done");
  // The optional one ran out: that loses nothing.
  expect(goal(extra).state).toBe("failed");
  expect(og.encounter.view(w, e)!.state).toBe("running");
  must(w.set(p, og.Transform, { position: { x: 9, y: 0, z: 0 } }));
  run(engine, 2);
  expect(og.encounter.view(w, e)!.state).toBe("won");
  engine.destroy();

  let subject = 0 as Entity;
  const lost = start((world) => {
    player(world, 0, 0);
    e = fight(world, [{ budget: 1 }]);
    subject = put(world, og.Health, { value: 5, max: 5 }, { x: 5, y: 0, z: 0 });
    put(world, og.Goal, { kind: "escort", encounter: e, subject, size: { x: 2, y: 1, z: 2 } }, { x: 20, y: 0, z: 0 });
  });
  run(lost, 5);
  expect(og.encounter.view(lost.world, e)!.state).toBe("running");
  kill(lost.world, subject);
  run(lost, 1);
  expect(og.encounter.view(lost.world, e)!.state).toBe("lost");
  lost.destroy();
});

test("a goal and a respawn point stand where their og.Spot says, in the frame of their own entity", () => {
  let e = 0 as Entity, p = 0 as Entity;
  const engine = start((world) => {
    // 6 by 2 about (10, 0, 4), which a quarter turn of the entity puts at (4, 0, -10), 2 by 6.
    spots(world, [{ x: 0, z: 20, capacity: 64 }, { x: 10, z: 4, kind: "hold", size: { x: 6, y: 2, z: 2 } }]);
    const spot = must(og.table.row(world, "spots", "s1"));
    p = player(world, 0, 0, { waitTicks: 5 });
    e = fight(world, [{ budget: 1 }]);
    const turn = { x: 0, y: Math.SQRT1_2, z: 0, w: Math.SQRT1_2 };
    for (const [component, value] of [[og.Goal, { kind: "hold", encounter: e, ticks: 100, spot }], [og.RespawnPoint, { spot }]] as const) {
      const at = put(world, component, value, { x: 0, y: 0, z: 0 });
      must(world.set(at, og.Transform, { quaternion: turn }));
    }
  });
  const w = engine.world;
  const held = (x: number, z: number) => {
    must(w.set(p, og.Transform, { position: { x, y: 0, z } }));
    const before = og.encounter.view(w, e)!.goals[0]!.count;
    run(engine, 6);
    return og.encounter.view(w, e)!.goals[0]!.count > before;
  };
  expect(held(10, 4)).toBe(false);
  expect(held(6, -10)).toBe(false);
  expect(held(4, -12.5)).toBe(true);
  expect(held(0, 0)).toBe(false);
  kill(w, p);
  run(engine, 7);
  const back = must(w.get(p, og.Transform)).position;
  expect([back.x, back.z].map(Math.round)).toEqual([4, -10]);
  engine.destroy();
});

test("each player returns on its own, at its own last point, until its lives are gone; then the encounter is lost", () => {
  let a = 0 as Entity, b = 0 as Entity, e = 0 as Entity;
  const engine = start((world) => {
    a = player(world, 0, 0, { lives: 1, waitTicks: 30 });
    b = player(world, 5, 0, { lives: 1, waitTicks: 60 });
    put(world, og.RespawnPoint, { order: 2 }, { x: 10, y: 0, z: 0 });
    put(world, og.RespawnPoint, { order: 1, save: "gate" }, { x: -10, y: 0, z: 0 });
    e = fight(world, [{ budget: 1 }]);
  });
  const w = engine.world;
  const x = (p: Entity) => must(w.get(p, og.Transform)).position.x;
  const move = (p: Entity, to: number) => { must(w.set(p, og.Transform, { position: { x: to, y: 0, z: 0 } })); run(engine, 1); };
  move(a, 10);
  move(a, -10); // a lower point: a keeps the one it has
  move(b, -10);
  move(a, 20);
  move(b, 20);
  kill(w, a);
  kill(w, b);
  run(engine, 31);
  expect(must(w.get(a, og.Health))).toMatchObject({ dead: false, value: 100 });
  expect(x(a)).toBeCloseTo(10, 4);
  expect(must(w.get(b, og.Health)).dead).toBe(true);
  run(engine, 30);
  expect(x(b)).toBeCloseTo(-10, 4);
  kill(w, a);
  run(engine, 60);
  expect(must(w.get(a, og.Respawn))).toMatchObject({ lives: 0, out: true });
  expect(og.encounter.view(w, e)!.state).toBe("running");
  kill(w, b);
  run(engine, 2);
  expect(og.encounter.view(w, e)!.state).toBe("lost");
  // The point's checkpoint is the retry: both are back as they were.
  must(w.restoreCheckpoint("gate"));
  run(engine, 1);
  expect(og.encounter.view(w, e)!.state).toBe("running");
  expect(must(w.get(a, og.Respawn)).lives).toBe(1);
  engine.destroy();
});

test("one that is stuck out of sight is put at a new place", () => {
  let e = 0 as Entity;
  const engine = start((world) => {
    player(world, 0, -20);
    e = fight(world, [{ budget: 1 }], { strandedTicks: 60 }, { minDistance: 10 });
  });
  const w = engine.world;
  run(engine, 5);
  const m = members(w)[0]!;
  // It seeks and is held where it is: no nav system moves it out of a body with drive on and no speed.
  must(w.insert(m, og.NavAgent, { seeking: true, speed: 0, target: { x: 0, y: 0, z: -20 } }));
  run(engine, 50);
  expect(must(w.get(e, og.Encounter)).moved).toBe(0);
  run(engine, 20);
  expect(must(w.get(e, og.Encounter)).moved).toBe(1);
  expect(og.encounter.view(w, e)!.alive).toBe(1);
  engine.destroy();
});

test("a save restored mid-wave goes on to the hash the unbroken run has", () => {
  const build = (world: World) => {
    const p = player(world, 0, 0);
    const nav = must(og.nav.build(world, { min: { x: -30, y: 0, z: -30 }, max: { x: 30, y: 3, z: 30 }, blocked: [] })).mesh;
    const e = fight(world, [{ budget: 9, group: 2, everyTicks: 20 }, { budget: 5, income: 2, incomeTicks: 300, group: 3, everyTicks: 25, nextAfterTicks: 200 }], { endless: true, growth: 1.5, maxAlive: 12 }, { table: "", nav, minDistance: 6, maxDistance: 20 }, { weight: 2 });
    must(world.insert(e, og.EncounterPacing, { recentHurt: 1, killRate: -0.1, eager: 1.3, calm: 0.5 }));
    put(world, og.Goal, { kind: "eliminate", encounter: e, target: 1000 });
    return p;
  };
  const play = (engine: Engine, from: number, to: number) => {
    for (let t = from; t < to; t++) {
      const m = members(engine.world);
      if (t % 17 === 0 && m[0]) kill(engine.world, m[0]);
      run(engine, 1);
    }
  };
  const whole = start(build);
  play(whole, 0, 137);
  const save = must(whole.world.snapshot());
  play(whole, 137, 500);
  const hash = must(whole.world.snapshot());

  const other = start(build);
  play(other, 0, 40);
  must(other.world.restore(save));
  play(other, 137, 500);
  expect(must(other.world.snapshot())).toBe(hash);
  expect(must(whole.world.get(must(og.play.entitiesWith(whole.world, "og.Encounter"))[0]!, og.Encounter)).wave).toBeGreaterThanOrEqual(2);
  whole.destroy();
  other.destroy();
});

test("one that opens doors comes from behind a shut one, opens it and walks out to the player", () => {
  const play = (kind: Partial<Value<typeof og.EncounterKind>>, lever = false) => {
    let hinge = 0 as Entity;
    let e = 0 as Entity;
    const Walk = defineHook("Walk", og.EncounterMember, { on: "add", reads: [og.EncounterSpawns], writes: [og.EncounterMember, og.Health, og.NavAgent] }, (world, foe) => {
      must(world.insert(foe, og.Health, { value: 10, max: 10 }));
      must(world.insert(foe, og.NavAgent, { nav: must(world.get(e, og.EncounterSpawns)).nav, speed: 4, seeking: true, target: { x: 0, y: 0, z: 0 } }));
    });
    const engine = must(createEngine(og.game({
      systems: [...og.systems.interact, ...og.systems.combat, ...og.systems.encounter],
      hooks: [Walk],
      seed: 7,
      start(world) {
        spots(world, [{ x: 0, z: 20 }]);
        player(world, 0, 0);
        // A wall across the floor, a shut door the one way through.
        const nav = must(og.nav.build(world, { min: { x: -30, y: 0, z: -30 }, max: { x: 30, y: 3, z: 30 }, blocked: [{ min: { x: -30, y: 0, z: 10 }, max: { x: 30, y: 3, z: 12 } }] })).mesh;
        must(og.nav.setLink(world, nav, 1, { start: { x: 0, y: 0, z: 9 }, end: { x: 0, y: 0, z: 13 }, kind: "door", open: false }));
        const toggle = lever ? put(world, og.Toggle, {}) : (0 as Entity);
        hinge = put(world, og.Door, { mesh: nav, link: 1, swing: 1.5, toggle }, { x: -0.5, y: 0, z: 11 });
        e = fight(world, [{ budget: 1 }], {}, { nav }, kind);
      },
    }) as unknown as GameToken));
    const w = engine.world;
    run(engine, 5);
    const { alive, refusal } = must(w.get(e, og.Encounter));
    const open = [must(w.get(hinge, og.Door)).open];
    run(engine, 600);
    open.push(must(w.get(hinge, og.Door)).open);
    const at = members(w).map((m) => must(w.get(m, og.Transform)).position.z);
    engine.destroy();
    return { alive, refusal, open, at };
  };
  const out = play({ opensDoors: true });
  expect(out).toMatchObject({ alive: 1, refusal: "none", open: [false, true] });
  expect(out.at.length).toBe(1);
  expect(Math.abs(out.at[0]!)).toBeLessThan(1);
  expect(play({})).toEqual({ alive: 0, refusal: "unreachable", open: [false, false], at: [] });
  // A lever's door is not its to open: it waits on its own side.
  const held = play({ opensDoors: true }, true);
  expect(held).toMatchObject({ alive: 1, open: [false, false] });
  expect(held.at[0]!).toBeGreaterThan(12);
});
