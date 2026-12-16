// The vertical slice of Vaelen Reach as `og test` plays it at 1280x720:
// title screen -> meadow start -> gather the hearth ember and kindle the
// Hearthstone Cairn wayshrine -> warden's lodge yard -> cobblestone village
// lane -> coastal grotto mouth & chamber -> dusk lantern-lit village road.
// Carries the showcase's GPU pass budget and verifies two runs end on one hash.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";

const LONG = 1_200_000;
const tap = (at: number, key: string) => `${at}:key_down:${key};${(at + 0.03).toFixed(2)}:key_up:${key}`;
const SHOTS = ["title", "meadow", "shrine", "lodge", "road", "mouth", "grotto", "dusk"] as const;

test("Vaelen Reach vertical slice: title, kindling, lodge yard, village road, grotto, and dusk", async () => {
  const run = await runPlaytest({
    runs: 2,
    size: "1280x720",
    invariants: ["entity:explorer:og.Transform.position.y>-15", "state:discoveredCount<=3", "state:kindledCount<=3"],
    require: ["the explorer gathers a relic", "a wayshrine is discovered", "a wayshrine is kindled", "the lodge from the street", "down the road", "the grotto's mouth", "the grotto's chamber"],
    budget: budget(ISLAND_PASSES),
    commands: [
      "0:show:title",
      "0.4:screenshot:title.png",
      "0.5:show:playing",
      "1.1:screenshot:meadow.png",
      // Sprint over the ember cache to the Hearthstone Cairn and kindle it.
      "1.2:key_down:ShiftLeft",
      "1.2:key_down:KeyW",
      "2.15:key_up:KeyW",
      "2.15:key_up:ShiftLeft",
      "2.3:expect:state:atShrine==1",
      "2.3:expect:state:relics==1",
      "2.35:key_down:KeyE",
      "3.3:key_up:KeyE",
      "3.5:expect:state:kindledCount==1",
      "4.2:screenshot:shrine.png",
      // Frame the lodge yard, cobblestone village lane, grotto mouth, chamber, and dusk road.
      "5.8:set:Vistas.index=6",
      "6.4:screenshot:lodge.png",
      "6.5:set:Vistas.index=10",
      "7.1:screenshot:road.png",
      "7.2:set:Vistas.index=2",
      "7.8:screenshot:mouth.png",
      "7.9:set:Vistas.index=4",
      "8.5:screenshot:grotto.png",
      "8.6:set:Vistas.index=10",
      tap(8.7, "KeyT"),
      tap(8.8, "KeyT"),
      tap(8.9, "KeyT"),
      "9.0:expect:state:hour>19",
      "9.7:screenshot:dusk.png",
      "9.8:quit",
    ].join(";"),
  });

  expect(run.quit, "the vertical slice reached quit").toBe(true);
  expect(run.hashes[0], "two runs of the vertical slice end on one hash").toBe(run.hashes[1]);
  for (const name of SHOTS) {
    run.frame(`${name}.png`, () => expect(run.png(`${name}.png`).width, `${name} is drawn at 1280`).toBe(1280));
  }
}, LONG);
