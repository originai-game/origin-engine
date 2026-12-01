import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

function playTurn(commands: string[], startSec: number, useKeys = false): number {
  let t = startSec;
  if (useKeys) {
    for (let i = 1; i <= 5; i++) {
      commands.push(`${t.toFixed(2)}:key_down:Digit${i}`);
      t += 0.05;
      commands.push(`${t.toFixed(2)}:key_up:Digit${i}`);
      t += 0.05;
    }
    // Second pass in case a 0-cost draw/energy card shifted new cards into slots 1-3.
    for (let i = 1; i <= 3; i++) {
      commands.push(`${t.toFixed(2)}:key_down:Digit${i}`);
      t += 0.05;
      commands.push(`${t.toFixed(2)}:key_up:Digit${i}`);
      t += 0.05;
    }
    commands.push(`${t.toFixed(2)}:key_down:KeyE`);
    t += 0.05;
    commands.push(`${t.toFixed(2)}:key_up:KeyE`);
    t += 0.1;
    return t;
  }

  for (let pass = 0; pass < 2; pass++) {
    for (let slot = 4; slot >= 0; slot--) {
      commands.push(`${t.toFixed(2)}:card_play:${slot}`);
      t += 0.04;
    }
  }
  // Allow periodic og.Status (Poison, periodTicks = 45 = 0.75s) to tick before ending turn.
  t += 0.35;
  commands.push(`${t.toFixed(2)}:card_end_turn`);
  t += 0.1;
  return t;
}

test("verifies deterministic shuffle, card plays, Status/StatusTicked, turn cycle, reward draft, multi-encounter victory and kit_new reset", async () => {
  const cmds: string[] = [
    "0.10:kit_new",
    // Initial deterministic state after shell intro settles.
    "1.15:expect:state:encounter==1",
    "1.15:expect:state:turn==1",
    "1.15:expect:state:phase==0",
    "1.15:expect:state:heroHp==40",
    "1.15:expect:state:enemyHp==24",
    "1.15:expect:state:energy==3",
    "1.15:expect:state:handCount==5",
    "1.15:expect:state:drawCount==3",
    "1.15:expect:state:deckCount==8",
  ];

  // Turn 1 via keyboard hotkeys (Digit1-Digit5 + KeyE).
  let t = playTurn(cmds, 1.25, true);
  cmds.push(`${t.toFixed(2)}:expect:state:cardsPlayed>=2`);
  cmds.push(`${t.toFixed(2)}:expect:state:turn>=2`);

  // Play Turns 2-5 to clear Encounter 1 (Iron Sentinel, 24 HP) and let Poison tick via og.StatusTicked.
  for (let turn = 0; turn < 4; turn++) {
    t = playTurn(cmds, t + 0.05, false);
  }
  // Wait briefly before reward transition checks.
  t += 0.2;
  cmds.push(`${t.toFixed(2)}:expect:state:phase==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardOfferCount==3`);

  // Draft reward card #1 via keyboard Digit1 -> enters Encounter 2 (Blight Alchemist, 30 HP).
  t += 0.1;
  cmds.push(`${t.toFixed(2)}:key_down:Digit1`);
  t += 0.05;
  cmds.push(`${t.toFixed(2)}:key_up:Digit1`);
  t += 0.15;
  cmds.push(`${t.toFixed(2)}:expect:state:encounter==2`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardsDrafted==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:deckCount==9`);
  cmds.push(`${t.toFixed(2)}:expect:state:enemyHp==30`);

  // Clear Encounter 2 across 6 turns -> 2nd reward draft.
  for (let turn = 0; turn < 6; turn++) {
    t = playTurn(cmds, t + 0.05, false);
  }
  t += 0.15;
  cmds.push(`${t.toFixed(2)}:expect:state:phase==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardOfferCount==3`);

  // Draft reward card #2 via card_pick:0 -> enters Encounter 3 (Obsidian Warden, 38 HP).
  t += 0.1;
  cmds.push(`${t.toFixed(2)}:card_pick:0`);
  t += 0.15;
  cmds.push(`${t.toFixed(2)}:expect:state:encounter==3`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardsDrafted==2`);
  cmds.push(`${t.toFixed(2)}:expect:state:deckCount==10`);
  cmds.push(`${t.toFixed(2)}:expect:state:enemyHp==38`);

  // Clear Encounter 3 (Boss) across 8 turns -> Run Victory (results screen).
  for (let turn = 0; turn < 8; turn++) {
    t = playTurn(cmds, t + 0.05, false);
  }
  t += 0.15;
  cmds.push(`${t.toFixed(2)}:expect:state:statusTicks>=1`);
  cmds.push(`${t.toFixed(2)}:expect:state:ended==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==2`);

  // Deterministic kit_new reset restores clean initial Encounter 1 snapshot.
  t += 0.1;
  cmds.push(`${t.toFixed(2)}:kit_new`);
  t += 1.05;
  cmds.push(`${t.toFixed(2)}:expect:state:encounter==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:turn==1`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:heroHp==40`);
  cmds.push(`${t.toFixed(2)}:expect:state:enemyHp==24`);
  cmds.push(`${t.toFixed(2)}:expect:state:energy==3`);
  cmds.push(`${t.toFixed(2)}:expect:state:handCount==5`);
  cmds.push(`${t.toFixed(2)}:expect:state:drawCount==3`);
  cmds.push(`${t.toFixed(2)}:expect:state:deckCount==8`);
  cmds.push(`${t.toFixed(2)}:expect:state:cardsPlayed==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:rewardsDrafted==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:statusTicks==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:ended==0`);
  t += 0.1;
  cmds.push(`${t.toFixed(2)}:quit`);

  const run = await runPlaytest({
    runs: 2,
    require: [
      "card played",
      "attack card played",
      "block card played",
      "energy card played",
      "draw card played",
      "status ticked",
      "turn ended",
      "deck reshuffled",
      "encounter cleared",
      "reward draft opened",
      "reward card drafted",
      "run victory",
    ],
    commands: cmds.join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 45_000);

test("verifies game-over routing when hero HP reaches 0 and clean kit_new recovery", async () => {
  const cmds: string[] = [
    "0.10:kit_new",
    "1.15:expect:state:heroHp==40",
    "1.15:expect:state:ended==0",
  ];
  // Pass 9 turns against Iron Sentinel (pattern: 6, defend, 9 -> 45 damage across 9 turns) to deplete 40 HP naturally.
  let t = 1.25;
  for (let i = 0; i < 9; i++) {
    cmds.push(`${t.toFixed(2)}:card_end_turn`);
    t += 0.12;
  }
  cmds.push(`${t.toFixed(2)}:expect:state:heroHp==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:ended==2`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==2`);
  t += 0.1;
  cmds.push(`${t.toFixed(2)}:kit_new`);
  t += 1.05;
  cmds.push(`${t.toFixed(2)}:expect:state:heroHp==40`);
  cmds.push(`${t.toFixed(2)}:expect:state:ended==0`);
  cmds.push(`${t.toFixed(2)}:expect:state:phase==0`);
  t += 0.1;
  cmds.push(`${t.toFixed(2)}:quit`);

  const run = await runPlaytest({
    runs: 2,
    require: ["turn ended", "run defeat"],
    commands: cmds.join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
