import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("shooter runs dual archetypes, supply pickups, cover/south-wall bounds, hitscan/projectile fire, abilities and deterministic reset", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "a target was shot",
      "heavy spawned",
      "supply collected",
      "enemy perceived player",
      "enemy planned nav path",
      "shot stopped on collider",
      "aim changed",
      "weapon switched",
      "dash used",
    ],
    commands: [
      "0.1:kit_new",
      // Advance forward down the center lane (after shell enters playing) to collect the front supply drop.
      "1.0:key_down:KeyW",
      "1.38:key_up:KeyW",
      // Eliminate the first pursuing AI raider in the center lane.
      "1.4:key_down:Space",
      "1.95:key_up:Space",
      // Strafe left in front of cover-0, push into it to verify 2D/3D cover blocking, and fire into cover.
      "2.0:key_down:KeyA",
      "2.65:key_up:KeyA",
      "2.7:key_down:KeyW",
      "3.0:key_up:KeyW",
      "3.03:expect:state:insideCover==0",
      "3.05:key_down:Space",
      "3.3:key_up:Space",
      // Retreat south into the perimeter wall to verify south wall prevents void fall / out-of-bounds.
      "3.35:key_down:KeyS",
      "4.4:key_up:KeyS",
      "4.43:expect:state:playerZ<=8.5",
      "4.43:expect:state:playerY>=-6.8",
      // Aim, swap to single-fire Rail Carbine, fire beam-flash hitscan, dash, and strafe.
      "4.45:key_down:ArrowLeft",
      "4.6:key_up:ArrowLeft",
      "4.65:key_down:KeyQ",
      "4.72:key_up:KeyQ",
      "4.75:key_down:Space",
      "4.82:key_up:Space",
      "4.85:key_down:KeyE",
      "4.92:key_up:KeyE",
      "4.95:key_down:KeyD",
      "5.1:key_up:KeyD",
      "5.15:expect:state:kills>=1",
      "5.15:expect:state:heaviesSpawned>=1",
      "5.15:expect:state:pickups>=1",
      "5.15:expect:state:aiDetections>=1",
      "5.15:expect:state:aiNavPlans>=1",
      "5.15:expect:state:wallHits>=1",
      "5.15:expect:state:dashes>=1",
      "5.15:expect:state:weaponSwaps>=1",
      "5.15:expect:state:aims>=1",
      "5.15:expect:state:shots>=3",
      "5.15:expect:state:insideCover==0",
      // Verify deterministic New Game reset clears run state cleanly.
      "5.2:kit_new",
      "5.6:expect:state:kills==0",
      "5.6:expect:state:pickups==0",
      "5.6:expect:state:shots==0",
      "5.6:expect:state:wallHits==0",
      "5.6:expect:state:ended==0",
      "5.65:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 90_000);
