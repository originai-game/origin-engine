import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("shooter runs AI perception/nav pursuit, wall-stopping projectiles, abilities and deterministic reset", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "a target was shot",
      "enemy perceived player",
      "enemy planned nav path",
      "shot stopped on collider",
      "aim changed",
      "weapon switched",
      "dash used",
    ],
    commands: [
      "0.1:kit_new",
      // Eliminate the first pursuing AI raider in the center lane.
      "1.2:key_down:Space",
      "2.0:key_up:Space",
      // Strafe left in front of cover-0 and fire pulse rounds into the cover collider.
      "2.1:key_down:KeyA",
      "2.75:key_up:KeyA",
      "2.8:key_down:Space",
      "3.2:key_up:Space",
      // Aim, swap weapon, dash and strafe back.
      "3.3:key_down:ArrowLeft",
      "3.55:key_up:ArrowLeft",
      "3.6:key_down:KeyQ",
      "3.7:key_up:KeyQ",
      "3.75:key_down:KeyE",
      "3.85:key_up:KeyE",
      "3.9:key_down:KeyD",
      "4.15:key_up:KeyD",
      "4.25:expect:state:kills>=1",
      "4.25:expect:state:aiDetections>=1",
      "4.25:expect:state:aiNavPlans>=1",
      "4.25:expect:state:wallHits>=1",
      "4.25:expect:state:dashes>=1",
      "4.25:expect:state:weaponSwaps>=1",
      "4.25:expect:state:aims>=1",
      "4.25:expect:state:shots>=3",
      // Verify deterministic New Game reset clears run state cleanly.
      "4.35:kit_new",
      "5.45:expect:state:kills==0",
      "5.45:expect:state:shots==0",
      "5.45:expect:state:wallHits==0",
      "5.45:expect:state:ended==0",
      "5.55:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
