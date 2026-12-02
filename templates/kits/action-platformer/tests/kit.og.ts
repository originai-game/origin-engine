import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("verifies depth-safe movement, og.Ability dash, 2-hit melee combo + reset, enemy AI, TableRow gems, PathFollower, checkpoint, spike hazard, Toggle+Door gate, pit respawn and determinism", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "platformer jumped",
      "platformer dashed",
      "melee swung",
      "combo hit landed",
      "gem collected",
      "moving platform pathed",
      "sentinel ai patrolled",
      "checkpoint activated",
      "hazard damaged hero",
      "gate opened",
      "checkpoint respawned",
    ],
    commands: [
      "0.1:kit_new",
      // Verify 3D W/S depth alignment never walks hero off narrow ledges (z stays safely bounded).
      "0.8:key_down:KeyW",
      "1.25:key_up:KeyW",
      "1.3:expect:state:z>=-1.0",
      "1.3:expect:state:z<=1.0",
      "1.3:expect:state:pitRespawns==0",
      // Jump on ledge-0 and run right to collect gem-0 (-5.1).
      "1.35:key_down:Space",
      "1.48:key_up:Space",
      "1.55:key_down:KeyD",
      "2.05:key_up:KeyD",
      "2.1:expect:state:jumps>=1",
      "2.1:expect:state:gems>=1",
      // Jump from ledge-0 onto ledge-1 (-1.4) and strike the patrolling sentinel with a 2-hit combo.
      "2.15:key_down:KeyD",
      "2.18:key_down:Space",
      "2.38:key_up:Space",
      "2.72:key_up:KeyD",
      "2.85:key_down:KeyJ",
      "2.93:key_up:KeyJ",
      "3.06:key_down:KeyJ",
      "3.14:key_up:KeyJ",
      "3.35:expect:state:swings>=2",
      "3.35:expect:state:totalHits>=1",
      "3.35:expect:state:sentinelMoved>=1",
      "3.35:expect:state:moverDist>=0.5",
      // Wait for combo idle window (~2.0s) and verify combo counter resets cleanly to 0 while totalHits stays recorded.
      "5.45:expect:state:comboHits==0",
      "5.45:expect:state:totalHits>=1",
      // Use og.Ability dash + jump across moving-platform onto ledge-2 (checkpoint at 6.95).
      "5.5:key_down:KeyD",
      "5.55:key_down:Space",
      "5.75:key_up:Space",
      "5.82:key_down:ShiftLeft",
      "5.9:key_up:ShiftLeft",
      "6.2:expect:state:dashes>=1",
      "6.2:expect:state:dashCharges==0",
      "6.45:key_down:Space",
      "6.68:key_up:Space",
      "7.25:key_up:KeyD",
      // Wait for dash charge recharge and verify checkpoint activation on ledge-2.
      "7.3:expect:state:dashCharges==1",
      "7.3:expect:state:checkpointLit==1",
      // Walk into spikes-0 (8.0) -> hazard damage + knockback, then step onto plate (9.2) to open gate via Toggle+Door.
      "7.35:key_down:KeyD",
      "8.15:key_up:KeyD",
      "8.25:expect:state:hazardHits>=1",
      "8.25:expect:state:gateOpen==1",
      // Walk right through the raised gate into the pit gap past ledge-2 -> verify pit respawn returns cleanly to lit checkpoint with cleared velocity.
      "8.3:key_down:KeyD",
      "8.7:key_up:KeyD",
      "10.2:expect:state:pitRespawns>=1",
      "10.2:expect:state:x>=6.2",
      "10.2:expect:state:x<=7.7",
      "10.2:expect:state:y>=-0.5",
      "10.2:expect:state:ended==0",
      "10.3:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 90_000);
