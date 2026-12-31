// Buildings asked for by the simulation, made beside it and ready at a tick
// (og.procgen.buildingLater).
//
// Ways it could fail, and the test that catches each:
// - it answers early or late, another building than og.procgen.building's, or
//   the same one for ever; one that cannot stand is never refused, or without
//   its reason; or the first tick's is not there in it → "a building comes
//   when it is due …"
// - a restored or rolled back world loses what it asked for, waits again, or
//   answers at another tick → "a save taken at any tick …"
// - a late building's tick is not journaled, or a replay does not hold it to
//   it → "a replay makes a late building ready …"
import { expect, test } from "bun:test";
import { defineResource, defineSystem, og, u32 } from "@origingame/engine";
import type { BuildingDesc, World } from "@origingame/engine";
import { hashes, must, start } from "./support/tile-walk.ts";

const hut = (width: number) => ({
  footprint: [{ x: 0, y: 0 }, { x: width, y: 0 }, { x: width, y: 5 }, { x: 0, y: 5 }],
  storeys: [{ height: 3 }], wall: 0.3, openings: [{ width: 0.9, height: 2.1 }],
  roof: { kind: "gable", angle: 35 }, interior: { rooms: [1] },
}) as unknown as BuildingDesc;
const Later = defineResource("Later", { at: u32(0) });
/** Two huts asked for four ticks apart, each built where its answer says its roof starts. */
const Build = defineSystem("Build", { writes: [Later, og.Transform] }, (_q, _time, world) => {
  const later = must(world.resource(Later));
  later.at++;
  for (const [i, width] of [6, 7].entries()) {
    if (later.at < 3 + i * 4 || world.find(`hut-${i}`) !== null) continue;
    const built = must(og.procgen.buildingLater(world, hut(width), 5));
    if (built) must(world.spawn({ name: `hut-${i}`, position: { x: built.collision.positions.length, y: built.top, z: 0 } }));
  }
});
const game = og.game({ tick: 60, seed: 1, systems: [Build], resources: [Later] });

test("a building comes when it is due, as og.procgen.building makes it, and once", () => {
  const e = start("scripted", og.game({ tick: 60, seed: 1 }));
  try {
    const w = e.world as unknown as World, ask = (d: BuildingDesc) => og.procgen.buildingLater(w, d, 5);
    const flat = { ...hut(6), storeys: [] }, refused = og.procgen.building(flat);
    expect(refused.ok).toBeFalse();
    // The first tick's are there in it.
    expect(must(ask(hut(6)))).toEqual(must(og.procgen.building(hut(6))));
    expect(ask(flat)).toEqual(refused as never);
    expect(og.loading.idle(w)).toBeTrue();
    e.advance(1);
    expect(must(ask(hut(6)))).toBeNull();
    expect(og.loading.idle(w)).toBeFalse();
    e.advance(5);
    expect(must(ask(hut(6)))).toBeNull();
    e.advance(1);
    expect(must(ask(hut(6)))).toEqual(must(og.procgen.building(hut(6))));
    // Answered, it is asked for anew.
    expect(must(ask(hut(6)))).toBeNull();
    // One that cannot be built is refused when it is due.
    expect(must(ask(flat))).toBeNull();
    e.advance(6);
    expect(ask(flat)).toEqual(refused as never);
  } finally { e.destroy(); }
});

test("a save taken at any tick goes on, in a new engine and in its own, as the world it was taken from", () => {
  const a = start("scripted", game);
  try {
    const saves: string[] = [], made: number[] = [];
    const run = (e: typeof a, ticks: number) => hashes(e, ticks) as unknown as number[];
    for (let t = 0; t < 20; t++) {
      made.push(...run(a, 1));
      saves.push(must((a.world as unknown as World).snapshot()) as unknown as string);
    }
    made.push(...run(a, 8));
    const w = a.world as unknown as World;
    expect(["hut-0", "hut-1"].map(n => w.find(n) !== null)).toEqual([true, true]);
    const apart = saves.flatMap((save, t) => {
      const b = start("scripted", game);
      try {
        return ([["new", b], ["same", a]] as const).flatMap(([name, e]) => {
          must((e.world as unknown as World).restore(save as never) as never);
          const at = run(e, 8).findIndex((h, k) => h !== made[t + 1 + k]);
          return at < 0 ? [] : [`${name} engine, saved after tick ${t + 1}, apart ${at + 1} later`];
        });
      } finally { b.destroy(); }
    });
    expect(apart).toEqual([]);
  } finally { a.destroy(); }
});

test("a replay makes a late building ready at the tick the journal holds", () => {
  const run = (kind: "display" | "scripted", loads?: ReturnType<typeof og.load.completions>) => {
    const e = start(kind, game);
    try {
      if (loads) must(og.load.replayCompletions(e.world as unknown as World, loads) as never);
      return { made: hashes(e, 30), loads: [...og.load.completions(e.world as unknown as World)] };
    } finally { e.destroy(); }
  };
  const due = run("scripted");
  expect(due.loads.map(l => [l.kind, l.request, l.ok])).toEqual([["building", 0, true], ["building", 1, true]]);
  const held = run("scripted", due.loads.map(l => ({ ...l, tick: l.tick + 7 * (1 - l.request) })));
  expect(held.made).not.toEqual(due.made);
  expect(run("display", held.loads).made).toEqual(held.made);
});
