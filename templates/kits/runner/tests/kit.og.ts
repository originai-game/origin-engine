import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { kitForm } from "../src/kit-config.ts";

test("auto-runs, takes hazard damage, absorbs a hit with shield Status, reaches game-over and resets cleanly", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "coin collected",
      "runner took damage",
      "shield collected",
      "shield absorbed hit",
      "runner defeated",
    ],
    commands: [
      "0.1:kit_new",
      // Shell loading hold is 0.8s, so play begins near t=0.92s.
      // Auto-run straight down the course with no avoidance:
      // coins (5..9m) -> hurdle-0 (14m, -1 HP) -> shield-0 (20m) ->
      // barrier/pit (26m, shield absorbs) -> beam-0 (34..35m, -1 HP) ->
      // hurdle-1/barrier-3 (41.5..42m, -1 HP -> game over).
      "2.3:expect:state:distance>=7",
      "2.3:expect:state:coins>=2",
      "7.8:expect:state:damageTaken>=3",
      "7.8:expect:state:shieldsGained>=1",
      "7.8:expect:state:shieldsBroken>=1",
      "7.8:expect:state:health==0",
      "7.8:expect:state:ended==2",
      // Verify deterministic New Game reset clears all run state cleanly.
      "8.0:kit_new",
      "8.4:expect:state:ended==0",
      "8.4:expect:state:health==3",
      "8.4:expect:state:coins==0",
      "8.4:expect:state:damageTaken==0",
      "8.4:expect:state:shieldsGained==0",
      "8.4:expect:state:boosts==0",
      "8.4:expect:state:distance==0",
      "8.5:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);

test("avoids obstacles, casts sprint boost Ability with cooldown, collects pickups and reaches finish deterministically", async () => {
  const is2d = kitForm === "2d";
  const commands = is2d
    ? [
        "0.1:kit_new",
        // Jump + double-jump over low hurdle-0 (x=14) and grab arc coin.
        "2.7:key_down:Space",
        "2.84:key_up:Space",
        "2.96:key_down:Space",
        "3.12:key_up:Space",
        // Jump across Pit Gap 1 (x=26..29.2).
        "4.48:key_down:Space",
        "4.72:key_up:Space",
        // Slide under overhead beam-0 (x=35).
        "5.25:key_down:KeyC",
        "5.9:key_up:KeyC",
        // Cast Sprint Boost og.Ability and verify cooldown charge spent.
        "6.1:key_down:KeyE",
        "6.2:key_up:KeyE",
        "6.3:expect:state:boosts>=1",
        "6.3:expect:state:boostCharges==0",
        // Jump across Pit Gap 2 (x=48..51.2) while boosting, then slide under beam-1 (x=55.5) and finish!
        "6.55:key_down:Space",
        "6.78:key_up:Space",
        "7.15:key_down:KeyC",
        "7.7:key_up:KeyC",
        "8.05:key_down:Space",
        "8.25:key_up:Space",
        "9.2:expect:state:jumps>=2",
        "9.2:expect:state:slides>=1",
        "9.2:expect:state:coins>=3",
        "9.2:expect:state:ended==1",
        "9.3:quit",
      ]
    : [
        "0.1:kit_new",
        // Jump over low hurdle-0 (z=-14).
        "2.7:key_down:Space",
        "2.88:key_up:Space",
        // Switch left after shield-0 (z=-20) to dodge barriers at z=-26 and collect energy-0.
        "4.15:key_down:KeyA",
        "4.3:key_up:KeyA",
        // Slide under overhead beam-0 (z=-34).
        "5.35:key_down:KeyC",
        "6.05:key_up:KeyC",
        // Switch right twice to reach right lane for barriers at z=-42.
        "6.12:key_down:KeyD",
        "6.24:key_up:KeyD",
        "6.32:key_down:KeyD",
        "6.44:key_up:KeyD",
        // Cast Sprint Boost og.Ability and verify cooldown charge spent.
        "6.65:key_down:KeyE",
        "6.75:key_up:KeyE",
        "6.85:expect:state:boosts>=1",
        "6.85:expect:state:boostCharges==0",
        // Switch back to center lane for final sprint alley & finish gate.
        "7.45:key_down:KeyA",
        "7.6:key_up:KeyA",
        "9.6:expect:state:jumps>=1",
        "9.6:expect:state:laneSwitches>=2",
        "9.6:expect:state:slides>=1",
        "9.6:expect:state:coins>=3",
        "9.6:expect:state:ended==1",
        "9.7:quit",
      ];

  const require = is2d
    ? ["coin collected", "runner jumped", "runner air jumped", "runner slid", "runner boosted", "runner finished"]
    : ["coin collected", "runner jumped", "runner switched lane", "runner slid", "runner boosted", "runner finished"];

  const run = await runPlaytest({
    runs: 2,
    require,
    commands: commands.join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
