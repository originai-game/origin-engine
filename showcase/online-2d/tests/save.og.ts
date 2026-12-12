// The farm is kept. A farmer's harvest and a night slept through are saved
// to the platform's slot at dawn; relaunched on the same store, the game
// finds the slot, reads its day and takes the farm up again, in the
// language the player chose (the platform's settings). Back to the
// title starts the game again as a launch does: the same world as a fresh start.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

const key = (at: number, code: string, hold = 0.05) => `${at}:key_down:${code};${at + hold}:key_up:${code}`;

test("a farm kept at dawn, and the language chosen, survive a relaunch", async () => {
  const run = await runPlaytest({
    store: "keep",
    commands: ["0:show:playing", key(0.3, "KeyA", 1.83), key(2.3, "Space"), "2.5:expect:state:harvested==1", "2.6:sleep", "3:expect:state:day==2", "3.2:expect:state:savesAnswered==1", "3.25:lang:zh-CN", "3.3:quit"].join(";"),
    then: [{ commands: [
      "0:show:playing", "1:expect:state:restores==1", "1:expect:state:day==2", "1:expect:state:harvested==1", "1:expect:state:crops0==1", "1:expect:state:zh==1",
      // A new run forgets local checkpoints, not the platform's slot.
      "1.1:menu", "2:expect:state:restores==1", "2:expect:state:day==2", "2:expect:state:harvested==1", "2.1:quit",
    ].join(";") }],
    require: ["the farm is saved to its slot"],
    budget: budget("lights-2d"),
  });
  expect(run.then, "the relaunch ran").toHaveLength(1);
  expect(run.then[0]!.quit).toBe(true);
});

test("an unanswered farm cannot be overwritten at dawn or by an explicit save", async () => {
  const run = await runPlaytest({
    platform: { outcomes: { "store.get": ["timeout"] } },
    commands: ["0:show:playing", "0.4:sleep", "0.8:expect:state:day==2", "0.9:save", "1.1:expect:state:saves==0",
      "1.2:menu", "1.7:show:playing", "1.9:save", "2.3:expect:state:savesAnswered==1", "2.4:quit"].join(";"),
  });
  expect(run.quit).toBe(true);
});

test("back to the title starts the game again, the same world as a launch", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: ["0.05:show:playing", key(0.3, "KeyA", 1.83), key(2.3, "Space"), "2.45:expect:state:harvested==1", "2.5:menu", "2.8:expect:state:harvested==0", "2.8:expect:state:coins0==20", "3:quit"].join(";"),
    // `menu` at 2.5 s runs at the start of the tick after.
    restart: { at: 2.5 + 1 / 60 },
    require: ["the farm starts afresh"],
    budget: budget("lights-2d"),
  });
  expect(run.hashes[0]).toBe(run.hashes[1]);
  expect(run.restart?.first ?? null, "the restarted farm is a fresh start's").toBeNull();
  expect(run.restart?.ok, "the restart check ran and held").toBe(true);
});
