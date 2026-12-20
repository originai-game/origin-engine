import { expect, test } from "bun:test";
import { og, type World } from "@origingame/engine";

const scalp = { positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 2, 0, 0, 3, 0, 0, 2, 1, 0]) };
const style = {
  seed: 17,
  guides: 8,
  strands: 35,
  segments: 8,
  length: 0.3,
  density: new Float32Array([0, 0, 0, 1, 1, 1]),
};
const eye = { x: 1, y: 0, z: 2 };
const zero = { x: 0, y: 0, z: 0 };

test("a painted groom follows the same moving surface through reset and a change of camera", () => {
  const g = new og.Groom(scalp, style);
  const before = g.guides.slice();
  const mesh = g.geometry(eye);
  const roots = mesh.positions!.slice();
  expect(mesh.indices!.length).toBe(35 * 8 * 6);
  expect(mesh.dynamic).toBe(true);
  expect(mesh.physics).toBe(false);
  for (let i = 0; i < roots.length; i += 54) expect((roots[i] + roots[i + 3]) / 2).toBeGreaterThanOrEqual(2);
  const moved = scalp.positions.map((x, i) => (i % 3 === 0 ? x + 0.13 : x));
  g.step(1 / 60, { positions: moved });
  const copy = g.guides.slice();
  const redirected = g.geometry({ x: -2, y: 1, z: 0 });
  expect(g.guides).toEqual(copy);
  for (let i = 0; i < copy.length; i += 27) expect(copy[i]).toBeCloseTo(before[i] + 0.13, 5);
  for (let i = 0; i < roots.length; i += 54) {
    const p = redirected.positions!;
    expect((p[i] + p[i + 3]) / 2).toBeCloseTo((roots[i] + roots[i + 3]) / 2 + 0.13, 5);
  }
  g.reset(scalp.positions);
  expect(g.guides).toEqual(before);
  expect(g.geometry(eye).positions).toEqual(roots);
  expect(new og.Groom(scalp, style).guides).toEqual(before);
});

test("authored guides rotate with the scalp, keep lengths under wind and respond to a solid capsule", () => {
  const g = new og.Groom(scalp, {
    guides: 1,
    strands: 5,
    segments: 3,
    stiffness: 0,
    roots: new Float32Array([1, 0.25, 0.5]),
    edges: new Float32Array([0, 0, 0.1, 0, 0, 0.1, 0, 0, 0.1]),
  });
  const p = g.guides;
  expect(p.slice(0, 3)).toEqual(new Float32Array([2.25, 0.5, 0]));
  expect(p[11]).toBeCloseTo(0.3, 6);
  g.reset(scalp.positions.map((x, i) => (i % 3 === 2 ? scalp.positions[i - 1] : i % 3 === 1 ? 0 : x)));
  expect(p[10]).toBeCloseTo(-0.3, 6);
  g.reset(scalp.positions);
  const a = { x: p[0] - 0.1, y: p[1] + 0.02, z: 0.2 },
    b = { ...a, x: p[0] + 0.1 };
  g.step(1 / 60, { gravity: zero, capsules: [{ a, b, radius: 0.045 }] });
  expect(p[7]).toBeLessThan(a.y - 0.044);
  g.reset();
  for (let i = 0; i < 90; i++) g.step(1 / 60, { wind: { x: 3, y: 0, z: 0 } });
  expect(p[9]).toBeGreaterThan(p[0] + 0.12);
  for (let j = 3; j < 12; j += 3)
    expect(Math.hypot(p[j] - p[j - 3], p[j + 1] - p[j - 2], p[j + 2] - p[j - 1])).toBeCloseTo(0.1, 5);
});

test("coats are isolated per world and a long lock settles in still air", () => {
  const world = {} as World;
  const surface = { positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 0, 1]) };
  const desc = { guides: 1, strands: 1, segments: 18, length: 0.415, curl: 0.008, turns: 1.6, stiffness: 0.085, drag: 12 };
  const lock = og.Groom.forWorld(world, "lock", surface, desc);
  expect(og.Groom.forWorld(world, "lock", surface, desc)).toBe(lock);
  expect(og.Groom.forWorld({} as World, "lock", surface, desc)).not.toBe(lock);
  expect(og.Groom.forWorld(world, "other", surface, desc)).not.toBe(lock);
  for (let i = 0; i < 120; i++) lock.step(1 / 60);
  const tip = lock.guides.slice(-3);
  for (let i = 0; i < 30; i++) lock.step(1 / 60);
  expect(Math.hypot(...lock.guides.slice(-3).map((x, i) => x - tip[i]))).toBeLessThan(0.0001);
});

