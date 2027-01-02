// Physics through the TypeScript API on the native host: every physics
// component is adopted from the IDL by og-physics (a world with all of them
// assembles and steps), the controllers move by what a system sets and
// report through og.CharacterEvent, ropes, cloth, fluids and water are read
// back through og.physics, a body crossing water splashes it, the readouts
// refuse entities without the component, and a world with every feature runs
// twice to the same hash and returns to it after a restore.
import { beforeAll, expect, test } from "bun:test";
import { fileURLToPath } from "node:url";
import {
  og,
  defineResource,
  defineSystem,
  u32,
  CHARACTER_JUMPED,
  FABRIC_DENIM,
  FABRIC_SILK,
  PIN_TOP,
} from "@origingame/engine";
import type { World } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type CreateOptions, type Engine, type GameToken } from "../src/runtime.ts";
import { cookProject } from "./support/og-bin.ts";

beforeAll(() => {
  loadNativeHost();
});

function start(game: unknown, options: CreateOptions = {}): Engine {
  const r = createEngine(game as GameToken, options);
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function box(world: World, name: string, position: { x: number; y: number; z: number }, size: { x: number; y: number; z: number }) {
  const e = must(world.spawn({ name, position }));
  world.insert(e, og.Collider, { shape: "box", size });
  return e;
}

/** A 3D world with a joint, a character, a vehicle, a rope, cloth, water and a ragdoll-free crate. */
function world3d(world: World): void {
  box(world, "floor", { x: 0, y: -0.5, z: 0 }, { x: 60, y: 1, z: 60 });
  const hero = must(world.spawn({ name: "hero", position: { x: 0, y: 1, z: 0 } }));
  world.insert(hero, og.Collider, { shape: "capsule", radius: 0.3, height: 1 });
  world.insert(hero, og.CharacterController, { move: { x: 2, y: 0, z: 0 } });
  const door = must(world.spawn({ name: "door", position: { x: -5, y: 1, z: 3 } }));
  world.insert(door, og.RigidBody);
  world.insert(door, og.Collider, { shape: "box", size: { x: 1, y: 2, z: 0.1 } });
  world.insert(door, og.Joint, { kind: "revolute", anchor: { x: -0.5, y: 0, z: 0 }, otherAnchor: { x: -5.5, y: 1, z: 3 }, axis: { x: 0, y: 1, z: 0 }, motor: "velocity", motorTarget: 1 });
  const car = must(world.spawn({ name: "car", position: { x: 10, y: 1, z: 10 } }));
  world.insert(car, og.RigidBody, { mass: 800 });
  world.insert(car, og.Collider, { shape: "box", size: { x: 1.8, y: 0.6, z: 4 } });
  world.insert(car, og.Vehicle, { throttle: 0.6 });
  const rope = must(world.spawn({ name: "rope", position: { x: 4, y: 5, z: -4 } }));
  world.insert(rope, og.Rope, { segments: 12, length: 3 });
  const cloth = must(world.spawn({ name: "cloth", position: { x: -4, y: 4, z: -4 } }));
  world.insert(cloth, og.Cloth, { columns: 8, rows: 8, pins: PIN_TOP });
  const pool = must(world.spawn({ name: "pool", position: { x: 0, y: 0.5, z: -12 } }));
  world.insert(pool, og.WaterSurface, { resolution: 32, size: 8 });
  const crate = must(world.spawn({ name: "crate", position: { x: 0, y: 3, z: -12 } }));
  world.insert(crate, og.RigidBody, { mass: 50 });
  world.insert(crate, og.Collider, { shape: "box", size: { x: 0.8, y: 0.8, z: 0.8 } });
}

/** A project of the creation form `form` (a 2D one is a 2D engine). */
const formed = (form: "2d" | "3d"): CreateOptions => ({ project: { profile: form } });

/** A 2D world with a platformer, a fluid and a water line. */
function world2d(world: World): void {
  box(world, "ground", { x: 0, y: -0.5, z: 0 }, { x: 40, y: 1, z: 1 });
  const hero = must(world.spawn({ name: "hero", position: { x: 0, y: 1, z: 0 } }));
  world.insert(hero, og.Collider, { shape: "box", size: { x: 0.6, y: 1, z: 1 } });
  world.insert(hero, og.PlatformerController, { run: 1 });
  const fluid = must(world.spawn({ name: "fluid", position: { x: 8, y: 2, z: 0 } }));
  world.insert(fluid, og.Fluid2D, { count: 200, size: { x: 2, y: 2 } });
  const pond = must(world.spawn({ name: "pond", position: { x: -8, y: 0.5, z: 0 } }));
  world.insert(pond, og.WaterLine, { width: 6, depth: 2, columns: 48 });
  const rock = must(world.spawn({ name: "rock", position: { x: -8, y: 4, z: 0 } }));
  world.insert(rock, og.RigidBody);
  world.insert(rock, og.Collider, { shape: "sphere", radius: 0.4 });
}

test("flow costs distinguish targets, disconnected cells, bounds and stale handles", () => {
  const { world } = start(og.game({ start() {} }), formed("2d"));
  const grid = must(og.nav.grid(world, { width: 4, height: 1, costs: [1, 1, 0, 1] }));
  const point = (x: number) => ({ x, y: 0.5, z: 42 });
  const field = must(og.nav.flowField(world, { grid, targets: [point(0.5)] }));
  const cost = (x: number) => og.nav.flowCostAt(world, field, point(x));
  expect(must(cost(0))).toBe(0);
  expect(must(cost(1.5))).toBeGreaterThan(0);
  expect(must(cost(2.5))).toBe(-1);
  expect(must(cost(3.5))).toBe(-1);
  expect(cost(4).ok).toBeFalse();
  must(og.nav.destroy(world, field));
  expect(cost(0).ok).toBeFalse();
});

test("a fluid rectangle tests particle centres without including the boundary", () => {
  const engine = start(og.game({ start: world2d }), formed("2d"));
  const w = engine.world;
  const fluid = w.find("fluid")!;
  const lo = { x: 5, y: -1 }, hi = { x: 11, y: 5 };
  expect(og.physics.fluidOverlaps(w, fluid, lo, hi).ok).toBeFalse();
  must(engine.advance(1));
  const points = must(og.physics.fluidParticles(w, fluid));
  const right = Math.max(...points.map(p => p.x));
  expect(must(og.physics.fluidOverlaps(w, fluid, { ...lo, x: right }, hi))).toBeFalse();
  expect(must(og.physics.fluidOverlaps(w, fluid, { ...lo, x: right - 0.001 }, hi))).toBeTrue();
  expect(og.physics.fluidOverlaps(w, fluid, hi, lo).ok).toBeFalse();
});

const Jumps = defineResource("PhysicsJumps", { jumped: u32(), hold: u32() });
/** Holds jump from tick 30 to 40 and counts the CharacterEvents of kind jumped. */
const Jumper = defineSystem("PhysicsJumper", { reads: [og.CharacterEvent], writes: [Jumps, og.PlatformerController] }, (q, time, world) => {
  const j = must(world.resource(Jumps));
  for (const ev of world.events(og.CharacterEvent)) if (ev.kind === CHARACTER_JUMPED) j.jumped += 1;
  for (const a of q.archetypes()) {
    const c = a.column(og.PlatformerController).jump;
    for (let i = 0; i < a.count; i++) c[i] = time.tick >= 30 && time.tick < 40 ? 1 : 0;
  }
});

test("a gust blows two ropes apart, and a restore carries it on where it was", () => {
  const ropes = (gust: number) => {
    const engine = start(og.game({ systems: [] }));
    const { world } = engine;
    Object.assign(must(world.resource(og.Wind)), { speed: 8, gust });
    const [a, b] = [0, 7].map((x) => {
      const e = must(world.spawn({ position: { x, y: 6, z: 0 } }));
      must(world.insert(e, og.Rope, { segments: 8, length: 3 }));
      return e;
    });
    // How far each rope's end hangs from under its top, downwind.
    const lean = () => [a!, b!].map((e, i) => must(og.physics.ropePoints(world, e)).at(-1)!.x - 7 * i);
    return { engine, world, lean };
  };
  const steady = ropes(0);
  must(steady.engine.advance(200));
  const [p, q] = steady.lean();
  expect(p!).toBeGreaterThan(0.3);
  expect(Math.abs(p! - q!)).toBeLessThan(1e-3);
  const { engine, world, lean } = ropes(0.8);
  must(engine.advance(200));
  const gap = Math.abs(lean()[0]! - lean()[1]!);
  expect(gap).toBeGreaterThan(0.05);
  expect(must(world.resource(og.WindState)).x).toBeCloseTo((8 * 200) / 60, 3);
  const snap = engine.probe.snapshot() as { id: string };
  must(engine.advance(90));
  const [end, at] = [engine.hash(), lean()];
  engine.probe.restore(snap.id);
  must(engine.advance(90));
  expect(lean()).toEqual(at);
  expect(engine.hash()).toBe(end);
  steady.engine.destroy();
  engine.destroy();
});

test("the wind at a point is the gust passing there, and a system that did not declare it is refused", () => {
  const heard: string[] = [];
  const at = { x: 3, y: 2, z: -5 };
  const Deaf = defineSystem("Deaf", { reads: [og.Transform] }, (_q, _time, world) => {
    const r = og.atmosphere.windAt(world, at);
    heard.push(r.ok ? "answered" : r.reason);
  });
  const engine = start(og.game({ systems: [Deaf] }));
  const { world } = engine;
  const wind = (p = at) => must(og.atmosphere.windAt(world, p));
  expect(wind()).toEqual({ x: 0, y: 0, z: 0 });
  Object.assign(must(world.resource(og.Wind)), { speed: 8, gust: 0 });
  must(engine.advance(1));
  expect(heard.at(-1)).toContain("og.Wind");
  expect(wind()).toEqual({ x: 8, y: 0, z: 0 });
  must(world.resource(og.Wind)).gust = 0.8;
  const series = () => Array.from({ length: 60 }, () => {
    must(engine.advance(10));
    return wind().x;
  });
  const snap = engine.probe.snapshot() as { id: string };
  const blown = series();
  // It rises and falls about the mean as gusts pass, never past what gust allows.
  expect(Math.max(...blown)).toBeGreaterThan(10);
  expect(Math.min(...blown)).toBeLessThan(6);
  expect(blown.every((v) => v >= 8 * 0.2 - 1e-3 && v <= 8 * 1.8 + 1e-3)).toBe(true);
  engine.probe.restore(snap.id);
  expect(series()).toEqual(blown);
  const before = wind();
  const fan = must(world.spawn({ position: { x: at.x, y: at.y - 1, z: at.z } }));
  must(world.insert(fan, og.WindMotor, { radius: 4, strength: 16 }));
  // A quarter of the way out: (1 - 1/4)^2 of its strength, straight up.
  expect(wind().y).toBeCloseTo(9, 4);
  expect(wind().x).toBeCloseTo(before.x, 4);
  expect(og.atmosphere.windAt(world, { x: NaN, y: 0, z: 0 }).ok).toBe(false);
  engine.destroy();
});

test("a game that reads og.SurfaceContact hears each hit and splash once, in a restored engine too", () => {
  const heard: string[] = [];
  const Hear = defineSystem("PtHearContacts", { reads: [og.SurfaceContact] }, (_q, time, world) => {
    for (const c of world.events(og.SurfaceContact)) {
      heard.push(`${time.tick} ${c.kind} ${c.phase} ${c.surfaceTag}/${c.otherSurfaceTag} ${c.impulse} ${c.point.y}`);
    }
  });
  const game = og.game({
    systems: [Hear],
    start(world: World) {
      const floor = must(world.spawn({ name: "floor", position: { x: 0, y: -0.5, z: 0 } }));
      must(world.insert(floor, og.Collider, { shape: "box", size: { x: 60, y: 1, z: 60 }, surfaceTag: 9 }));
      const pool = must(world.spawn({ name: "pool", position: { x: 0, y: 2, z: -12 } }));
      must(world.insert(pool, og.WaterSurface, { resolution: 32, size: 8, depth: 2, buoyancy: 0, drag: 0 }));
      for (const [name, z, surfaceTag] of [["dry", 0, 1], ["wet", -12, 2]] as const) {
        const ball = must(world.spawn({ name, position: { x: 0, y: 4, z } }));
        must(world.insert(ball, og.RigidBody, { mass: 5 }));
        must(world.insert(ball, og.Collider, { shape: "sphere", radius: 0.3, surfaceTag }));
      }
    },
  });
  const engine = start(game);
  must(engine.advance(30));
  const save = must(engine.world.snapshot());
  const before = heard.length;
  must(engine.advance(60));
  expect(heard.map((h) => h.split(" ").slice(1, 4).join(" ")).sort()).toEqual([
    "impact began 1/9",
    "impact began 2/9",
    "splash began 2/0",
  ]);
  expect(must(engine.world.resource(og.SurfaceContacts)).limit).toBe(64);
  const rest = heard.slice(before);
  expect(rest.length).toBeGreaterThan(0);
  for (const again of [engine, start(game)]) {
    heard.length = 0;
    must(again.world.restore(save));
    must(again.advance(60));
    expect(heard).toEqual(rest);
  }
});

test("a point is as open to the rain as the rays up its fall meet no collider", () => {
  const refusals: string[] = [];
  const Dry = defineSystem("Dry", { reads: [og.Transform] }, (_q, _time, world) => {
    const r = og.atmosphere.exposureAt(world, { x: 0, y: 0, z: 0 });
    refusals.push(r.ok ? "answered" : r.reason);
  });
  const engine = start(og.game({ systems: [Dry] }));
  const { world } = engine;
  const open = (x: number, y = 0, filter?: Parameters<typeof og.atmosphere.exposureAt>[2]) => must(og.atmosphere.exposureAt(world, { x, y, z: 0 }, filter));
  box(world, "floor", { x: 0, y: -0.5, z: 0 }, { x: 200, y: 1, z: 200 });
  // A roof 4 m square, its underside 2.9 m up: the fanned rays pass it 0.19 m to each side of the middle one.
  box(world, "roof", { x: 0, y: 3, z: 0 }, { x: 4, y: 0.2, z: 4 });
  must(engine.advance(1));
  expect(open(0)).toBe(0);
  expect(open(8)).toBe(1);
  expect(open(2.1)).toBeCloseTo(0.8, 6);
  expect(open(1.9)).toBeCloseTo(0.2, 6);

  // Inside its own capsule a character is covered, until it leaves its body out, its helmet with it.
  const hero = must(world.spawn({ name: "hero", position: { x: 20, y: 1, z: 0 } }));
  must(world.insert(hero, og.RigidBody, { kind: "kinematic" }));
  must(world.insert(hero, og.Collider, { shape: "capsule", radius: 0.3, height: 1 }));
  const helmet = must(world.spawn({ parent: hero, position: { x: 0, y: 1, z: 0 } }));
  must(world.insert(helmet, og.Collider, { shape: "sphere", radius: 0.3 }));
  // What moves is cover; a sensor is not, and a layer the mask leaves out is not.
  const lift = must(world.spawn({ name: "lift", position: { x: 30, y: 4, z: 0 } }));
  must(world.insert(lift, og.RigidBody, { kind: "kinematic" }));
  must(world.insert(lift, og.Collider, { shape: "box", size: { x: 3, y: 0.2, z: 3 }, layers: 4 }));
  const zone = must(world.spawn({ position: { x: 40, y: 4, z: 0 } }));
  must(world.insert(zone, og.Collider, { shape: "box", size: { x: 3, y: 1, z: 3 }, sensor: true }));
  must(engine.advance(2));
  expect(open(20, 1)).toBe(0);
  expect(open(20, 1, { exclude: hero })).toBe(1);
  expect(open(30)).toBe(0);
  expect(open(30, 0, { mask: 1 })).toBe(1);
  expect(open(40)).toBe(1);

  // Rain at 4 mm an hour falls 4.6 m/s, so a 10 m/s wind towards +x (og.Wind's 8 and the rain's own 2) would lay it
  // flatter than the 45 degrees shelter leans at most: the ground kept dry is as far downwind as the roof is high.
  Object.assign(must(world.resource(og.Wind)), { speed: 8, gust: 0 });
  Object.assign(must(world.resource(og.Weather)), { kind: "rain", intensity: 1, change: 0 });
  must(engine.advance(2));
  expect(refusals.at(-1)).toContain("og.Weather");
  expect(open(0)).toBe(1);
  expect(open(2.9)).toBe(0);
  expect(open(6.3)).toBe(1);
  const snap = engine.probe.snapshot() as { id: string };
  must(world.set(world.find("roof")!, og.Transform, { position: { x: 0, y: 3, z: 50 } }));
  must(engine.advance(2));
  expect(open(2.9)).toBe(1);
  engine.probe.restore(snap.id);
  expect(open(2.9)).toBe(0);

  // A blizzard's snow flies 2 degrees off level: open ground rising 10 degrees against it is not its own cover.
  const tilt = (10 * Math.PI) / 180;
  const slope = must(world.spawn({ position: { x: 0, y: 3, z: 80 }, quaternion: { x: 0, y: 0, z: -Math.sin(tilt / 2), w: Math.cos(tilt / 2) } }));
  must(world.insert(slope, og.Collider, { shape: "box", size: { x: 60, y: 1, z: 10 } }));
  must(world.resource(og.Weather)).kind = "blizzard";
  must(engine.advance(2));
  expect(must(og.atmosphere.exposureAt(world, { x: 0.5 * Math.sin(tilt), y: 3 + 0.5 * Math.cos(tilt), z: 80 }))).toBe(1);
  expect(og.atmosphere.exposureAt(world, { x: NaN, y: 0, z: 0 }).ok).toBe(false);
  engine.destroy();
});

test("what carries og.Weathered soaks in the rain and in water, whitens in snow, gathers dust and mud, and loses each again", () => {
  const made = () => {
    const engine = start(og.game({}));
    const { world } = engine;
    // Still air: what falls comes straight down past the roof's edges.
    must(world.resource(og.Wind)).speed = 0;
    box(world, "floor", { x: 0, y: -0.5, z: 0 }, { x: 200, y: 1, z: 200 });
    box(world, "roof", { x: 0, y: 4, z: 0 }, { x: 8, y: 0.2, z: 8 });
    const pool = must(world.spawn({ position: { x: 40, y: 0.9, z: 0 } }));
    must(world.insert(pool, og.WaterSurface, { resolution: 32, size: 8, depth: 2, buoyancy: 0, drag: 0 }));
    for (const [name, x] of [["out", 20], ["under", 0], ["wader", 40]] as const) {
      const e = must(world.spawn({ name, position: { x, y: 0, z: 0 } }));
      must(world.insert(e, og.RigidBody, { kind: "kinematic" }));
      must(world.insert(e, og.Collider, { shape: "capsule", radius: 0.3, height: 1.2, offset: { x: 0, y: 0.9, z: 0 } }));
      must(world.insert(e, og.Weathered, { soakTime: 2, dryTime: 4, snowTime: 2, meltTime: 4, shakeTime: 2, dustTime: 2, washTime: 4 }));
    }
    return engine;
  };
  type Made = ReturnType<typeof made>;
  const on = ({ world }: Made, name: string) => {
    const { wetness, rain, dipped, line, snow, dust, mud, mudLine, mudWet } = must(world.get(world.find(name)!, og.Weathered));
    return { wetness, rain, dipped, line, snow, dust, mud, mudLine, mudWet };
  };
  const all = (engine: Made) => ["out", "under", "wader"].map(n => on(engine, n));
  const sky = ({ world }: Made, kind: "clear" | "rain" | "snow" | "sandstorm") =>
    Object.assign(must(world.resource(og.Weather)), { kind, intensity: 1, change: 0 });
  const move = ({ world }: Made, name: string, position: { x: number; y: number; z: number }) =>
    must(world.set(world.find(name)!, og.Transform, { position }));
  const none = { wetness: 0, rain: 0, dipped: 0, line: 0, snow: 0, dust: 0, mud: 0, mudLine: 0, mudWet: 0 };

  const engine = made();
  // A clear sky: only the wader is wet, to half its 1.8 m, as when last asked, a quarter of a second ago at most.
  must(engine.advance(30));
  expect(on(engine, "out")).toEqual(none);
  expect(on(engine, "wader").line).toBeCloseTo(0.9, 2);
  expect(on(engine, "wader").wetness).toBeGreaterThan(0.46);
  expect(on(engine, "wader").wetness).toBeLessThanOrEqual(0.5 + 1e-6);
  // Out of the water, carried off and up: it keeps its line and dries.
  move(engine, "wader", { x: 1, y: 2, z: 0 });
  must(engine.advance(120));
  expect(on(engine, "wader").line).toBeCloseTo(0.9, 2);
  expect(on(engine, "wader").dipped).toBeGreaterThan(0.43);
  expect(on(engine, "wader").dipped).toBeLessThan(0.51);

  // Rain at 4 mm an hour soaks what it reaches in its soakTime.
  sky(engine, "rain");
  must(engine.advance(75));
  const before = on(engine, "out").rain;
  expect(before).toBeGreaterThan(0.1);
  must(engine.advance(30));
  expect(on(engine, "out").rain - before).toBeCloseTo(0.25, 2);
  expect(on(engine, "under")).toEqual(none);
  must(engine.advance(120));
  expect(on(engine, "out").wetness).toBe(1);
  // In from the rain it dries in its dryTime, though it rains on outside.
  move(engine, "out", { x: -2, y: 0, z: 0 });
  must(engine.advance(60 + 240));
  expect(on(engine, "out").wetness).toBe(0);

  // Snow whitens what it reaches; the roof keeps it off.
  move(engine, "out", { x: 20, y: 0, z: 0 });
  sky(engine, "snow");
  must(engine.advance(240));
  expect(on(engine, "out")).toMatchObject({ snow: 1, dust: 0 });
  expect(on(engine, "under")).toEqual(none);
  // Under the roof, away from its edges the flakes slant in at, it melts by its warmth alone (5 of the 10 °C meltTime is for: half in 4 s), and wets.
  move(engine, "out", { x: 0, y: 0, z: 1 });
  must(engine.advance(60 + 240));
  expect(on(engine, "out").snow).toBeGreaterThan(0.36);
  expect(on(engine, "out").snow).toBeLessThan(0.51);
  expect(on(engine, "out").rain).toBeGreaterThan(0.25);
  // Running shakes off what standing still for as long would have kept.
  move(engine, "out", { x: 2, y: 0, z: 1 });
  const kept = on(engine, "out").snow, runner = engine.world.find("out")!;
  must(engine.world.insert(runner, og.Velocity, { linear: { x: 0, y: 0, z: -5 } }));
  must(engine.advance(30));
  must(engine.world.remove(runner, og.Velocity));
  expect(kept - on(engine, "out").snow).toBeGreaterThan(0.2);

  // Blowing dust settles, less under the roof; rain washes it off.
  move(engine, "out", { x: 20, y: 0, z: 0 });
  sky(engine, "sandstorm");
  must(engine.advance(90));
  expect(on(engine, "out").dust).toBe(1);
  expect(on(engine, "under").dust).toBeGreaterThan(0);
  sky(engine, "rain");
  must(engine.advance(60 + 240));
  expect(on(engine, "out").dust).toBe(0);
  expect(on(engine, "under").dust).toBeGreaterThan(0);
  engine.destroy();

  // Steps on wet ground of its mudTag muddy a walker, a runner higher, and wheels a car; dry ground and another tag's do not.
  const track = start(og.game({}));
  const ground = box(track.world, "ground", { x: 0, y: -0.5, z: 0 }, { x: 200, y: 1, z: 200 });
  const tagged = (surfaceTag: number) => must(track.world.set(ground, og.Collider, { surfaceTag }));
  const ford = must(track.world.spawn({ position: { x: 0, y: 0.5, z: 40 } }));
  must(track.world.insert(ford, og.WaterSurface, { resolution: 32, size: 20, depth: 0.5, buoyancy: 0, drag: 0 }));
  const goes = (name: string, z: number, speed: number) => {
    const e = must(track.world.spawn({ name, position: { x: -20, y: 0.01, z } }));
    must(track.world.insert(e, og.Collider, { shape: "capsule", radius: 0.3, height: 1.2, offset: { x: 0, y: 0.9, z: 0 } }));
    must(track.world.insert(e, og.CharacterController, { move: { x: speed, y: 0, z: 0 }, stepLength: 0.7 }));
    must(track.world.insert(e, og.Weathered, { mudTag: 7, mudDistance: 10, washTime: 2, dryTime: 2 }));
  };
  goes("walker", 0, 1.5);
  goes("runner", 5, 5);
  const car = must(track.world.spawn({ name: "car", position: { x: 0, y: 1, z: -10 } }));
  must(track.world.insert(car, og.RigidBody, { mass: 800 }));
  must(track.world.insert(car, og.Collider, { shape: "box", size: { x: 1.8, y: 0.6, z: 4 } }));
  must(track.world.insert(car, og.Vehicle, { throttle: 0.6 }));
  must(track.world.insert(car, og.Weathered, { base: -1, height: 1.6, mudTag: 7 }));
  // One whose left wheels run in a puddle, beside its middle: the ground there is mud in any weather.
  const splashed = must(track.world.spawn({ name: "splashed", position: { x: 40, y: 1, z: -10 } }));
  must(track.world.insert(splashed, og.RigidBody, { mass: 800 }));
  must(track.world.insert(splashed, og.Collider, { shape: "box", size: { x: 1.8, y: 0.6, z: 4 } }));
  must(track.world.insert(splashed, og.Vehicle, { throttle: 0.6 }));
  must(track.world.insert(splashed, og.Weathered, { base: -1, height: 1.6, mudTag: 7 }));
  const puddle = must(track.world.spawn({ position: { x: 39, y: 0.05, z: 0 } }));
  must(track.world.insert(puddle, og.Water, {}));
  must(track.world.insert(puddle, og.Lake, { size: { x: 1.4, y: 80 } }));
  tagged(7);
  const weather = must(track.world.resource(og.WeatherState));
  weather.soakTime = 0.1;
  weather.dryTime = 1e6;
  must(track.advance(120));
  expect(on(track, "walker")).toEqual(none);
  expect(on(track, "car").mud).toBe(0);
  expect(on(track, "splashed").mud).toBeGreaterThan(0);
  tagged(3);
  sky(track, "rain");
  must(track.advance(30));
  sky(track, "clear");
  must(track.advance(30));
  expect(weather.wetness).toBe(1);
  expect(on(track, "walker")).toMatchObject({ mud: 0, mudLine: 0, mudWet: 0 });
  tagged(7);
  const clean = track.probe.snapshot() as { id: string };
  must(track.advance(120));
  const thrown = ["walker", "runner", "car"].map(n => on(track, n));
  expect(thrown[2]!.mud).toBeGreaterThan(0.02);
  const from = must(track.world.get(car, og.Transform)).position;
  must(track.advance(1));
  const to = must(track.world.get(car, og.Transform)).position;
  // As high as wheels throw it at this speed, or a little under: the line follows as the car gains speed.
  const reach = 0.15 + 0.12 * Math.hypot(to.x - from.x, to.z - from.z) * 60 - from.y;
  expect(thrown[2]!.mudLine).toBeLessThan(reach + 0.02);
  expect(thrown[2]!.mudLine).toBeGreaterThan(reach - 0.35);
  track.probe.restore(clean.id);
  must(track.advance(120));
  expect(["walker", "runner", "car"].map(n => on(track, n))).toEqual(thrown);
  expect(on(track, "walker").mud).toBeCloseTo(0.28, 1);
  expect(on(track, "walker").mudLine).toBeCloseTo(0.33, 1);
  expect(on(track, "walker").mudWet).toBeGreaterThan(0.8);
  expect(on(track, "runner").mud).toBeGreaterThan(0.8);
  expect(on(track, "runner").mudLine).toBeGreaterThan(0.6);
  // It dries where it is and stays, until water to its line washes it off.
  for (const n of ["walker", "runner"]) must(track.world.set(track.world.find(n)!, og.CharacterController, { move: { x: 0, y: 0, z: 0 } }));
  must(track.advance(10));
  const muddy = on(track, "runner").mud;
  must(track.advance(150));
  expect(on(track, "runner")).toMatchObject({ mud: muddy, mudWet: 0 });
  must(track.world.set(track.world.find("runner")!, og.Transform, { position: { x: 0, y: 0.02, z: 40 } }));
  must(track.advance(120));
  expect(on(track, "runner")).toMatchObject({ mud: 0, mudLine: 0 });
  track.destroy();

  // The same after a rollback, from a save in another world, and played again from the start.
  const play = (e: Made) => {
    must(e.advance(20));
    move(e, "wader", { x: 24, y: 0, z: 0 });
    sky(e, "sandstorm");
    must(e.advance(50));
    sky(e, "snow");
    must(e.advance(70));
    sky(e, "rain");
  };
  const first = made();
  play(first);
  const snap = first.probe.snapshot() as { id: string };
  const save = must(first.world.snapshot());
  must(first.advance(20));
  const after = all(first);
  for (const key of ["rain", "dipped", "line", "snow", "dust"] as const) expect(after[2]![key]).toBeGreaterThan(0);
  first.probe.restore(snap.id);
  must(first.advance(20));
  expect(all(first)).toEqual(after);
  const second = made();
  must(second.world.restore(save));
  must(second.advance(20));
  expect(all(second)).toEqual(after);
  const third = made();
  play(third);
  must(third.advance(20));
  expect(all(third)).toEqual(after);
  for (const e of [first, second, third]) e.destroy();
});

test("a named fabric supplies the same physical fields to cloth and garments", () => {
  const engine = start(og.game({}));
  const { world } = engine;
  const denim = must(og.physics.fabric(world, FABRIC_DENIM));
  const silk = must(og.physics.fabric(world, FABRIC_SILK));
  expect(denim.density).toBeCloseTo(0.3536, 5);
  expect([silk.warp, silk.weft]).toEqual([2582, 1762]);
  expect(silk.bendWarp).toBeCloseTo(3.432e-6, 10);
  expect(og.physics.fabric(world, 99).ok).toBeFalse();
  const flag = must(world.spawn({}));
  const cape = must(world.spawn({}));
  must(world.insert(flag, og.Cloth, { ...denim, friction: 0.5 }));
  must(world.insert(cape, og.Garment, { fabric: FABRIC_DENIM, warp: 100 }));
  expect(must(world.get(flag, og.Cloth)).friction).toBe(0.5);
  expect(must(world.get(cape, og.Garment))).toMatchObject({ fabric: FABRIC_DENIM, warp: 100, weft: -1 });
  engine.destroy();
});

test("a soaked og.Cloth weighs more: the same wind lifts it less, its own or its parent's water, and again after a restore", () => {
  const engine = start(og.game({}));
  const { world } = engine;
  const pole = must(world.spawn({ position: { x: 0, y: 0, z: 6 } }));
  must(world.insert(pole, og.Weathered, { rain: 1, dryTime: 1e6 }));
  const flags = [0, 3, 6].map(z => {
    const e = must(world.spawn(z === 6 ? { position: { x: 0, y: 5, z: 0 }, parent: pole } : { position: { x: 0, y: 5, z } }));
    must(world.insert(e, og.Cloth, { columns: 4, rows: 8, pins: PIN_TOP, density: 0.3, drag: 0.5, gust: 0, wind: { x: 0, y: 0, z: 4 } }));
    if (z === 3) must(world.insert(e, og.Weathered, { rain: 1, dryTime: 1e6 }));
    return e;
  });
  // How far each hangs under its pole, as its lowest point.
  const hangs = () => flags.map(e => 5 - Math.min(...must(og.physics.clothPoints(world, e)).map(p => p.y)));
  must(engine.advance(200));
  const snap = engine.probe.snapshot() as { id: string };
  must(engine.advance(100));
  const [dry, soaked, hung] = hangs();
  expect(soaked!).toBeGreaterThan(dry! + 0.05);
  expect(hung!).toBeCloseTo(soaked!, 1);
  const before = hangs();
  engine.probe.restore(snap.id);
  must(engine.advance(100));
  expect(hangs()).toEqual(before);
  engine.destroy();
});

test("a world with every feature hashes the same twice and after a restore", () => {
  const run = (profile: "2d" | "3d") => {
    const engine = start(og.game({ resources: [Jumps], systems: [Jumper], start: profile === "2d" ? world2d : world3d }), formed(profile));
    expect(engine.advance(150).ok).toBeTrue();
    const snap = engine.probe.snapshot() as { id: string; hash: string };
    const at = engine.hash();
    expect(engine.advance(150).ok).toBeTrue();
    const end = engine.hash();
    engine.probe.restore(snap.id);
    expect(engine.hash()).toBe(at);
    expect(engine.advance(150).ok).toBeTrue();
    expect(engine.hash()).toBe(end);
    return end;
  };
  for (const profile of ["3d", "2d"] as const) expect(run(profile)).toBe(run(profile));
}, 120_000); // two profiles, every feature, three runs each: about 2 s alone, over 30 s beside parallel builds

test("the dust a car's wheels raise settles on it, and none does off ground that has none", () => {
  const root = fileURLToPath(new URL("./fixtures/terrain/", import.meta.url));
  cookProject(root, fileURLToPath(new URL("../../../", import.meta.url)));
  const engine = start(og.game({}), { root });
  const { world } = engine;
  const hill = must(og.terrain.load(world, "base/terrain/hill"));
  const ground = must(world.spawn({}));
  must(world.insert(ground, og.Terrain, { data: hill.data }));
  box(world, "deck", { x: 0, y: 29.5, z: 0 }, { x: 60, y: 1, z: 60 });
  must(engine.advance(1));
  const top = 28 - must(og.physics.castRay(world, { origin: { x: 0, y: 28, z: 0 }, direction: { x: 0, y: -1, z: 0 } }))!.distance;
  const drive = (y: number) => {
    const car = must(world.spawn({ position: { x: 0, y, z: 0 } }));
    must(world.insert(car, og.RigidBody, { mass: 800 }));
    must(world.insert(car, og.Collider, { shape: "box", size: { x: 1.8, y: 0.6, z: 4 } }));
    must(world.insert(car, og.Vehicle, { throttle: 0.6 }));
    must(world.insert(car, og.Weathered, { base: -1, height: 1.6, mudDistance: 1 }));
    return () => must(world.get(car, og.Weathered));
  };
  const dusty = drive(top + 1), clean = drive(31);
  must(engine.advance(150));
  // Half of what it could raise, over the metres it has gone: 15 m of all of it would cover the car.
  expect(dusty().dust).toBeGreaterThan(0.05);
  expect(dusty().dust).toBeLessThan(1);
  expect(dusty()).toMatchObject({ snow: 0, mud: 0 });
  expect(clean().dust).toBe(0);
  engine.destroy();
}, 60_000);

test("a terrain is solid where it is placed, unless told not to be", () => {
  // Slopes along x, 1 m up at its middle, wherever it stands.
  const slope = { size: { x: 20, y: 20 }, columns: 5, rows: 5, heights: Float32Array.from({ length: 25 }, (_, i) => (i % 5) * 0.5) };
  let late = 0;
  // Declares no og.Collider: placing the ground is enough.
  const Place = defineSystem("Place", { writes: [og.Transform, og.Terrain] }, (_q, time, world) => {
    if (time.tick === 2) must(world.insert(must(world.spawn({ name: "system", position: { x: 160, y: 0, z: 0 } })), og.Terrain, { data: late as never }));
  });
  const engine = start(og.game({ systems: [Place] })), { world } = engine;
  const place = (name: string, x: number, desc: object, before?: object, after?: object) => {
    const { data, geometry } = must(og.terrain.create(world, { ...slope, ...desc })), e = must(world.spawn({ name, position: { x, y: 0, z: 0 } }));
    if (before) must(world.insert(e, og.Collider, before));
    must(world.insert(e, og.Terrain, { data }));
    if (after) must(world.insert(e, og.Collider, { shape: "heightfield", mesh: geometry, ...after }));
    return e;
  };
  const alone = place("alone", 0, {});
  const drawn = place("drawn", 40, { collision: false });
  const box = place("box", 80, {}, { shape: "box", size: { x: 4, y: 8, z: 4 } });
  const icy = place("icy", 120, {}, undefined, { friction: 0, layers: 4 });
  late = must(og.terrain.create(world, slope)).data;
  must(engine.advance(4));
  const under = (x: number) => {
    const hit = must(og.physics.castRay(world, { origin: { x, y: 9, z: 1 }, direction: { x: 0, y: -1, z: 0 } }));
    return hit && 9 - hit.distance;
  };
  expect(under(5)).toBeCloseTo(1.5, 3);
  expect(under(165)).toBeCloseTo(1.5, 3);
  expect(world.get(drawn, og.Collider).ok).toBeFalse();
  expect(under(45)).toBeNull();
  expect(must(world.get(box, og.Collider)).shape).toBe("box");
  expect(under(81)).toBeCloseTo(4, 3);
  expect(under(85)).toBeNull();
  expect(must(world.get(icy, og.Collider))).toMatchObject({ shape: "heightfield", friction: 0, layers: 4 });
  expect(under(125)).toBeCloseTo(1.5, 3);
  must(world.despawn(alone));
  must(engine.advance(1));
  expect(under(5)).toBeNull();
  engine.destroy();
});

test("a system's ray meets the tick's starting colliders, whatever the system declares", () => {
  const seen: Record<string, boolean[]> = { bare: [], all: [] };
  const look = (name: string) => (_q: unknown, _time: unknown, world: World) => {
    const hit = must(og.physics.castRay(world, { origin: { x: 20, y: 9, z: 0 }, direction: { x: 0, y: -1, z: 0 } }));
    seen[name].push(hit !== null);
  };
  const Bare = defineSystem("PtLookBare", { reads: [og.Transform] }, look("bare"));
  const All = defineSystem("PtLookAll", {
    reads: [
      og.Transform, og.RigidBody, og.Collider, og.Velocity, og.Parent, og.ContactHook, og.LocalFrame, og.Joint,
      og.CharacterController, og.PlatformerController, og.Vehicle, og.VehicleWheel, og.Ragdoll, og.Buoyancy,
      og.Rope, og.Cloth, og.Garment, og.SoftBody, og.Fluid2D, og.Fluid3D, og.WaterSurface, og.WaterLine,
    ],
  }, look("all"));
  const engine = start(og.game({
    tick: 60,
    systems: [Bare, All],
    start: (world) => { box(world, "floor", { x: 0, y: -0.5, z: 0 }, { x: 4, y: 1, z: 4 }); },
  }));
  must(engine.advance(1));
  box(engine.world, "late", { x: 20, y: 0, z: 0 }, { x: 1, y: 1, z: 1 });
  must(engine.advance(2));
  expect(seen).toEqual({ bare: [false, false, true], all: [false, false, true] });
  engine.destroy();
});

test("a body whose velocity overflows is named in the engine's log, once", () => {
  let thrown = 0;
  const Throw = defineSystem("PhThrow", { writes: [og.RigidBody] }, (_q, time, world) => {
    if (time.tick === 5) must(og.physics.applyImpulse(world, thrown as never, { x: 1e38, y: 0, z: 0 }));
  });
  const engine = start(og.game({
    systems: [Throw],
    start(world: World) {
      const light = box(world, "light", { x: 0, y: 5, z: 0 }, { x: 1, y: 1, z: 1 });
      world.insert(light, og.RigidBody, { mass: 0.01 });
      thrown = light as unknown as number;
    },
  }));
  must(engine.advance(60));
  const told = engine.takeLog().filter((l) => l.warning && l.text.startsWith("og.physics:"));
  expect(told.length).toBe(1);
  expect(told[0]!.text).toContain("became infinite or NaN");
  engine.destroy();
});

test("many rays or sweeps in one call answer as each alone, in a system and between ticks", () => {
  const down = { x: 0, y: -1, z: 0 };
  const rays = [
    { origin: { x: 0, y: 9, z: 0 }, direction: down },
    { origin: { x: 20, y: 9, z: 0 }, direction: down },
    { origin: { x: 6, y: 9, z: 0 }, direction: down, maxDistance: 3 },
    { origin: { x: 6, y: 9, z: 0 }, direction: down, filter: { mask: 2 } },
    { origin: { x: 6, y: 9, z: 0 }, direction: down },
  ];
  const casts = rays.map(({ origin, ...ray }, i) => ({ ...ray, position: origin, shape: { shape: "sphere" as const, radius: 0.2 + 0.1 * i } }));
  const compare = (world: World) => {
    const hits = must(og.physics.castRays(world, rays));
    expect(hits).toEqual(rays.map((ray) => must(og.physics.castRay(world, ray))));
    expect(must(og.physics.castShapes(world, casts))).toEqual(casts.map((cast) => must(og.physics.castShape(world, cast))));
    return hits.map((hit) => hit !== null);
  };
  const inside: boolean[][] = [];
  const Look = defineSystem("PtLookMany", { reads: [og.Transform] }, (_q, _time, world) => { inside.push(compare(world)); });
  const engine = start(og.game({
    tick: 60,
    systems: [Look],
    start: (world) => {
      box(world, "near", { x: 0, y: 0, z: 0 }, { x: 1, y: 1, z: 1 });
      box(world, "far", { x: 6, y: 0, z: 0 }, { x: 1, y: 2, z: 1 });
    },
  }));
  must(engine.advance(1));
  expect(inside).toEqual([[true, false, false, false, true]]);
  box(engine.world, "late", { x: 20, y: 0, z: 0 }, { x: 1, y: 1, z: 1 });
  expect(compare(engine.world)).toEqual([true, true, false, false, true]);
  expect(must(og.physics.castRays(engine.world, []))).toEqual([]);
  const refused = og.physics.castRays(engine.world, [rays[0]!, { origin: { x: 0, y: 0, z: 0 }, direction: { x: 0, y: 0, z: 0 } }]);
  expect(refused.ok ? "" : refused.reason).toContain("ray 1: ");
  engine.destroy();
});

test("contacts are the last step's, go back with a snapshot and end with the world", () => {
  const scene = (world: World) => {
    box(world, "plate", { x: 0, y: 0, z: 0 }, { x: 4, y: 1, z: 4 });
    const crate = box(world, "crate", { x: 0, y: 1.2, z: 0 }, { x: 1, y: 1, z: 1 });
    must(world.insert(crate, og.RigidBody, { mass: 3 }));
  };
  const forces = (world: World) => must(og.physics.contacts(world, world.find("plate")!)).map((t) => t.force);
  const before: number[][] = [], after: number[][] = [];
  const Before = defineSystem("PtBefore", { reads: [og.Transform] }, (_q, _time, world) => { before.push(forces(world)); });
  const After = defineSystem("PtAfter", { reads: [og.Transform], phase: "late" }, (_q, _time, world) => { after.push(forces(world)); });
  const engine = start(og.game({ tick: 60, systems: [Before, After], start: scene }));
  const { world } = engine;
  expect(forces(world)).toEqual([]);
  const between: number[][] = [];
  for (let i = 0; i < 60; i++) {
    must(engine.advance(1));
    between.push(forces(world));
  }
  // An update system reads the tick before's, a late one this tick's, as between ticks.
  expect(after).toEqual(between);
  expect(before).toEqual([[], ...between.slice(0, -1)]);
  expect(between.at(-1)![0]).toBeCloseTo(3 * 9.81, 1);

  const kept = must(og.physics.contacts(world, world.find("plate")!));
  const snap = engine.probe.snapshot() as { id: string };
  must(world.set(world.find("crate")!, og.Velocity, { linear: { x: 0, y: 20, z: 0 } }));
  must(engine.advance(10));
  expect(forces(world)).toEqual([]);
  engine.probe.restore(snap.id);
  expect(must(og.physics.contacts(world, world.find("plate")!))).toEqual(kept);

  must(og.resetWorld(world, []));
  scene(world);
  expect(forces(world)).toEqual([]);
  engine.destroy();
});
