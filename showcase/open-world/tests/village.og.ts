// The village as `og test` plays it: file.buildings raises a house on each
// plot a rule builds on (sloped, on a foundation), every door leaf an og.Door,
// and the roads' scatter lines them with lit lamps. The street, the lodge's
// foundation and steps, the air, the lodge's two floors, the road, its cut
// and verge, and the road at dusk are framed for the eye.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";

interface GetDump<T> {
  value: T;
}

const VIEWS = ["street", "foundation", "air", "hall", "upstairs", "road", "cut", "dusk"] as const;
const shot = (at: number, index: number, png: string) => `${at}:set:Vistas.index=${index};${(at + 0.6).toFixed(2)}:screenshot:${png}.png`;
const tap = (at: number, key: string) => `${at}:key_down:${key};${(at + 0.03).toFixed(2)}:key_up:${key}`;

test("the village stands on its plots with its doors, the roads carry lit lamps, and its views are drawn", async () => {
  const run = await runPlaytest({
    runs: 1,
    require: ["the lodge from the street", "the lodge's foundation and steps", "the village from the air", "the lodge's hall", "the lodge's upper floor", "down the road", "the road's cut and verge"],
    invariants: ["state:barePlots==0", "state:doorless==0", "state:houses>0", "state:lamps>0"],
    budget: budget(ISLAND_PASSES),
    commands: [
      "0.05:show:playing",
      "0.2:get:Village:village.json",
      shot(0.3, 6, "street"),
      shot(1.0, 7, "foundation"),
      shot(1.7, 1, "air"),
      shot(2.4, 8, "hall"),
      shot(3.1, 9, "upstairs"),
      shot(3.8, 10, "road"),
      shot(4.5, 11, "cut"),
      // Three hours on, three times: the road at half past seven in the evening.
      tap(5.2, "KeyT"),
      tap(5.3, "KeyT"),
      tap(5.4, "KeyT"),
      "5.5:expect:state:hour>19",
      shot(5.6, 10, "dusk"),
      "6.3:quit",
    ].join(";"),
  });
  const village = run.json<GetDump<{ houses: number; doors: number; lamps: number; barePlots: number; doorless: number }>>("village.json").value;
  expect(run.quit, "the script reached quit").toBe(true);
  expect(village.barePlots, "every plot the settlement laid carries a house").toBe(0);
  expect(village.doorless, "every house has its doors, each an og.Door").toBe(0);
  expect(village.doors, "a door at least to a house").toBeGreaterThanOrEqual(village.houses);
  expect(village.lamps, "the roads' scatter stands lit lamps").toBeGreaterThan(0);
  for (const view of VIEWS) run.frame(`${view}.png`, () => expect(run.png(`${view}.png`).width, `${view} is drawn`).toBe(1280));
});
