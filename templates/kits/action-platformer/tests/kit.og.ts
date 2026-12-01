import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("jumps, swings a 2-hit melee combo, collects a gem and runs PathFollower + AiAgent deterministically", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "platformer jumped",
      "melee swung",
      "gem collected",
      "moving platform pathed",
      "sentinel ai patrolled",
    ],
    commands: [
      "0.1:kit_new",
      "1.2:key_down:Space",
      "1.3:key_up:Space",
      "1.65:key_down:KeyJ",
      "1.72:key_up:KeyJ",
      "1.85:key_down:KeyJ",
      "1.92:key_up:KeyJ",
      "2.1:key_down:KeyD",
      "2.62:key_up:KeyD",
      "2.64:key_down:Space",
      "2.75:key_up:Space",
      "3.05:expect:state:jumps>=2",
      "3.05:expect:state:swings>=2",
      "3.05:expect:state:gems>=1",
      "3.05:expect:state:moverDist>=1",
      "3.05:expect:state:sentinelMoved>=1",
      "3.05:expect:state:ended==0",
      "3.15:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