test("self contact separates neighbouring tips without unpinning their roots", () => {
  const surface = { positions: new Float32Array([0, 0, 0, 0.001, 0, 0, 0, 0.001, 0]) };
  const lock = new og.Groom(surface, { guides: 2, strands: 2, segments: 1, stiffness: 0, separation: 0.01 });
  const before = lock.guides.slice();
  lock.step(1 / 120, { gravity: zero });
  const p = lock.guides;
  for (const i of [0, 6]) expect(p.slice(i, i + 3)).toEqual(before.slice(i, i + 3));
  expect(Math.hypot(p[3] - p[9], p[4] - p[10], p[5] - p[11])).toBeGreaterThan(0.009);
});

test("painted length, lay and RGBA pigment follow barycentric surface coordinates", () => {
  const surface = {
    positions: scalp.positions.slice(0, 9),
    colors: new Float32Array([1, 0, 0, 0, 0, 1, 0, 0.4, 0, 0, 1, 1]),
  };
  const desc = { guides: 1, strands: 4, segments: 1, roots: new Float32Array([0, 0.25, 0.5]) };
  const base = new og.Groom(surface, desc).guides;
  const coat = new og.Groom(surface, {
    ...desc,
    flow: new Float32Array([1, 0, 0, 1, 0, 0, 0, 1, 0]),
    lengths: new Float32Array([1, 3, 2]),
  });
  const p = coat.guides;
  expect(p[3] - p[0]).toBeCloseTo(base[5] * Math.SQRT2, 5);
  expect(p[4] - p[1]).toBeCloseTo(p[3] - p[0], 5);
  expect(p[5]).toBeCloseTo(0, 6);
  const { positions, colors } = coat.geometry(eye);
  for (let i = 0; i < 48; i += 12) {
    const sum = colors![i] + colors![i + 1] + colors![i + 2];
    expect(colors![i + 1] / sum).toBeCloseTo((positions![i] + positions![i + 3]) / 2, 5);
    expect(colors![i + 2] / sum).toBeCloseTo((positions![i + 1] + positions![i + 4]) / 2, 5);
  }
});

test("a nearer guide on the reverse face of a thin ear cannot pull hair through the skin", () => {
  const skin = { positions: new Float32Array([0,0,0, 1,0,0, 0,1,0, 0,0,-0.001, 0,1,-0.001, 1,0,-0.001]) };
  const coat = new og.Groom(skin, {
    guides: 2, strands: 32, segments: 2, clump: 0,
    roots: new Float32Array([0, 1, 0, 1, 0.3, 0.3]),
    density: new Float32Array([1, 1, 1, 0, 0, 0]),
  });
  const p = coat.geometry(eye).positions!;
  for (let i = 14; i < p.length; i += 18) expect(p[i]).toBeGreaterThan(0.1);
});

test("invalid scalp and motion inputs fail before changing the guide state", () => {
  expect(() => new og.Groom(scalp, { flow: new Float32Array(3) })).toThrow();
  expect(() => new og.Groom(scalp, { lengths: new Float32Array(6) })).toThrow();
  expect(() => new og.Groom({ ...scalp, colors: new Float32Array(12) })).toThrow();
  expect(() => new og.Groom(scalp, { guides: 1, roots: new Float32Array([0, 0.8, 0.3]) })).toThrow();
  expect(() => new og.Groom(scalp, { guides: 1, roots: new Float32Array([2, 0, 0]) })).toThrow();
  expect(() => new og.Groom(scalp, { density: new Float32Array(6) })).toThrow();
  expect(() => new og.Groom({ ...scalp, indices: new Uint32Array([0, 1, 6]) })).toThrow();
  const g = new og.Groom(scalp, style),
    before = g.guides.slice();
  expect(() => g.step(0)).toThrow();
  expect(() => g.step(1 / 60, { positions: new Float32Array(18) })).toThrow();
  expect(g.guides).toEqual(before);
});
