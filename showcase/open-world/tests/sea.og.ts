import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";
import { reasonOf, type DrawnDump } from "./drawn.ts";

interface GetDump<T> {
  value: T;
}

describe("the sea", () => {
  test("landing and stepping in ankle-deep water sound once each and throw spray, not dust", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:stepsUnheard==0", "state:swimming==0"],
      commands: [
        "0.05:show:playing",
        // The eastern shelf lies about 0.26 m below sea level at x=108, z=21..26.
        "0.3:teleport:explorer:108,3,24",
        "1:expect:state:grounded==1",
        "1:expect:state:stepSurface==water",
        "1:expect:state:stepSprays==1",
        "1.1:key_down:KeyW",
        "1.65:key_up:KeyW",
        "1.7:expect:state:stepSprays==2",
        "1.7:expect:state:stepDust==0",
        "1.8:quit",
      ].join(";"),
    });
    expect(run.quit).toBe(true);
    expect(run.hashes[0]).toBe(run.hashes[1]);
  });

  test("the explorer falls into the sea, floats and swims, and the driftwood rides the waves", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["entity:explorer:og.Transform.position.y>-6", "state:driftwood>=1"],
      require: ["the explorer throws spray on entry", "the explorer swims"],
      budget: budget(ISLAND_PASSES),
      commands: [
        "0.05:show:playing",
        // Off the south shore, where the ground lies far under the sea.
        "0.3:teleport:explorer:0,6,150",
        "1.6:expect:state:swimming==1",
        "1.6:get:explorer.og.Transform.position:floating.json",
        "1.6:expect:entity:explorer/body:og.Transform.position.y>0.5",
        "1.6:expect:entity:explorer/LeftFoot:og.FootLock.weight==0",
        "1.7:key_down:KeyW",
        "2.5:expect:state:swimming==1",
        "2.5:expect:entity:explorer/body:og.Transform.position.y>0.5",
        "2.7:key_up:KeyW",
        "2.8:get:explorer.og.Transform.position:swum.json",
        "2.8:screenshot:swim.png",
        "2.8:dump_drawn:swim-drawn.json",
        "2.9:teleport:explorer:108,3,-2",
        "3.6:expect:state:swimming==0",
        "3.6:expect:entity:explorer/body:og.Transform.position.y==0",
        "3.7:quit",
      ].join(";"),
    });

    const floating = run.json<GetDump<[number, number, number]>>("floating.json").value;
    const swum = run.json<GetDump<[number, number, number]>>("swum.json").value;
    expect(run.quit).toBe(true);
    expect(run.hashes[0], "the sea replays to the same world").toBe(run.hashes[1]);
    expect(Math.abs(floating[1] - 2), "the explorer floats near the surface (y 2)").toBeLessThan(2.5);
    expect(Math.hypot(swum[0] - floating[0], swum[2] - floating[2]), "a second of W swims somewhere").toBeGreaterThan(1);
    run.frame("swim.png", () => {
      const frame = run.json<DrawnDump>("swim-drawn.json");
      expect(reasonOf(frame, "sea"), "the sea is drawn round the swimmer").toBe("drawn");
      expect(reasonOf(frame, "explorer/body"), "the swimmer is drawn").toBe("drawn");
    });
  });
});
