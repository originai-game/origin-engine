import { expect, test } from "bun:test";
import { defineResource, og, u32 } from "../src/index.ts";
import { beginBundle, type GameToken, type Result } from "../src/runtime.ts";
import { createEngine, loadNativeHost, reloadGame } from "../src/node/index.ts";

function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

test("a native editor can migrate a resource and reject a destructive edit at the same tick", async () => {
  loadNativeHost();
  beginBundle();
  const Score = defineResource("Score", { points: u32() });
  let starts = 0;
  const boot = og.game({
    tick: 60, seed: 1, resources: [Score],
    start(w) { starts++; must(w.resource(Score)).points = 37; },
  });
  const engine = must(createEngine(boot as unknown as GameToken));
  try {
    must(await engine.prepare());
    expect(engine.frame(100).ok).toBe(true);
    const tick = engine.probe.tick();
    expect(tick).toBeGreaterThan(0);
    const read = () => must(engine.world.resource(Score)).points;
    expect(read()).toBe(37);
    const replace = (load: () => Promise<{ default: GameToken }>) =>
      reloadGame(engine, { kind: "code", preserveFields: true, load });
    const broken = await replace(async () => { throw new Error("bad module"); });
    expect(broken.ok).toBe(false);
    expect(read()).toBe(37);
    const lost = await replace(async () => {
      const New = defineResource("Score", { rank: u32() });
      return { default: og.game({ tick: 60, seed: 1, resources: [New] }) as unknown as GameToken };
    });
    expect(lost.ok).toBe(false);
    if (!lost.ok) expect(lost.reason).toContain("Score");
    expect(read()).toBe(37);
    expect(engine.probe.tick()).toBe(tick);

    const grown = () => defineResource("Score", { points: u32(), rank: u32(4) });
    let current: ReturnType<typeof grown> | undefined;
    const patched = must(await replace(async () => {
      current = grown();
      return { default: og.game({
        tick: 60, seed: 1, resources: [current], start() { starts++; },
      }) as unknown as GameToken };
    }));
    expect(patched.kind).toBe("code");
    expect(engine.probe.tick()).toBe(tick);
    expect(starts).toBe(1);
    const state = must(engine.world.resource(current!));
    expect(state.points).toBe(37);
    expect(state.rank).toBe(4);
    expect(engine.frame(50).ok).toBe(true);
    expect(engine.probe.tick()).toBeGreaterThan(tick);
  } finally {
    engine.destroy();
  }
});

test("reloading keeps lazy records first used outside the system declarations", async () => {
  loadNativeHost();
  beginBundle();
  const game = () => og.game({ tick: 60, seed: 2 }) as unknown as GameToken;
  const engine = must(createEngine(game()));
  try {
    must(await engine.prepare());
    const w = engine.world;
    const id = must(w.spawn({ name: "region" }));
    must(w.insert(id, og.Volume, { size: { x: 2, y: 4, z: 8 }, fade: 3 }));
    must(w.resource(og.LensFlare)).intensity = 0.375;
    for (const preserveFields of [true, false, true]) {
      const update = must(await reloadGame(engine, {
        kind: "code", preserveFields, load: async () => ({ default: game() }),
      }));
      expect(update.kind).toBe("code");
      if (update.kind === "code") expect(update.report.dropped).toEqual([]);
      expect(must(w.resource(og.LensFlare)).intensity).toBe(0.375);
      expect(must(w.get(id, og.Volume)).size.z).toBe(8);
      expect(must(w.get(id, og.Volume)).fade).toBe(3);
      expect(engine.frame(20).ok).toBe(true);
    }
  } finally {
    engine.destroy();
  }
});
