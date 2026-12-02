import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { kitForm } from "../src/kit-config.ts";

test("auto-runs, streams chunks, absorbs hit with shield, activates magnet, reaches game-over and resets cleanly", async () => {
  const is2d = kitForm === "2d";
  const cameraExpect = is2d
    ? "1.1:expect:state:platformer2d==1"
    : "1.1:expect:state:hasOrbitCamera==0;1.1:expect:state:hasFollowCamera==1";

  const run = await runPlaytest({
    runs: 2,
    require: [
      "coin collected",
      "runner took damage",
      "shield collected",
      "shield absorbed hit",
      "magnet collected",
      "magnet pulled coin",
      "runner chunk streamed",
      "runner defeated",
    ],
    commands: [
      "0.1:kit_new",
      cameraExpect,
      // Shell loading hold is 0.8s, so play begins near t=0.92s.
      // Auto-run straight with no avoidance:
      // Chunk 0: coins (5..9m) -> hurdle (13.5m, -1 HP) -> shield (18.5m)
      // Chunk 1: magnet (22.8m in 2D / 30m in 3D) + barrier/pit (24.5..26m, shield absorbs) -> beam (35m, -1 HP)
      // Chunk 2: streamed procedural hazard (44.5..55m, -1 HP -> game over).
      "2.2:expect:state:distance>=7",
      "2.2:expect:state:coins>=2",
      "9.4:expect:state:damageTaken>=3",
      "9.4:expect:state:shieldsGained>=1",
      "9.4:expect:state:shieldsBroken>=1",
      "9.4:expect:state:magnetsGained>=1",
      "9.4:expect:state:magnetPulls>=1",
      "9.4:expect:state:chunksSpawned>=4",
      "9.4:expect:state:health==0",
      "9.4:expect:state:ended==2",
      // Verify deterministic New Game reset clears all run state cleanly.
      "9.6:kit_new",
      "10.0:expect:state:ended==0",
      "10.0:expect:state:health==3",
      "10.0:expect:state:coins==0",
      "10.0:expect:state:damageTaken==0",
      "10.0:expect:state:shieldsGained==0",
      "10.0:expect:state:magnetsGained==0",
      "10.0:expect:state:nearMisses==0",
      "10.0:expect:state:boosts==0",
      "10.0:expect:state:distance==0",
      "10.1:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 90_000);

test("switches lanes with Arrow keys, jumps/slides for near-miss, casts boost Ability, recycles chunks and reaches finish deterministically", async () => {
  const is2d = kitForm === "2d";
  const commands = is2d
    ? [
        "0.1:kit_new",
        // Jump + double-jump over low hurdle-0 (x=13.5) -> near-miss + arc coin!
        "2.55:key_down:Space",
        "2.72:key_up:Space",
        "2.82:key_down:Space",
        "2.98:key_up:Space",
        // Jump across Pit Gap 1 (x=26..29.2) after grabbing magnet (x=22.8).
        "4.28:key_down:Space",
        "4.55:key_up:Space",
        // Slide under overhead beam-0 (x=35.5) -> near-miss!
        "5.25:key_down:KeyC",
        "5.85:key_up:KeyC",
        // Cast Sprint Boost og.Ability and verify cooldown charge spent.
        "6.0:key_down:KeyE",
        "6.12:key_up:KeyE",
        "6.22:expect:state:boosts>=1",
        "6.22:expect:state:boostCharges==0",
        // Keep jumping/boosting across escalating recycled chunks to 100m finish.
        "7.75:key_down:Space",
        "8.0:key_up:Space",
        "9.1:key_down:KeyE",
        "9.22:key_up:KeyE",
        "10.8:expect:state:jumps>=2",
        "10.8:expect:state:slides>=1",
        "10.8:expect:state:nearMisses>=1",
        "10.8:expect:state:magnetsGained>=1",
        "10.8:expect:state:chunksRecycled>=2",
        "10.8:expect:state:coins>=4",
        "10.8:expect:state:ended==1",
        "10.9:quit",
      ]
    : [
        "0.1:kit_new",
        // Jump over low hurdle-0 (z=-13.5) -> near-miss + arc coin!
        "2.55:key_down:Space",
        "2.75:key_up:Space",
        // Switch left with ArrowLeft after shield (z=-18.5) to dodge barriers at z=-24.5 and grab energy + magnet!
        "3.75:key_down:ArrowLeft",
        "3.9:key_up:ArrowLeft",
        // Slide under overhead beam-0 (z=-35) -> near-miss!
        "5.25:key_down:KeyC",
        "5.95:key_up:KeyC",
        // Switch right with ArrowRight back to center lane.
        "6.05:key_down:ArrowRight",
        "6.18:key_up:ArrowRight",
        // Cast Sprint Boost og.Ability and verify cooldown charge spent.
        "6.25:key_down:KeyE",
        "6.38:key_up:KeyE",
        "6.48:expect:state:boosts>=1",
        "6.48:expect:state:boostCharges==0",
        // Weave and boost through procedural chunks 2..4 to reach 100m finish gate.
        "7.5:key_down:ArrowRight",
        "7.65:key_up:ArrowRight",
        "8.6:key_down:Space",
        "8.8:key_up:Space",
        "9.6:key_down:KeyE",
        "9.75:key_up:KeyE",
        "10.5:key_down:ArrowLeft",
        "10.65:key_up:ArrowLeft",
        "12.0:expect:state:jumps>=1",
        "12.0:expect:state:laneSwitches>=2",
        "12.0:expect:state:slides>=1",
        "12.0:expect:state:nearMisses>=1",
        "12.0:expect:state:magnetsGained>=1",
        "12.0:expect:state:chunksRecycled>=2",
        "12.0:expect:state:coins>=4",
        "12.0:expect:state:ended==1",
        "12.1:quit",
      ];

  const require = is2d
    ? [
        "coin collected",
        "runner jumped",
        "runner air jumped",
        "runner slid",
        "runner near miss",
        "magnet collected",
        "magnet pulled coin",
        "runner boosted",
        "runner chunk streamed",
        "runner chunk recycled",
        "runner finished",
      ]
    : [
        "coin collected",
        "runner jumped",
        "runner switched lane",
        "runner slid",
        "runner near miss",
        "magnet collected",
        "magnet pulled coin",
        "runner boosted",
        "runner chunk streamed",
        "runner chunk recycled",
        "runner finished",
      ];

  const run = await runPlaytest({
    runs: 2,
    require,
    commands: commands.join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 90_000);
