// The village's furnishings as `og test` plays them (src/village.ts): the
// explorer reaches the lodge's yard and the furnishings' streaming group is
// asked for, shows its loading stage until it is resident, and is let go
// (unloaded) as the explorer leaves (for the grotto); back at the yard it
// arrives again.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";

/** The camera faces the same rooms on both sides of the unload. */
const HALL_VISTA = 8;
type RenderDump = { scatter: { scatters: { name: string | null; triangles: number }[] | null } };

test("the village's furnishings stream in by the lodge and out away from it", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "the village's furnishings are asked for as the explorer nears the lodge",
      "the village's furnishings are resident",
      "the village's furnishings are let go as the explorer leaves",
    ],
    invariants: ["state:furnishLoads<=2"],
    budget: budget(ISLAND_PASSES),
    commands: [
      "0.05:show:playing",
      "0.3:expect:state:furnishing==0",
      "0.3:expect:state:furnishState==0",
      "0.4:stand:yard",
      "0.45:expect:state:furnishing==1",
      `1.4:set:Vistas.index=${HALL_VISTA}`,
      "1.6:expect:state:furnishState==3",
      "1.6:expect:state:furnishLoads==1",
      "1.6:screenshot:resident.png",
      "1.6:dump_render:resident.json",
      "1.7:stand:sight",
      `1.8:set:Vistas.index=${HALL_VISTA}`,
      "1.9:expect:state:furnishing==0",
      "1.9:expect:state:furnishState==0",
      "2.0:screenshot:released.png",
      "2.0:dump_render:released.json",
      "2.1:stand:yard",
      "3.0:expect:state:furnishState==3",
      "3.0:expect:state:furnishLoads==2",
      "3.1:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
  expect(run.hashes[0], "two runs end on one hash").toBe(run.hashes[1]!);
  for (const phase of ["resident", "released"]) {
    run.frame(`${phase}.png`, () => {
      const { scatters } = run.json<RenderDump>(`${phase}.json`).scatter;
      const drawn = (name: string) => scatters?.some((s) => s.name === name && s.triangles > 0);
      // The chest also serves the quest, so it stays when the shelves unload.
      expect(drawn("piece-6"), "chests").toBe(true);
      expect(drawn("piece-7"), "shelves").toBe(phase === "resident");
    });
  }
});
