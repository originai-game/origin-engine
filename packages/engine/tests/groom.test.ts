import { afterAll, beforeAll, expect, test } from "bun:test";
import { og, type BufferGeometryDesc, type Entity, type GroomDesc, type GroomStep, type World } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";

const scalp = { positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 2, 0, 0, 3, 0, 0, 2, 1, 0]) };
const style = {
  seed: 17,
  guides: 8,
  strands: 35,
  segments: 8,
  length: 0.3,
  density: new Float32Array([0, 0, 0, 1, 1, 1]),
};
const zero = { x: 0, y: 0, z: 0 };

let engine: Engine;
let world: World;
beforeAll(() => {
  loadNativeHost();
  const made = createEngine(og.game({ systems: [] }) as unknown as GameToken);
  if (!made.ok) throw new Error(made.reason);
  engine = made.value;
  world = engine.world;
});
afterAll(() => engine.destroy());

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function grow(surface: BufferGeometryDesc, desc: GroomDesc) {
  const coat = must(og.groom.create(world, surface, desc));
  return {
    coat,
    guides: () => must(og.groom.guides(world, coat)),
    step: (dt: number, input: GroomStep = {}) => must(og.groom.step(world, coat, dt, input)),
    reset: (positions?: Float32Array) => must(og.groom.reset(world, coat, positions)),
  };
}

test("a painted groom follows its moving surface and returns to rest", () => {
  const g = grow(scalp, style);
  const before = g.guides();
  expect(before.length).toBe(8 * 9 * 3);
  for (let i = 0; i < before.length; i += 27) expect(before[i]).toBeGreaterThanOrEqual(2);
  g.step(1 / 60, { positions: scalp.positions.map((x, i) => (i % 3 === 0 ? x + 0.13 : x)) });
  const after = g.guides();
  for (let i = 0; i < after.length; i += 27) expect(after[i]).toBeCloseTo(before[i]! + 0.13, 5);
  g.reset(scalp.positions);
  expect(g.guides()).toEqual(before);
  expect(grow(scalp, style).guides()).toEqual(before);
});

test("authored guides rotate with the scalp, keep lengths under wind and respond to a solid capsule", () => {
  const g = grow(scalp, {
    guides: 1,
    strands: 5,
    segments: 3,
    stiffness: 0,
    roots: new Float32Array([1, 0.25, 0.5]),
    edges: new Float32Array([0, 0, 0.1, 0, 0, 0.1, 0, 0, 0.1]),
  });
  let p = g.guides();
  expect(p.slice(0, 3)).toEqual(new Float32Array([2.25, 0.5, 0]));
  expect(p[11]).toBeCloseTo(0.3, 6);
  g.reset(scalp.positions.map((x, i) => (i % 3 === 2 ? scalp.positions[i - 1]! : i % 3 === 1 ? 0 : x)));
  expect(g.guides()[10]).toBeCloseTo(-0.3, 6);
  g.reset(scalp.positions);
  p = g.guides();
  const a = { x: p[0]! - 0.1, y: p[1]! + 0.02, z: 0.2 },
    b = { ...a, x: p[0]! + 0.1 };
  g.step(1 / 60, { gravity: zero, capsules: [{ a, b, radius: 0.045 }] });
  expect(g.guides()[7]).toBeLessThan(a.y - 0.044);
  g.reset();
  for (let i = 0; i < 90; i++) g.step(1 / 60, { wind: { x: 3, y: 0, z: 0 } });
  p = g.guides();
  expect(p[9]).toBeGreaterThan(p[0]! + 0.12);
  for (let j = 3; j < 12; j += 3)
    expect(Math.hypot(p[j]! - p[j - 3]!, p[j + 1]! - p[j - 2]!, p[j + 2]! - p[j - 1]!)).toBeCloseTo(0.1, 5);
});

