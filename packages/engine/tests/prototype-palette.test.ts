import { beforeAll, expect, test } from "bun:test";
import { og, type Result } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type GameToken } from "../src/runtime.ts";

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
