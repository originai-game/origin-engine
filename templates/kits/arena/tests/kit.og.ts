import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("arena verifies AI wave combat, melee combo, Dash/Shockwave abilities, pickups/Status, victory and deterministic reset", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "arena rival perceived",
      "arena rival telegraphed",
      "arena pickup collected",
      "arena status ticked",
      "arena melee swung",
      "arena dash used",
      "arena shockwave used",
      "arena foe defeated",
      "arena wave cleared",
      "arena cleared",
    ],
    commands: [
      "0.1:kit_new",
      // Baseline state: Wave 1 active, base attack = 2, Dash 2 charges, Shockwave 1 charge.
      "1.0:expect:state:wave==1",
      "1.0:expect:state:attack==2",
      "1.0:expect:state:dashCharges==2",
      "1.0:expect:state:shockwaveCharges==1",
      // Advance North into mid-arena Fury pickup (grants +2 attack via Status/Modifier -> attack == 4).
      "1.05:key_down:KeyW",
      "1.5:key_up:KeyW",
      // Perform 2-hit melee slash combo and unleash radial Shockwave on closing Wave 1 rivals.
      "1.95:key_down:KeyJ",
      "2.05:key_up:KeyJ",
      "2.15:key_down:KeyJ",
      "2.25:key_up:KeyJ",
      "2.35:key_down:KeyQ",
      "2.45:key_up:KeyQ",
      "2.55:expect:state:pickups>=1",
      "2.55:expect:state:attack==4",
      "2.55:expect:state:swings>=2",
      "2.55:expect:state:shockwaves>=1",
      "2.55:expect:state:shockwaveCharges==0",
      "2.55:expect:state:kills>=2",
      "2.55:expect:state:wavesCleared>=1",
      "2.55:expect:state:aiDetections>=1",
      // Dash North toward incoming Wave 2 and verify Dash charge consumption + StatusTicked.
      "2.6:key_down:KeyE",
      "2.7:key_up:KeyE",
      "2.8:expect:state:dashes>=1",
      "2.8:expect:state:dashCharges==1",
      "2.8:expect:state:statusTicks>=1",
      // Clear Wave 2 with melee slashes as they close in.
      "3.95:key_down:KeyJ",
      "4.05:key_up:KeyJ",
      "4.2:key_down:KeyJ",
      "4.3:key_up:KeyJ",
      "4.75:key_down:KeyJ",
      "4.85:key_up:KeyJ",
      "5.05:key_down:KeyJ",
      "5.15:key_up:KeyJ",
      // Clear Wave 3 with recharged Shockwave + melee follow-up for Colosseum victory.
      "6.55:key_down:KeyQ",
      "6.65:key_up:KeyQ",
      "6.85:key_down:KeyJ",
      "6.95:key_up:KeyJ",
      "7.15:key_down:KeyJ",
      "7.25:key_up:KeyJ",
      "7.45:expect:state:telegraphs>=1",
      "7.45:expect:state:kills==6",
      "7.45:expect:state:wavesCleared==3",
      "7.45:expect:state:ended==1",
      // Deterministic New Game reset restores clean initial state.
      "7.55:kit_new",
      "8.55:expect:state:wave==1",
      "8.55:expect:state:wavesCleared==0",
      "8.55:expect:state:kills==0",
      "8.55:expect:state:dashes==0",
      "8.55:expect:state:shockwaves==0",
      "8.55:expect:state:pickups==0",
      "8.55:expect:state:attack==2",
      "8.55:expect:state:dashCharges==2",
      "8.55:expect:state:shockwaveCharges==1",
      "8.55:expect:state:ended==0",
      "8.65:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 40_000);