test("a coat on an entity hangs in the world and swings as the entity moves", () => {
  const desc = {
    guides: 1,
    strands: 1,
    segments: 4,
    stiffness: 0,
    roots: new Float32Array([0, 0, 0]),
    edges: new Float32Array([0, 0, 0.1, 0, 0, 0.1, 0, 0, 0.1, 0, 0, 0.1]),
  };
  // The scalp looks along z; the entity turns it to look down.
  const surface = { positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]) };
  const g = grow(surface, desc);
  const entity = must(world.spawn({ quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, Math.PI / 2) }));
  const tip = () => g.guides().slice(-3);
  for (let i = 0; i < 30; i++) g.step(1 / 60, { entity });
  expect(Math.hypot(tip()[0]!, tip()[1]!, tip()[2]! - 0.4)).toBeLessThan(1e-4);
  for (let i = 1; i <= 10; i++) {
    must(world.set(entity, og.Transform, { position: { x: 0.03 * i, y: 0, z: 0 } }));
    g.step(1 / 60, { entity });
  }
  expect(tip()[0]!).toBeLessThan(-0.05);
  g.reset();
  must(world.set(entity, og.Transform, { position: { x: 50, y: 0, z: 0 } }));
  g.step(1 / 60, { entity });
  expect(Math.abs(tip()[0]!)).toBeLessThan(1e-4);
  must(world.despawn(entity));
  expect(og.groom.step(world, g.coat, 1 / 60, { entity }).ok).toBe(false);
});

test("a shape combed under gravity hangs as it was combed, and falls freely with the head on its side", () => {
  // Hair that rises from the scalp and bends over: it would sag at once.
  const edges = Array.from({ length: 8 }, (_, i) => [0.04 * Math.sin((i * Math.PI) / 8), 0.04 * Math.cos((i * Math.PI) / 8), 0]).flat();
  const surface = { positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]) };
  const entity = must(world.spawn());
  const run = (hang?: { x: number; y: number; z: number }) => {
    const g = grow(surface, { guides: 1, strands: 1, segments: 8, roots: new Float32Array([0, 0, 0]), edges: new Float32Array(edges), ...(hang ? { hang } : {}) });
    const combed = g.guides();
    const far = (turn: number) => {
      must(world.set(entity, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, turn) }));
      for (let i = 0; i < 300; i++) g.step(1 / 60, { entity });
      return Math.hypot(...[0, 1, 2].map((k) => g.guides()[24 + k]! - combed[24 + k]!));
    };
    return [far(0), far(Math.PI / 2), far(0)] as const;
  };
  const limp = run(),
    held = run({ x: 0, y: -9.81, z: 0 });
  expect(limp[0]).toBeGreaterThan(0.3);
  expect(held[0]).toBeLessThan(0.1 * limp[0]);
  expect(held[1]).toBeCloseTo(limp[1], 3);
  expect(held[2]).toBeLessThan(0.1 * limp[0]);
  must(world.despawn(entity));
});

test("a head that falls lets go of the hair it held up", () => {
  const edges = Array.from({ length: 8 }, (_, i) => [0.04 * Math.sin((i * Math.PI) / 8), 0.04 * Math.cos((i * Math.PI) / 8), 0]).flat();
  const surface = { positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]) };
  const entity = must(world.spawn());
  const g = grow(surface, { guides: 1, strands: 1, segments: 8, drag: 0, roots: new Float32Array([0, 0, 0]), edges: new Float32Array(edges), hang: { x: 0, y: -9.81, z: 0 } });
  for (let i = 0; i < 300; i++) g.step(1 / 60, { entity });
  const held = g.guides()[25]!;
  const fallen = (t: number) => 0.5 * 9.81 * t ** 2;
  for (let i = 1; i <= 12; i++) {
    must(world.set(entity, og.Transform, { position: { x: 0, y: -fallen(i / 60), z: 0 } }));
    g.step(1 / 60, { entity });
  }
  // A hold that stayed would throw the tip up as far as the head has fallen.
  expect(g.guides()[25]! - held).toBeLessThan(0.6 * fallen(12 / 60));
  must(world.despawn(entity));
});

