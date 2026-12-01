import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("drives two full laps with turbo boost ability, boost pads, PathFollower rivals, checkpoints, finish and deterministic reset", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "kart accelerated",
      "kart steered",
      "turbo boost used",
      "boost recharged",
      "boost pad triggered",
      "rival pathed",
      "checkpoint passed",
      "lap completed",
      "race finished",
    ],
    commands: [
      "0.1:kit_new",
      // Accelerate off the start grid, fire turbo boost ability (ShiftLeft), and sweep clockwise around 2 full laps.
      "1.0:key_down:KeyW",
      "1.3:key_down:ShiftLeft",
      "1.4:key_up:ShiftLeft",
      "2.1:key_down:KeyD",
      "3.7:key_up:KeyD",
      "5.2:key_down:KeyD",
      "6.8:key_up:KeyD",
      "7.8:key_down:ShiftLeft",
      "7.9:key_up:ShiftLeft",
      "8.3:key_down:KeyD",
      "9.9:key_up:KeyD",
      "11.3:key_down:KeyD",
      "12.9:key_up:KeyD",
      "14.5:key_down:ShiftLeft",
      "14.6:key_up:ShiftLeft",
      "15.0:key_down:KeyD",
      "16.6:key_up:KeyD",
      "18.5:key_down:KeyD",
      "20.1:key_up:KeyD",
      "21.5:key_up:KeyW",
      "21.6:expect:state:accelerated==1",
      "21.6:expect:state:steered==1",
      "21.6:expect:state:boosts>=2",
      "21.6:expect:state:boostRecharges>=1",
      "21.6:expect:state:padHits>=1",
      "21.6:expect:state:rivalMoved==1",
      "21.6:expect:state:rival1Total>=50",
      "21.6:expect:state:lap==2",
      "21.6:expect:state:checkpoints==8",
      "21.6:expect:state:ended==1",
      "21.6:expect:state:finishRank>=1",
      "21.6:expect:state:finishRank<=3",
      // Verify deterministic New Game reset clears race state cleanly.
      "21.8:kit_new",
      "22.9:expect:state:lap==1",
      "22.9:expect:state:checkpoints==0",
      "22.9:expect:state:boosts==0",
      "22.9:expect:state:padHits==0",
      "22.9:expect:state:ended==0",
      "23.0:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 60_000);
