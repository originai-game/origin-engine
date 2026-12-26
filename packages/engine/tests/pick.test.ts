// What a person points at (probe `pick`): the thing, its box and what it
// belongs to, as `describe` sees the same frame; a point is never answered
// from a frame the world has moved on from.
import { beforeAll, expect, test } from "bun:test";
import { og } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine } from "../src/runtime.ts";

beforeAll(() => {
  loadNativeHost();
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

test("a pick names the part, its box and its parents, and follows a move within the tick", () => {
  const engine = must(createEngine(og.game({})));
  const { world, probe } = engine;
  const camera = must(world.resource(og.Camera));
  camera.position = { x: 0, y: 0, z: 10 };
  camera.quaternion = og.transform.lookAt(camera.position, { x: 0, y: 0, z: 0 });
  const geometry = must(og.render.boxGeometry(world, {}));
  const material = must(og.render.standardMaterial(world, {}));
  const cart = must(world.spawn({ name: "cart", position: { x: -1.5, y: 0, z: 0 } }));
  const wheel = must(world.spawn({ name: "wheel", parent: cart, position: { x: 3, y: 0, z: 0 } }));
  for (const e of [cart, wheel]) must(world.insert(e, og.Mesh, { geometry, material }));
  expect(engine.advance(1).ok).toBeTrue();

  const shown = (id: string) => probe.describe()!.entities.find((e) => e.id === id)!;
  const at = shown("wheel").point;
  const hit = probe.pick(at.x, at.y)!;
  const [w, c] = [shown("wheel").box, shown("cart").box];
  expect(hit).toMatchObject({ entity: "wheel", kind: "mesh", asset: null, rect: w });
  expect(hit.parents.map((p) => p.entity)).toEqual(["cart"]);
  // The cart's box holds both boxes, drawn apart.
  expect(hit.parents[0].rect.x).toBeCloseTo(c.x, 3);
  expect(hit.parents[0].rect.width).toBeCloseTo(w.x + w.width - c.x, 3);
  expect(probe.pick(shown("cart").point.x, shown("cart").point.y)).toMatchObject({ entity: "cart", rect: c, parents: [] });

  must(world.set(wheel, og.Transform, { position: { x: 3, y: 2, z: 0 } }));
  expect(probe.pick(at.x, at.y)).toBeNull();
  const moved = shown("wheel").point;
  expect(probe.pick(moved.x, moved.y)?.entity).toBe("wheel");
  engine.destroy();
});
