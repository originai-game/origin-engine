// A new journey as `og test` plays it (src/restart.ts): the explorer digs
// the barrow (a terrain edit, the cairn's instance set freed), kindles the
// hearth shrine (its court stamped, the grove's glade opened, the journal
// saved), then picks New journey from the pause menu: one tick later the
// world is a fresh start's after its first tick.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";


test("New journey goes back to the island as start built it", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: ["the explorer digs up the barrow", "a wayshrine is kindled", "a new journey starts the island afresh"],
    invariants: ["state:kindledCount<=1"],
    budget: budget(ISLAND_PASSES),
    commands: [
      "0.05:show:playing",
      "0.1:stand:barrow",
      "0.7:key_down:KeyE",
      "1.7:key_up:KeyE",
      "1.8:expect:state:dug==1",
      "1.9:stand:start",
      "2.25:key_down:ShiftLeft",
      "2.25:key_down:KeyW",
      "3.2:key_up:KeyW",
      "3.2:key_up:ShiftLeft",
      "3.55:key_down:KeyE",
      "4.5:key_up:KeyE",
      "4.6:expect:state:kindledCount==1",
      "4.6:expect:state:courtOpen==1",
      "4.7:show:paused",
      "4.76:ui:activate:#new-journey",
      "4.82:ui:activate:#replace-journal-cancel",
      "4.9:expect:state:kindledCount==1",
      "4.92:ui:activate:#new-journey",
      "5.0:ui:activate:#replace-journal-confirm",
      "5.1:expect:state:dug==0",
      "5.1:expect:state:pitDepth==0",
      "5.1:expect:state:cairnStones==6",
      "5.1:expect:state:kindledCount==0",
      "5.1:expect:state:courtOpen==0",
      "5.5:expect:ui:text:New Game",
      "5.5:ui:activate:#embark",
      "5.8:screenshot:afresh.png",
      "5.9:key_down:ShiftLeft",
      "5.9:key_down:KeyW",
      "6.85:key_up:KeyW",
      "6.85:key_up:ShiftLeft",
      "7.2:key_down:KeyE",
      "8.15:key_up:KeyE",
      "8.3:expect:state:kindledCount==1",
      "8.3:expect:state:journalSaves>=1",
      "8.4:quit",
    ].join(";"),
    // The ui step at 5 s runs in the tick after it, and the press applies at the start of the next frame: the
    // restore lands before tick 302, the new journey's first.
    restart: { at: 5 + 2 / 60 },
  });
  expect(run.quit, "the script reached quit").toBe(true);
  expect(run.hashes[0], "two runs end on one hash").toBe(run.hashes[1]!);
  expect(run.restart?.ok, `the restarted world is a fresh start's: ${run.restart?.first ?? ""}`).toBe(true);
  run.frame("afresh.png", () => expect(run.png("afresh.png").width, "the island is drawn afresh").toBe(1280));
});
