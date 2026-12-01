import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("verifies harvest, generator activation, passive tick income, Stat/Modifier upgrades, Overdrive Ability+Status burst, milestone results, endless resume, kit_new reset and determinism", async () => {
  const tap = (at: number, key = "Space") => `${at.toFixed(2)}:key_down:${key};${(at + 0.05).toFixed(2)}:key_up:${key}`;
  // 5 Space taps at clickPower=2 -> 10 coins (buy Windmill via Digit1).
  const firstTaps = Array.from({ length: 5 }, (_, i) => tap(1.1 + i * 0.1));
  // 7 more taps -> +14 coins (+ passive ~2) >= 15 (buy Hammer Forge via Digit4 -> clickPower 2 -> 4).
  const hammerTaps = Array.from({ length: 7 }, (_, i) => tap(2.4 + i * 0.1));
  // 9 taps at clickPower=4 -> +36 coins (buy Ore Extractor via Digit2, cost 35 -> productionRate 2 + 7 = 9/s).
  const extractorTaps = Array.from({ length: 9 }, (_, i) => tap(3.3 + i * 0.08));
  // 9 taps at clickPower=4 -> +36 coins + passive >= 40 (buy Turbine Gears via idle_buy_upg -> productionRate 9 * 1.5 = 13.5/s).
  const gearTaps = Array.from({ length: 9 }, (_, i) => tap(4.25 + i * 0.08));
  // 7 KeyE taps during Overdrive (after first StatusTicked at +0.5s) at clickPower=8 (+56 coins) + 27/s passive pushes totalCoins >= 200 -> results!
  const surgeTaps = Array.from({ length: 7 }, (_, i) => tap(5.9 + i * 0.1, "KeyE"));

  const run = await runPlaytest({
    runs: 2,
    require: [
      "manual harvest",
      "generator bought",
      "generator windmill bought",
      "generator extractor bought",
      "upgrade bought",
      "upgrade reinforced-hammer bought",
      "upgrade gear-tuning bought",
      "overdrive triggered",
      "overdrive ticked",
      "milestone reached",
      "endless resumed",
    ],
    commands: [
      "0.1:kit_new",
      // Baseline check after shell loading finishes (~0.95s).
      "1.05:expect:state:coins==0",
      "1.05:expect:state:clickPower==2",
      "1.05:expect:state:productionRate==0",
      "1.05:expect:state:overdriveCharges==1",
      // 1. Manual harvest with Space (5 taps * 2 = 10 coins).
      ...firstTaps,
      "1.65:expect:state:clicks==5",
      "1.65:expect:state:coins>=10",
      // 2. Buy Windmill with keyboard shortcut Digit1 -> visible diorama slot activated + Stat productionRate==2.
      tap(1.7, "Digit1"),
      "1.85:expect:state:windmills==1",
      "1.85:expect:state:generators==1",
      "1.85:expect:state:visibleSlots==1",
      "1.85:expect:state:productionRate==2",
      // 3. Verify passive tick income over 0.5s with zero input (+1 coin).
      "2.35:expect:state:coins>=1",
      // 4. Earn coins & buy Hammer Forge upgrade with Digit4 -> clickPower Stat+Modifier becomes 4.
      ...hammerTaps,
      tap(3.15, "Digit4"),
      "3.25:expect:state:upgHammer==1",
      "3.25:expect:state:clickPower==4",
      // 5. Earn coins & buy Ore Extractor with Digit2 -> productionRate becomes 9, visibleSlots==2.
      ...extractorTaps,
      tap(4.1, "Digit2"),
      "4.2:expect:state:extractors==1",
      "4.2:expect:state:generators==2",
      "4.2:expect:state:visibleSlots==2",
      "4.2:expect:state:productionRate==9",
      // 6. Earn coins & buy Turbine Gears (+50% percent Modifier) -> productionRate becomes 13.5.
      ...gearTaps,
      "5.05:idle_buy_upg:gear-tuning",
      "5.2:expect:state:upgGears==1",
      "5.2:expect:state:productionRate==13.5",
      // 7. Trigger Overdrive og.Ability with KeyQ -> x2 Status multiplier (productionRate==27, clickPower==8).
      tap(5.25, "KeyQ"),
      "5.4:expect:state:overdrives==1",
      "5.4:expect:state:overdriveActive==1",
      "5.4:expect:state:overdriveCharges==0",
      "5.4:expect:state:productionRate==27",
      "5.4:expect:state:clickPower==8",
      // 8. Verify periodic StatusTicked during Overdrive, then harvest across Milestone (>=200 totalCoins) -> results.
      "5.85:expect:state:overdriveTicks>=1",
      ...surgeTaps,
      "6.8:expect:state:milestoneReached==1",
      "6.8:expect:state:totalCoins>=200",
      // 9. Keep playing in Endless Forge mode (adds +50% prestige Modifier).
      "6.9:idle_keep_playing",
      "7.1:expect:state:endless==1",
      "7.1:expect:state:prestigeTier==1",
      // 10. Deterministic kit_new reset restores clean initial state.
      "7.2:kit_new",
      "8.25:expect:state:coins==0",
      "8.25:expect:state:totalCoins==0",
      "8.25:expect:state:generators==0",
      "8.25:expect:state:visibleSlots==0",
      "8.25:expect:state:productionRate==0",
      "8.25:expect:state:clickPower==2",
      "8.25:expect:state:overdriveCharges==1",
      "8.25:expect:state:milestoneReached==0",
      "8.25:expect:state:endless==0",
      "8.3:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
