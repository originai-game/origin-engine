import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("accepts healer quest, collects a TableRow herb pickup, swings and opens satchel deterministically", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: ["quest accepted", "herb gathered", "rpg melee swung", "bag toggled"],
    commands: [
      "0.1:kit_new",
      "1.2:key_down:KeyE",
      "1.3:key_up:KeyE",
      "1.4:rpg_close_dialogue",
      "1.5:key_down:KeyW",
      "2.55:key_up:KeyW",
      "2.6:key_down:KeyJ",
      "2.7:key_up:KeyJ",
      "2.8:key_down:KeyI",
      "2.9:key_up:KeyI",
      "3.05:expect:state:quest==1",
      "3.05:expect:state:herbs>=1",
      "3.05:expect:state:swings>=1",
      "3.05:expect:state:bagOpen==1",
      "3.15:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