test("a coat on an entity blows in the world's wind, one in its scalp's space only in its own", () => {
  const made = createEngine(og.game({ systems: [] }) as unknown as GameToken);
  const own = must(made);
  const w = own.world;
  Object.assign(must(w.resource(og.Wind)), { direction: { x: 0, y: 0, z: 1 }, speed: 2 });
  // Blows the second lock alone, across the wind.
  const fan = must(w.spawn({ position: { x: 5, y: 0, z: 0 }, quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, -Math.PI / 2) }));
  must(w.insert(fan, og.WindMotor, { kind: "directional", radius: 2, strength: 4 }));
  must(own.advance(1));
  const surface = { positions: new Float32Array([0, 0, 0, 0, 0, 1, 1, 0, 0, 5, 0, 0, 5, 0, 1, 6, 0, 0]) };
  const desc = { guides: 2, strands: 2, segments: 4, stiffness: 0, roots: new Float32Array([0, 0, 0, 1, 0, 0]), comb: { x: 0, y: -1, z: 0 } };
  const tips = (entity?: Entity) => {
    const coat = must(og.groom.create(w, surface, desc));
    for (let i = 0; i < 60; i++) must(og.groom.step(w, coat, 1 / 60, entity === undefined ? {} : { entity }));
    const g = must(og.groom.guides(w, coat));
    return [12, 27].map((k) => ({ x: g[k]! - g[k - 12]!, z: g[k + 2]! - g[k - 10]! }));
  };
  const [plain, blown] = tips(must(w.spawn()));
  expect(plain!.z).toBeGreaterThan(0.05);
  expect(Math.abs(plain!.x)).toBeLessThan(1e-3);
  expect(blown!.z).toBeGreaterThan(0.03);
  expect(blown!.x).toBeGreaterThan(0.05);
  for (const tip of tips()) expect(Math.hypot(tip.x, tip.z)).toBeLessThan(1e-3);
  own.destroy();
});

test("a long lock settles in still air", () => {
  const surface = { positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 0, 1]) };
  const lock = grow(surface, { guides: 1, strands: 1, segments: 18, length: 0.415, curl: 0.008, turns: 1.6, stiffness: 0.085, drag: 12 });
  for (let i = 0; i < 120; i++) lock.step(1 / 60);
  const tip = lock.guides().slice(-3);
  for (let i = 0; i < 30; i++) lock.step(1 / 60);
  expect(Math.hypot(...lock.guides().slice(-3).map((x, i) => x - tip[i]!))).toBeLessThan(0.0001);
});

test("self contact separates neighbouring tips without unpinning their roots", () => {
  const surface = { positions: new Float32Array([0, 0, 0, 0.001, 0, 0, 0, 0.001, 0]) };
  const lock = grow(surface, { guides: 2, strands: 2, segments: 1, stiffness: 0, separation: 0.01 });
  const before = lock.guides();
  lock.step(1 / 120, { gravity: zero });
  const p = lock.guides();
  for (const i of [0, 6]) expect(p.slice(i, i + 3)).toEqual(before.slice(i, i + 3));
  expect(Math.hypot(p[3]! - p[9]!, p[4]! - p[10]!, p[5]! - p[11]!)).toBeGreaterThan(0.009);
});

test("painted length and lay follow barycentric surface coordinates", () => {
  const surface = { positions: scalp.positions.slice(0, 9) };
  const desc = { guides: 1, strands: 4, segments: 1, roots: new Float32Array([0, 0.25, 0.5]) };
  const base = grow(surface, desc).guides();
  const p = grow(surface, {
    ...desc,
    flow: new Float32Array([1, 0, 0, 1, 0, 0, 0, 1, 0]),
    lengths: new Float32Array([1, 3, 2]),
  }).guides();
  expect(p[3]! - p[0]!).toBeCloseTo(base[5]! * Math.SQRT2, 5);
  expect(p[4]! - p[1]!).toBeCloseTo(p[3]! - p[0]!, 5);
  expect(p[5]).toBeCloseTo(0, 6);
});

test("invalid scalps, styles and motion are refused without changing the coat", () => {
  const refused = (surface: BufferGeometryDesc, desc: GroomDesc) => expect(og.groom.create(world, surface, desc).ok).toBe(false);
  refused(scalp, { flow: new Float32Array(3) });
  refused(scalp, { lengths: new Float32Array(6) });
  refused(scalp, { tipColors: new Float32Array(6) });
  refused(scalp, { tipColors: new Float32Array(18), tipStart: 1 });
  refused({ ...scalp, colors: new Float32Array(12) }, {});
  refused(scalp, { guides: 1, roots: new Float32Array([0, 0.8, 0.3]) });
  refused(scalp, { guides: 1, roots: new Float32Array([2, 0, 0]) });
  refused(scalp, { density: new Float32Array(6) });
  refused({ ...scalp, indices: new Uint32Array([0, 1, 6]) }, {});
  const g = grow(scalp, style),
    before = g.guides();
  expect(og.groom.step(world, g.coat, 0, {}).ok).toBe(false);
  expect(og.groom.step(world, g.coat, 1 / 60, { positions: new Float32Array(18) }).ok).toBe(false);
  expect(g.guides()).toEqual(before);
  must(og.render.destroyGeometry(world, g.coat));
  expect(og.groom.guides(world, g.coat).ok).toBe(false);
});
