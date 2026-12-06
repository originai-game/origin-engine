import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("verifies Stat/Modifier equip, Ability skills, Boss AI + elixir drop + XP, blessing branch, clean results transition and determinism", async () => {
  const run = await runPlaytest({
    runs: 1,
    require: [
      "charm equipped",
      "blade unequipped",
      "blade equipped",
      "quest accepted",
      "healer blessing chosen",
      "guardian patrolled",
      "guardian perceived player",
      "guardian defeated",
      "elixir dropped",
      "hero leveled up",
      "herb gathered",
      "rpg melee swung",
      "cleave cast",
      "ward cast",
      "regen ticked",
      "bag toggled",
      "quest completed",
      "victory results",
    ],
    commands: [
      "0.1:kit_new",
      // Baseline stats: Iron Blade equipped via prefab Modifier (attack = 1 + 2 = 3), maxHealth = 6, mana = 100, level = 1.
      "1.1:expect:state:attack==3",
      "1.1:expect:state:maxHealth==6",
      "1.1:expect:state:mana==100",
      "1.1:expect:state:level==1",
      "1.1:expect:state:cleaveCharges==2",
      "1.1:expect:state:aiNavPlans>=1",
      // Equip Vitality Charm (+2 maxHealth -> 8) and toggle Iron Blade off/on (attack 3 -> 1 -> 3).
      "1.15:rpg_equip:charm",
      "1.3:expect:state:charmEquipped==1",
      "1.3:expect:state:maxHealth==8",
      "1.3:expect:state:health==8",
      "1.35:rpg_equip:blade",
      "1.5:expect:state:bladeEquipped==0",
      "1.5:expect:state:attack==1",
      "1.55:rpg_equip:blade",
      "1.7:expect:state:bladeEquipped==1",
      "1.7:expect:state:attack==3",
      // Accept healer quest; dialogue pauses Guardian AI.
      // Beside the healer by the well (content/kit/stage.ts).
      "1.7:teleport:kit-player:0.2,0.78,-0.2",
      "1.75:key_down:KeyE",
      "1.85:key_up:KeyE",
      "1.95:expect:state:quest==1",
      "1.95:expect:state:dialogueOpen==1",
      "1.95:expect:state:guardianActive==0",
      // Choose Healer's Blessing branch (+1 ATK -> 4) and advance through the reply line.
      "2.0:rpg_reply:blessing",
      "2.15:expect:state:healerGift==1",
      "2.15:expect:state:attack==4",
      "2.15:expect:state:dialogueOpen==1",
      "2.2:rpg_advance_dialogue",
      "2.3:expect:state:dialogueOpen==0",
      "2.3:expect:state:guardianActive==1",
      // Walk north into the garden: gather herb-0, swing melee early (alerts guardian), and close in on the Guardian Boss.
      "2.35:key_down:KeyW",
      "2.65:key_down:KeyJ",
      "2.75:key_up:KeyJ",
      "3.5:key_up:KeyW",
      // Cast Arcane Cleave (4 ATK * 1.5 = 6 dmg defeats the 6-HP Guardian Boss -> drops Sun Elixir + 100 XP -> Level 2!).
      "3.55:key_down:KeyQ",
      "3.65:key_up:KeyQ",
      "3.85:expect:state:swings>=1",
      "3.85:expect:state:cleaves>=1",
      "3.85:expect:state:cleaveCharges==1",
      "3.85:expect:state:mana<100",
      "3.85:expect:state:aiDetections>=1",
      "3.85:expect:state:guardianDefeated==1",
      "3.85:expect:state:elixirDropped==1",
      "3.85:expect:state:xp>=100",
      "3.85:expect:state:level==2",
      "3.85:expect:state:attack==5",
      "3.85:expect:state:maxHealth==10",
      // Cast Vital Ward (+1 temporary ATK -> 6, periodic HoT status).
      "3.9:key_down:KeyR",
      "4.0:key_up:KeyR",
      "4.1:expect:state:wards>=1",
      "4.1:expect:state:attack==6",
      // Toggle satchel open and closed.
      "4.15:key_down:KeyI",
      "4.25:key_up:KeyI",
      "4.35:expect:state:bagOpen==1",
      "4.4:key_down:KeyI",
      "4.5:key_up:KeyI",
      "4.55:expect:state:bagOpen==0",
      // Stand on three herbs of the square (content/kit/stage.ts), one after another.
      "4.6:teleport:kit-player:-3.2,0.8,-4.2",
      "5.0:teleport:kit-player:-6.0,0.8,-8.4",
      "5.7:expect:state:herbs>=2",
      "5.7:expect:state:regenTicks>=1",
      "5.75:teleport:kit-player:-5.6,0.8,5.2",
      "6.7:expect:state:herbs>=3",
      // Turn in herbs: thanks dialogue must stay open cleanly BEFORE ResultsScreen (ended == 0, pendingVictory == 1).
      "7.8:teleport:kit-player:0.2,0.78,-0.2",
      "7.85:key_down:KeyE",
      "7.95:key_up:KeyE",
      "8.05:expect:state:quest==2",
      "8.05:expect:state:dialogueOpen==1",
      "8.05:expect:state:pendingVictory==1",
      "8.05:expect:state:ended==0",
      // Closing the thanks dialogue transitions cleanly to ResultsScreen (ended == 1).
      "8.15:rpg_advance_dialogue",
      "8.25:expect:state:dialogueOpen==0",
      "8.25:expect:state:pendingVictory==0",
      "8.25:expect:state:ended==1",
      "8.3:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 120_000);

test("verifies alternate Healer supply branch and deterministic kit_new reset", async () => {
  const run = await runPlaytest({
    runs: 1,
    require: [
      "quest accepted",
      "healer supply chosen",
      "charm equipped",
    ],
    commands: [
      "0.1:kit_new",
      "1.1:rpg_equip:charm",
      "1.25:expect:state:charmEquipped==1",
      "1.25:expect:state:maxHealth==8",
      // Talk to Healer and pick the alternate Sun Elixir supply branch.
      "1.26:teleport:kit-player:0.2,0.78,-0.2",
      "1.3:key_down:KeyE",
      "1.4:key_up:KeyE",
      "1.55:rpg_reply:supply",
      "1.7:expect:state:quest==1",
      "1.7:expect:state:healerGift==2",
      "1.7:expect:state:elixirs==1",
      "1.75:rpg_advance_dialogue",
      "1.85:expect:state:dialogueOpen==0",
      // Deterministic kit_new reset restores initial snapshot cleanly.
      "1.9:kit_new",
      "2.95:expect:state:quest==0",
      "2.95:expect:state:herbs==0",
      "2.95:expect:state:elixirs==0",
      "2.95:expect:state:healerGift==0",
      "2.95:expect:state:charmEquipped==0",
      "2.95:expect:state:bladeEquipped==1",
      "2.95:expect:state:attack==3",
      "2.95:expect:state:maxHealth==6",
      "2.95:expect:state:mana==100",
      "2.95:expect:state:level==1",
      "2.95:expect:state:xp==0",
      "2.95:expect:state:ended==0",
      "3.0:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 45_000);
