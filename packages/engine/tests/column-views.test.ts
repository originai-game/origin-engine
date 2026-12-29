// The columns a system read are garbage once their column has moved.
import { expect, test } from "bun:test";
import { og, defineComponent, defineSystem, f32 } from "@origingame/engine";
import { must, start } from "./support/tile-walk.ts";

declare const Bun: { gc(force: boolean): void };

test("columns that moved as entities came and went are not held on to", async () => {
  const Body = defineComponent("Body", { x: f32(0) });
  const seen: WeakRef<object>[] = [];
  const Churn = defineSystem("Churn", { writes: [Body] }, (q, _time, world) => {
    for (const a of q.archetypes()) seen.push(new WeakRef(a.column(Body).x));
    for (const e of must(og.play.entitiesWith(world, "Body")).slice(0, 2)) must(world.despawn(e));
    for (let i = 0; i < 2; i++) must(world.insert(must(world.spawn({ bare: true })), Body, { x: i }));
  });
  const e = start("scripted", og.game({ tick: 60, seed: 1, systems: [Churn] }));
  try {
    // A step at a time, as frames come: a job's own references end with it.
    for (let i = 0; i < 60; i++) {
      must(e.advance(1));
      await new Promise((r) => setTimeout(r, 0));
    }
    Bun.gc(true);
    expect(new Set(seen).size).toBeGreaterThan(50);
    expect(seen.filter((r) => r.deref() !== undefined).length).toBeLessThan(10);
  } finally {
    e.destroy();
  }
});
