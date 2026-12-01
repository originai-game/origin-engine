import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("open-world verifies zone discovery, Interactor/Toggle beacons, TableRow relic pickups, guardian AI, abilities, victory and deterministic reset", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "zone discovered",
      "beacon lit",
      "relic gathered",
      "guardian patrolled",
      "guardian perceived player",
      "dash used",
      "pulse cast",
      "open world victory",
    ],
    commands: [
      "0.1:kit_new",
      // Outpost spawn zone discovered, TableRow auto-loaded with zero missing rows, guardians patrolling.
      "1.0:expect:state:zonesDiscovered==1",
      "1.0:expect:state:beaconsLit==0",
      "1.0:expect:state:relics==0",
      "1.0:expect:state:missingRows==0",
      "1.0:expect:state:aiNavPlans>=1",
      // Leg 1: Walk north to crossroads, gathering Amber Sunshard (relic-0).
      "1.05:key_down:KeyW",
      "2.05:key_up:KeyW",
      "2.08:expect:state:relics>=1",
      // Leg 2: Walk west into Sunlit Grove, gathering Grove Moss Sigil (relic-1), then ignite Grove Shrine.
      "2.1:key_down:KeyA",
      "3.5:key_up:KeyA",
      "3.55:key_down:KeyE",
      "3.65:key_up:KeyE",
      "3.68:expect:state:zonesDiscovered>=2",
      "3.68:expect:state:beaconsLit==1",
      "3.68:expect:state:togglesOn==1",
      "3.68:expect:state:relics>=2",
      // Leg 3: Return east to crossroads.
      "3.7:key_down:KeyD",
      "5.1:key_up:KeyD",
      // Leg 4: Walk north into Ancient Ruins, encounter patrolling guardian, cast Resonant Pulse + Wind Dash, ignite Ruins Shrine.
      "5.15:key_down:KeyW",
      "6.4:key_up:KeyW",
      "6.45:key_down:KeyJ",
      "6.55:key_up:KeyJ",
      "6.6:key_down:KeyQ",
      "6.7:key_up:KeyQ",
      "6.75:key_down:KeyE",
      "6.85:key_up:KeyE",
      "6.9:expect:state:zonesDiscovered>=3",
      "6.9:expect:state:beaconsLit==2",
      "6.9:expect:state:pulses>=1",
      "6.9:expect:state:dashes>=1",
      // Leg 5: Return south to crossroads after dash expires.
      "7.0:key_down:KeyS",
      "8.25:key_up:KeyS",
      // Leg 6: Walk east into Watchtower Ridge, gathering Watchtower Astrolabe (relic-2), then ignite Watchtower Beacon for victory.
      "8.3:key_down:KeyD",
      "9.7:key_up:KeyD",
      "9.75:key_down:KeyE",
      "9.85:key_up:KeyE",
      "9.95:expect:state:zonesDiscovered==4",
      "9.95:expect:state:beaconsLit==3",
      "9.95:expect:state:togglesOn==3",
      "9.95:expect:state:relics==3",
      "9.95:expect:state:containerItems==3",
      "9.95:expect:state:relicPoints==500",
      "9.95:expect:state:missingRows==0",
      "9.95:expect:state:aiDetections>=1",
      "9.95:expect:state:aiNavPlans>=1",
      "9.95:expect:state:ended==1",
      // Deterministic New Game reset restores initial snapshot cleanly.
      "10.05:kit_new",
      "11.1:expect:state:beaconsLit==0",
      "11.1:expect:state:togglesOn==0",
      "11.1:expect:state:relics==0",
      "11.1:expect:state:containerItems==0",
      "11.1:expect:state:dashes==0",
      "11.1:expect:state:pulses==0",
      "11.1:expect:state:ended==0",
      "11.15:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
