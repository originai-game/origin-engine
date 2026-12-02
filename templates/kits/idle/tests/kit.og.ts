import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("verifies world-click Forge harvest, floating numbers, bulk purchase, Stat/Modifier upgrades, Overdrive Ability+Status, real Prestige reset + Stardust multiplier, IdleOffline claim, kit_new reset and determinism", async () => {
  const tap = (at: number, key = "Space") => `${at.toFixed(2)}:key_down:${key};${(at + 0.05).toFixed(2)}:key_up:${key}`;
  // 1 direct world-click on the central Forge + 4 Space taps at clickPower=2 -> 10 coins (buy Windmill via Digit1).
  const firstTaps = Array.from({ length: 4 }, (_, i) => tap(1.22 + i * 0.1));
  // 7 more taps -> +14 coins (+ passive ~2) >= 15 (buy Hammer Forge via Digit4 -> clickPower 2 -> 4).
  const hammerTaps = Array.from({ length: 7 }, (_, i) => tap(2.4 + i * 0.1));
  // 9 taps at clickPower=4 -> +36 coins (buy Ore Extractor via Digit2, cost 35 -> productionRate 2 + 7 = 9/s).
  const extractorTaps = Array.from({ length: 9 }, (_, i) => tap(3.3 + i * 0.08));
  // 9 taps at clickPower=4 -> +36 coins + passive >= 40 (buy Turbine Gears via Digit5 -> productionRate 9 * 1.5 = 13.5/s).
  const gearTaps = Array.from({ length: 9 }, (_, i) => tap(4.25 + i * 0.08));
  // 7 KeyE taps during Overdrive (after first StatusTicked at +0.5s) at clickPower=8 (+56 coins) + 27/s passive pushes totalCoins >= 200 -> results!
  const surgeTaps = Array.from({ length: 7 }, (_, i) => tap(5.9 + i * 0.1, "KeyE"));
  // Post-prestige 4 taps at boosted clickPower=3 -> 12 coins >= 10 (buy 1st Windmill to verify Stardust production multiplier).
  const postPrestigeTaps = Array.from({ length: 4 }, (_, i) => tap(8.1 + i * 0.08));

  const run = await runPlaytest({
    runs: 2,
    require: [
      "manual harvest",
      "world harvest",
      "generator bought",
      "generator windmill bought",
      "generator extractor bought",
      "bulk purchase",
      "upgrade bought",
      "upgrade reinforced-hammer bought",
      "upgrade gear-tuning bought",
      "overdrive triggered",
      "overdrive ticked",
      "milestone reached",
      "endless resumed",
      "prestige ascended",
      "offline offered",
      "offline claimed",
    ],
    commands: [
      "0.1:kit_new",
      // Baseline check after shell loading finishes (~0.95s).
      "1.05:expect:state:coins==0",
      "1.05:expect:state:clickPower==2",
      "1.05:expect:state:productionRate==0",
      "1.05:expect:state:overdriveCharges==1",
      "1.05:expect:state:stardust==0",
      "1.05:expect:state:prestigeCount==0",
      // 1. Direct world-click on the central Forge (center of 1280x720 viewport) -> harvest + floating "+2".
      "1.10:touch_move:640,360",
      "1.12:touch_start",
      "1.16:touch_end",
      "1.20:expect:state:worldClicks==1",
      "1.20:expect:state:clicks==1",
      "1.20:expect:state:coins>=2",
      "1.20:expect:state:floatingCount>=1",
      // 1b. Complete first 5 harvests with Space.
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
      // 6. Earn coins & buy Turbine Gears (+50% percent Modifier) with Digit5 -> productionRate becomes 13.5.
      ...gearTaps,
      tap(5.05, "Digit5"),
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
      // 9. Keep playing in Endless mode (does NOT fake prestige yet).
      "6.9:idle_keep_playing",
      "7.05:expect:state:endless==1",
      "7.05:expect:state:prestigeCount==0",
      "7.05:expect:state:prestigeReady==1",
      // 10. Bulk buy ("max") buys multiple Windmills at once (coins >= 100 from surge -> buys >= 2 more windmills).
      "7.10:idle_buy_amount:10",
      "7.15:expect:state:buyAmount==x10",
      "7.20:idle_buy_amount:max",
      "7.25:expect:state:buyAmount==max",
      "7.30:idle_buy_gen:windmill",
      "7.45:expect:state:windmills>=3",
      "7.50:idle_buy_amount:1",
      "7.55:expect:state:buyAmount==x1",
      // 11. Real Prestige reset -> awards permanent Stardust og.Modifier (+25% each -> >= x1.5), resets coins/generators/upgrades.
      "7.60:idle_prestige",
      "7.80:expect:state:prestigeCount==1",
      "7.80:expect:state:stardust>=2",
      "7.80:expect:state:coins==0",
      "7.80:expect:state:runCoins==0",
      "7.80:expect:state:generators==0",
      "7.80:expect:state:visibleSlots==0",
      "7.80:expect:state:upgHammer==0",
      "7.80:expect:state:upgGears==0",
      "7.80:expect:state:productionRate==0",
      "7.80:expect:state:clickPower>=3",
      // 12. Rebuild 1 Windmill after Prestige -> Stardust multiplier boosts its productionRate to >= 3/s.
      ...postPrestigeTaps,
      tap(8.5, "Digit1"),
      "8.65:expect:state:windmills==1",
      "8.65:expect:state:productionRate>=3",
      // 13. Deterministic IdleOffline welcome-back modal offer & claim.
      "8.70:idle_offline_grant:120",
      "8.80:expect:state:offlineOpen==1",
      "8.80:expect:state:offlineCoins>=180",
      "8.85:idle_offline_collect",
      "8.95:expect:state:offlineOpen==0",
      "8.95:expect:state:offlineClaims==1",
      "8.95:expect:state:coins>=180",
      // 14. Deterministic kit_new reset restores clean initial state.
      "9.05:kit_new",
      "10.1:expect:state:coins==0",
      "10.1:expect:state:totalCoins==0",
      "10.1:expect:state:generators==0",
      "10.1:expect:state:visibleSlots==0",
      "10.1:expect:state:productionRate==0",
      "10.1:expect:state:clickPower==2",
      "10.1:expect:state:stardust==0",
      "10.1:expect:state:prestigeCount==0",
      "10.1:expect:state:overdriveCharges==1",
      "10.1:expect:state:milestoneReached==0",
      "10.1:expect:state:endless==0",
      "10.1:expect:state:offlineOpen==0",
      "10.1:expect:state:offlineClaims==0",
      "10.15:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 90_000);
