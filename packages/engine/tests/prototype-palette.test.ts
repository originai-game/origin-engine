import { beforeAll, expect, test } from "bun:test";
import { og, type Result } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type GameToken } from "../src/runtime.ts";
import { fileURLToPath } from "node:url";
import { cookProject } from "./support/og-bin.ts";

beforeAll(() => { loadNativeHost(); });

function must<T>(r: Result<T>): T {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

test("a multipart prototype shares placements and explicit levels; failure leaves no half palette", () => {
  const game = og.game({ start() {} });
  const { world } = must(createEngine(game as unknown as GameToken, { project: { profile: "3d" } }));
  const sites = must(og.procgen.place({ columns: 8, rows: 8, heights: new Float32Array(64), layers: [{ kind: 7, radius: 1 }] }));
  expect(sites.instances.length).toBeGreaterThan(32);
  const instances = must(og.terrain.createInstances(world, sites.instances));
  const geometry = must(og.render.boxGeometry(world, {}));
  const coarse = must(og.render.boxGeometry(world, { width: 0.8 }));
  const material = must(og.render.standardMaterial(world, {}));
  let calls = 0;
  const entry = { kind: 7, source: () => {
    calls++;
    return [{ geometry, material, coarse, coarseError: 0.1 }, { geometry, material }];
  } };
  expect(og.procgen.mountPalette(world, instances, [entry, entry]).ok).toBe(false);
  expect(calls).toBe(0);
  const missing = { kind: 9, source: "base/models/missing" };
  expect(og.procgen.mountPalette(world, instances, [missing, entry]).ok).toBe(false);
  expect(calls).toBe(0);
  const mounted = must(og.procgen.mountPalette(world, instances, [entry], { name: "oak" }));
  expect(calls).toBe(1);
  expect(mounted.length).toBe(2);
  for (const e of mounted) {
    const cover = must(world.get(e, og.GroundCover));
    expect([cover.instances, cover.kind]).toEqual([instances, 7]);
  }
  expect(must(world.get(mounted[0]!, og.CoverMesh)).coarse).toBe(coarse);
  expect(og.procgen.mountPalette(world, instances, [{ ...entry, kind: 1 }, entry], { name: "oak" }).ok).toBe(false);
  expect(world.find("oak-1-0")).toBeNull();
  expect(world.find("oak-7-0")).toBe(mounted[0]);
});

// Four kinds of one placement, each with colliders of its own, and a ball
// dropped on every site. Swapping one kind's source between a generator and
// a cooked model while they fall must leave every ball's path bit for bit.
test("swapping a kind's source moves no site and no collision", () => {
  const root = fileURLToPath(new URL("./fixtures/terrain/", import.meta.url));
  cookProject(root, fileURLToPath(new URL("../../../", import.meta.url)));
  const kinds = [0, 1, 2, 3];
  const placed = must(og.procgen.place({ columns: 24, rows: 24, heights: new Float32Array(576),
    layers: kinds.map((kind) => ({ kind, radius: 3, footprint: 3, seed: kind + 1, minScale: 0.7, maxScale: 1.3 })) }));
  const at = new DataView(placed.instances.buffer, placed.instances.byteOffset);
  const run = (swaps: boolean) => {
    const engine = must(createEngine(og.game({ start() {} }) as unknown as GameToken, { root }));
    try {
      const { world } = engine;
      const instances = must(og.terrain.createInstances(world, placed.instances));
      const material = must(og.render.standardMaterial(world, {}));
      const made = () => [{ geometry: must(og.render.boxGeometry(world, {})), material }];
      const draw = (kind: number, source: typeof made | string) =>
        must(og.procgen.mountPalette(world, instances, [{ kind, source }], { name: "prop", position: { x: 2, y: 0, z: 1 } }));
      const drawn = kinds.map((kind) => draw(kind, made));
      for (const kind of kinds) {
        const solid = must(world.spawn({ position: { x: 2, y: 0, z: 1 } }));
        must(world.insert(solid, og.Collider, { shape: "sphere", radius: 0.5 + kind * 0.1, instances, instanceKind: kind }));
      }
      const balls = Array.from({ length: placed.count }, (_, i) => {
        const x = at.getFloat32(32 * i, true) + 2.1, z = at.getFloat32(32 * i + 8, true) + 1.05;
        const ball = must(world.spawn({ position: { x, y: 3, z } }));
        must(world.insert(ball, og.RigidBody, {}));
        must(world.insert(ball, og.Collider, { shape: "sphere", radius: 0.2 }));
        return ball;
      });
      const path: number[] = [];
      for (const [step, source] of ["base/models/boulder", made].entries()) {
        for (const kind of kinds) {
          if (swaps) {
            for (const e of drawn[kind]!) must(world.despawn(e));
            drawn[kind] = draw(kind, source);
            const [e] = drawn[kind]!;
            expect(world.get(e!, og.CoverModel).ok).toBe(step === 0);
            const cover = must(world.get(e!, og.GroundCover));
            expect([cover.instances, cover.kind]).toEqual([instances, kind]);
            expect(must(world.get(e!, og.Transform)).position).toMatchObject({ x: 2, y: 0, z: 1 });
          }
          must(engine.advance(12));
          for (const b of balls) {
            const { position: p } = must(world.get(b, og.Transform));
            path.push(p.x, p.y, p.z);
          }
        }
      }
      return path;
    } finally { engine.destroy(); }
  };
  const still = run(false), n = placed.count * 3;
  expect(placed.count).toBeGreaterThan(20);
  // The balls did roll off what they fell on.
  const rolled = Array.from({ length: placed.count }, (_, i) => Math.hypot(...[0, 2].map((k) => still[still.length - n + 3 * i + k]! - still[3 * i + k]!)));
  expect(rolled.filter((d) => d > 0.2).length).toBeGreaterThan(placed.count / 2);
  expect(run(true)).toEqual(still);
}, 60000);
