import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";

interface GetDump<T> {
  value: T;
}

interface SatchelDump {
  picked: number;
  relics: number;
  cellLoads: number;
}

describe("the relic caches", () => {
  test("the windward cache streams in as the explorer nears it and its feather goes into the satchel", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:relics<=3", "state:cellsLoaded<=2"],
      require: ["a relic cache streams in near the explorer", "the explorer gathers a relic"],
      budget: budget(ISLAND_PASSES),
      commands: [
        "0.05:show:playing",
        "0.2:expect:state:cellsLoaded==0",
        // The windward cache stands at (28, -18): set the explorer down 12 m short of it, inside its cell's reach.
        "0.3:teleport:explorer:28,70,-6",
        "1.2:expect:state:cellsLoaded>=1",
        "1.2:get:Satchel:near.json",
        // Then drop it onto the cache itself.
        "1.3:teleport:explorer:28,70,-18",
        "2.4:get:Satchel:after.json",
        "2.5:screenshot:cache.png",
        "2.6:quit",
      ].join(";"),
    });

    const near = run.json<GetDump<SatchelDump>>("near.json").value;
    const after = run.json<GetDump<SatchelDump>>("after.json").value;
    expect(run.quit).toBe(true);
    expect(run.hashes[0], "streaming replays to the same world").toBe(run.hashes[1]);
    expect(near.cellLoads, "the cache's cell loaded once the explorer came within its reach").toBeGreaterThanOrEqual(1);
    expect(after.relics, "the feather is in the satchel").toBe(1);
    run.frame("cache.png", () => expect(run.png("cache.png").width, "the cache frame is drawn").toBe(1280));
  });
});
