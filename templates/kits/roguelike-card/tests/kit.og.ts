import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

// Each enemy-turn beat is 26 ticks (~0.433s); dual-enemy encounters need two beats (~0.867s).
function playTurn(
  commands: string[],
  startSec: number,
  endWait = 0.48,
): number {
  let t = startSec;
  for (let slot = 6; slot >= 0; slot--) {
    commands.push(`${t.toFixed(2)}:card_play:${slot}`);
    t += 0.02;
  }
  // Second brief pass in case 0-cost Ember Focus drew & added energy.
  for (let slot = 2; slot >= 0; slot--) {
    commands.push(`${t.toFixed(2)}:card_play:${slot}`);
    t += 0.02;
  }
  commands.push(`${t.toFixed(2)}:card_end_turn`);
  t += endWait;
  return t;
}

test("verifies turn-only Poison, Power exhaust, AoE multi-enemy combat, campfire relic og.Modifier, card draft, keyboard/focus selection, kit_new reset and determinism", async () => {
  const cmds: string[] = [
    "0.10:kit_new",
    // Initial deterministic state after shell intro settles.
    "1.15:expect:state:encounter==1",
    "1.15:expect:state:turn==1",
    "1.15:expect:state:phase==0",
    "1.15:expect:state:heroHp==40",
    "1.15:expect:state:enemyHp==24",
    "1.15:expect:state:energy==3",
    "1.15:expect:state:maxEnergy==3",
    "1.15:expect:state:handCount==5",
    "1.15:expect:state:drawCount==5",
    "1.15:expect:state:exhaustCount==0",
    "1.15:expect:state:deckCount==10",
  ];

  // Turn 1: focus & confirm with ArrowRight + Enter, then Digit1-Digit7 hotkeys.
  let t = 1.22;
  cmds.push(`${t.toFixed(2)}:key_down:ArrowRight`);
  t += 0.03;
  cmds.push(`${t.toFixed(2)}:key_up:ArrowRight`);
  t += 0.03;
  cmds.push(`${t.toFixed(2)}:expect:state:selectedSlot==0`);
  cmds.push(`${t.toFixed(2)}:key_down:Enter`);
  t += 0.03;
  cmds.push(`${t.toFixed(2)}:key_up:Enter`);
  t += 0.04;
  for (let i = 1; i <= 7; i++) {
    cmds.push(`${t.toFixed(2)}:key_down:Digit${i}`);
    t += 0.03;
    cmds.push(`${t.toFixed(2)}:key_up:Digit${i}`);
    t += 0.03;
  }

  // Sit IDLE for 0.90s (54 ticks > old 45-tick real-time poison timer): Poison MUST NOT tick while idle!
  t += 0.90;
  cmds.push(`${t.toFixed(2)}:expect:state:turn==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:statusTicks==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:cardsPlayed>=2`);

  // End Turn 1 via KeyE and wait past the 0.433s enemy-turn beat.
  cmds.push(`${t.toFixed(2)}:key_down:KeyE`);
  t += 0.03;
  cmds.push(`${t.toFixed(2)}:key_up:KeyE`);
  t += 0.50;
  cmds.push(`${t.toFixed(2)}:expect:state:turn>=2`);

  // Play Turns 2-4 to clear Encounter 1 (Iron Sentinel, 24 HP), exhausting Battle Fury and ticking Poison at turn boundary.
  for (let turn = 0; turn < 3; turn++) {
    t = playTurn(cmds, t + 0.03, 0.50);
  }
  // Wait past the 0.433s victory beat pause.
  t += 0.50;
  cmds.push(`${t.toFixed(2)}:expect:state:phase==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardOfferCount==3`);
  cmds.push(`${t.toFixed(2)}:expect:state:exhaustedTotal>=1`);

  // Draft reward card #1 via keyboard Digit1 -> opens Campfire Rest / Relic Forge (phase 3).
  t += 0.06;
  cmds.push(`${t.toFixed(2)}:key_down:Digit1`);
  t += 0.03;
  cmds.push(`${t.toFixed(2)}:key_up:Digit1`);
  t += 0.08;
  cmds.push(`${t.toFixed(2)}:expect:state:phase==3`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardsDrafted==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:deckCount==11`);

  // Forge Sunstone Lantern (+1 Max Energy via og.Stat/og.Modifier) via Digit2 -> enters Multi-Enemy Encounter 2!
  t += 0.06;
  cmds.push(`${t.toFixed(2)}:key_down:Digit2`);
  t += 0.03;
  cmds.push(`${t.toFixed(2)}:key_up:Digit2`);
  t += 0.08;
  cmds.push(`${t.toFixed(2)}:expect:state:encounter==2`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:campfiresDone==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:relicKind==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:maxEnergy==4`);
  cmds.push(`${t.toFixed(2)}:expect:state:energy==4`);
  cmds.push(`${t.toFixed(2)}:expect:state:enemyCount==2`);
  cmds.push(`${t.toFixed(2)}:expect:state:enemiesAlive==2`);
  cmds.push(`${t.toFixed(2)}:expect:state:enemy0Hp==18`);
  cmds.push(`${t.toFixed(2)}:expect:state:enemy1Hp==16`);

  // Switch enemy target via Tab key -> targets enemy slot 1 (Hex Alchemist).
  cmds.push(`${t.toFixed(2)}:key_down:Tab`);
  t += 0.03;
  cmds.push(`${t.toFixed(2)}:key_up:Tab`);
  t += 0.05;
  cmds.push(`${t.toFixed(2)}:expect:state:targetEnemy==1`);

  // Clear Encounter 2 (Marauder + Hex Alchemist) across 5 turns (0.94s endWait for 2-enemy sequential beats).
  for (let turn = 0; turn < 5; turn++) {
    t = playTurn(cmds, t + 0.03, 0.94);
  }
  t += 0.50;
  cmds.push(`${t.toFixed(2)}:expect:state:phase==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardOfferCount==3`);
  cmds.push(`${t.toFixed(2)}:expect:state:aoePlays>=1`);

  // Draft reward card #2 via card_pick:0 -> enters Encounter 3 (Obsidian Warden Boss, 38 HP).
  t += 0.06;
  cmds.push(`${t.toFixed(2)}:card_pick:0`);
  t += 0.08;
  cmds.push(`${t.toFixed(2)}:expect:state:encounter==3`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardsDrafted==2`);
  cmds.push(`${t.toFixed(2)}:expect:state:deckCount==12`);
  cmds.push(`${t.toFixed(2)}:expect:state:maxEnergy==4`);
  cmds.push(`${t.toFixed(2)}:expect:state:enemyHp==38`);

  // Clear Encounter 3 (Boss) across 6 turns -> Run Victory after defeat beat.
  for (let turn = 0; turn < 6; turn++) {
    t = playTurn(cmds, t + 0.03, 0.50);
  }
  t += 0.50;
  cmds.push(`${t.toFixed(2)}:expect:state:statusTicks>=1`);
  cmds.push(`${t.toFixed(2)}:expect:state:ended==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==2`);

  // Deterministic kit_new reset restores clean initial Encounter 1 snapshot (including og.Stats/Modifiers).
  t += 0.08;
  cmds.push(`${t.toFixed(2)}:kit_new`);
  t += 1.05;
  cmds.push(`${t.toFixed(2)}:expect:state:encounter==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:turn==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:heroHp==40`);
  cmds.push(`${t.toFixed(2)}:expect:state:enemyHp==24`);
  cmds.push(`${t.toFixed(2)}:expect:state:energy==3`);
  cmds.push(`${t.toFixed(2)}:expect:state:maxEnergy==3`);
  cmds.push(`${t.toFixed(2)}:expect:state:relicKind==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:handCount==5`);
  cmds.push(`${t.toFixed(2)}:expect:state:drawCount==5`);
  cmds.push(`${t.toFixed(2)}:expect:state:exhaustCount==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:deckCount==10`);
  cmds.push(`${t.toFixed(2)}:expect:state:cardsPlayed==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardsDrafted==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:statusTicks==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:ended==0`);
  t += 0.08;
  cmds.push(`${t.toFixed(2)}:quit`);

  const run = await runPlaytest({
    runs: 2,
    require: [
      "card played",
      "attack card played",
      "aoe card played",
      "block card played",
      "power card exhausted",
      "energy card played",
      "draw card played",
      "status ticked",
      "turn ended",
      "deck reshuffled",
      "encounter cleared",
      "reward draft opened",
      "reward card drafted",
      "campfire opened",
      "relic forged",
      "run victory",
    ],
    commands: cmds.join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 120_000);

test("verifies game-over routing when hero HP reaches 0 and clean kit_new recovery", async () => {
  const cmds: string[] = [
    "0.10:kit_new",
    "1.15:expect:state:heroHp==40",
    "1.15:expect:state:ended==0",
  ];
  // Pass 9 turns against Iron Sentinel (6, defend, 9 -> 45 damage across 9 turns), waiting for 0.433s enemy beats.
  let t = 1.25;
  for (let i = 0; i < 9; i++) {
    cmds.push(`${t.toFixed(2)}:card_end_turn`);
    t += 0.50;
  }
  t += 0.50;
  cmds.push(`${t.toFixed(2)}:expect:state:heroHp==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:ended==2`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==2`);
  t += 0.08;
  cmds.push(`${t.toFixed(2)}:kit_new`);
  t += 1.05;
  cmds.push(`${t.toFixed(2)}:expect:state:heroHp==40`);
  cmds.push(`${t.toFixed(2)}:expect:state:ended==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==0`);
  t += 0.08;
  cmds.push(`${t.toFixed(2)}:quit`);

  const run = await runPlaytest({
    runs: 2,
    require: ["turn ended", "run defeat"],
    commands: cmds.join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 90_000);
