// A cave of the caves stage's defaults, cooked, is a place to play in.
//
// Ways it could fail: its mouth, a passage or a step in its floor stops a
// person; the navmesh ends at the mouth or crosses rock; `#spots` names places
// off the floor; what is drawn is not what is walked on.
import { beforeAll, expect, test } from "bun:test";
import { og, type Vector3 } from "@origingame/engine";
import { fileURLToPath } from "node:url";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type GameToken } from "../src/runtime.ts";
import { cookProject } from "./support/og-bin.ts";

beforeAll(() => { loadNativeHost(); });

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

test("a person walks from a cave's mouth to its last room and back out", () => {
  const root = fileURLToPath(new URL("./fixtures/cave/", import.meta.url));
  cookProject(root, fileURLToPath(new URL("../../../", import.meta.url)));
  const game = og.game({ tick: 60, seed: 1, start(w) {
    const { data, geometry } = must(og.terrain.load(w, "base/terrain/hill"));
    const ground = must(w.spawn({}));
    must(w.insert(ground, og.Terrain, { data }));
    must(w.insert(ground, og.Collider, { shape: "heightfield", mesh: geometry }));
  } });
  const engine = must(createEngine(game as unknown as GameToken, { root }));
  try {
    const w = engine.world, table = "base/terrain/hill#spots";
    must(engine.advance(2));
    must(og.table.load(w, table, og.Spot));
    const spot = (id: string) => must(og.table.get(w, must(og.table.row(w, table, id)), og.Spot)).position;
    const mouth = spot("cave1-entrance"), last = spot("cave1-treasure");
    const { mesh: nav } = must(og.nav.load(w, "base/nav/walk"));
    const person = must(w.spawn({ position: { x: mouth.x, y: mouth.y + 1.2, z: mouth.z } }));
    must(w.insert(person, og.Collider, { shape: "capsule", radius: 0.35, height: 1.1 }));
    must(w.insert(person, og.CharacterController, { maxSlope: 48, stepHeight: 0.4, snapDistance: 0.35 }));
    const at = () => must(w.get(person, og.Transform)).position;
    const walk = (from: Vector3, to: Vector3) => {
      const path = must(og.nav.findPath(w, { nav, from, to }));
      expect(path.complete).toBe(true);
      expect(path.length).toBeGreaterThan(30);
      // At 3 m a second, and as long again for what it slides along.
      let ticks = Math.ceil((2 * 60 * path.length) / 3);
      for (const p of path.points) {
        for (; ticks > 0; ticks--) {
          const { x, z } = at(), off = Math.hypot(p.x - x, p.z - z);
          if (off < 0.35) break;
          must(w.set(person, og.CharacterController, { move: { x: (3 * (p.x - x)) / off, y: 0, z: (3 * (p.z - z)) / off } }));
          must(engine.advance(1));
        }
      }
      const { x, y, z } = at();
      expect(Math.hypot(to.x - x, to.z - z)).toBeLessThan(0.5);
      // Its middle stands 0.9 m over the floor.
      expect(Math.abs(y - 0.9 - to.y)).toBeLessThan(0.5);
    };
    walk(mouth, last);
    // Rock is over it there, but for what a shaft lets in.
    expect(must(og.terrain.sample(w, { data: must(og.terrain.load(w, "base/terrain/hill")).data, x: last.x, z: last.z })).height).toBeGreaterThan(last.y + 5);
    walk(last, mouth);
  } finally { engine.destroy(); }
}, 120000);
