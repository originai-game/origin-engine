import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { generateIsland } from "../lib/carve.ts";
import { budget, ISLAND_PASSES } from "./budget.ts";

interface GetDump<T> {
  value: T;
}

interface IslandDump {
  semanticSites: number;
  semanticRoads: number;
  semanticPlots: number;
  nearestSite: string;
}

interface RoadsDump {
  roads: number;
  length: number;
}

interface VillageDump {
  houses: number;
  lamps: number;
}

describe("the island's settlement", () => {
  test("roads, their lamps, the village on its plots and the pilgrim follow what the generator laid, wisps roam the baked meadow, and the chart draws it from above", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:pilgrimDistance>=0", "state:meadowPolygons>0"],
      require: ["the pilgrim walks the road", "a wisp drifts across the meadow", "the island chart opens"],
      budget: budget(ISLAND_PASSES),
      commands: [
        "0.05:show:playing",
        "0.2:get:Island:island.json",
        "0.2:get:Roads:roads.json",
        "0.2:get:Village:village.json",
        "1.0:key_down:KeyM",
        "1.05:key_up:KeyM",
        "1.1:expect:state:chartOpen==1",
        "1.6:screenshot:chart.png",
        "1.7:key_down:KeyM",
        "1.75:key_up:KeyM",
        "1.8:expect:state:chartOpen==0",
        "6.0:expect:state:pilgrimDistance>5",
        "6.0:expect:state:wispArrivals>=1",
        "6.1:quit",
      ].join(";"),
    });

    const island = run.json<GetDump<IslandDump>>("island.json").value;
    const roads = run.json<GetDump<RoadsDump>>("roads.json").value;
    const village = run.json<GetDump<VillageDump>>("village.json").value;
    expect(run.quit).toBe(true);
    expect(run.hashes[0], "the island's settlement replays to the same world").toBe(run.hashes[1]);
    const { sites, roads: generatedRoads, plots } = generateIsland().settlement;
    expect(sites.length, "the roads stage chose its three sites").toBe(3);
    expect(roads.roads, "a road was laid for every generated road").toBe(generatedRoads.length);
    expect(village.lamps, "the roads' scatter lines them with lit lamps").toBeGreaterThan(10);
    expect(village.houses, "the village builds on the settlement's plots").toBeGreaterThan(0);
    expect(village.houses, "a house to a plot at most").toBeLessThanOrEqual(plots.length);
    expect(roads.length, "the pilgrim's road is long").toBeGreaterThan(50);
    // The cooked terrain persists the same settlement for og.terrain's world queries.
    expect(island.semanticSites, "og.terrain.sites lists the generated sites").toBe(sites.length);
    expect(island.semanticRoads, "og.terrain.roads lists the generated roads").toBe(generatedRoads.length);
    expect(island.semanticPlots, "og.terrain.plots lists the generated plots").toBe(plots.length);
    run.frame("chart.png", () => {
      // The chart is open over the frame (its island image is the chart camera's target; no colour is counted).
      expect(run.png("chart.png").width, "the chart's frame is drawn").toBe(1280);
    });
  });
});
