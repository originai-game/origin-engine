import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("verifies Stat/Modifier equip buffs, Ability casts/cooldowns, quest/pickup/potion loop and deterministic New Game reset", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "charm equipped",
      "blade unequipped",
      "blade equipped",
      "quest accepted",
      "herb gathered",
      "rpg melee swung",
      "cleave cast",
      "ward cast",
      "regen ticked",
      "bag toggled",
    ],
    commands: [
      "0.1:kit_new",
      // Baseline stats: Iron Blade equipped via prefab Modifier (attack = 1 + 2 = 3), maxHealth = 6, mana = 100.
      "1.1:expect:state:attack==3",
      "1.1:expect:state:maxHealth==6",
      "1.1:expect:state:mana==100",
      "1.1:expect:state:cleaveCharges==2",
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
      // Accept healer quest and close dialogue.
      "1.75:key_down:KeyE",
      "1.85:key_up:KeyE",
      "1.95:rpg_close_dialogue",
      // Walk into herb-0 pickup.
      "2.0:key_down:KeyW",
      "3.05:key_up:KeyW",
      // Basic melee strike.
      "3.1:key_down:KeyJ",
      "3.2:key_up:KeyJ",
      // Cast Arcane Cleave (costs 25 mana, consumes 1 of 2 charges).
      "3.25:key_down:KeyQ",
      "3.35:key_up:KeyQ",
      "3.45:expect:state:cleaves>=1",
      "3.45:expect:state:cleaveCharges==1",
      "3.45:expect:state:mana<100",
      // Cast Vital Ward (costs 30 mana, spawns periodic HoT status + temporary +1 attack modifier -> attack == 4).
      "3.5:key_down:KeyR",
      "3.6:key_up:KeyR",
      "3.7:expect:state:wards>=1",
      "3.7:expect:state:attack==4",
      // Open satchel.
      "3.75:key_down:KeyI",
      "3.85:key_up:KeyI",
      // Wait for periodic StatusTicked (periodTicks = 60 -> 1.0s after ward cast).
      "4.75:expect:state:quest==1",
      "4.75:expect:state:herbs>=1",
      "4.75:expect:state:swings>=1",
      "4.75:expect:state:regenTicks>=1",
      "4.75:expect:state:bagOpen==1",
      // Deterministic New Game reset restores initial snapshot cleanly.
      "4.85:kit_new",
      "5.9:expect:state:quest==0",
      "5.9:expect:state:herbs==0",
      "5.9:expect:state:cleaves==0",
      "5.9:expect:state:wards==0",
      "5.9:expect:state:cleaveCharges==2",
      "5.9:expect:state:attack==3",
      "5.9:expect:state:maxHealth==6",
      "5.9:expect:state:mana==100",
      "5.9:expect:state:bladeEquipped==1",
      "5.9:expect:state:charmEquipped==0",
      "5.95:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
