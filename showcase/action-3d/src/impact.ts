import { defineSystem, og, type Entity, type World } from "@origingame/engine";
import { triggerRagdoll } from "./arena.ts";
import { Arena, DamageDealt, FOE_TUNING, HERO_TUNING, Hero, Opponent } from "./state.ts";

function spawnImpactVfx(world: World, assetId: string, x: number, y: number, z: number): void {
  const vfx = og.load.vfx(world, assetId);
  if (vfx.ok) {
    og.vfx.spawn(world, { asset: vfx.value, position: { x, y, z }, scale: 1.0, seed: world.tick });
  }
}

export const CombatImpact = defineSystem(
  "CombatImpact",
  {
    reads: [og.HitEvent, og.Damaged, og.Died],
    writes: [DamageDealt],
    access: {
      read: [og.Transform, og.AttackMove, og.Hurt],
      write: [Hero, Opponent, og.Health, og.CharacterController, og.Ragdoll, og.Transform, og.Vfx, og.PointLight, og.HitVolume],
      resourcesWrite: [Arena, og.Camera],
    },
    after: ["og.combat", "HeroCombat", "OpponentAI"],
    state: "session",
    value: "playing",
  },
  (_q, time, world) => {
    const arenaRes = world.resource(Arena);
    if (!arenaRes.ok) return;
    const arena = arenaRes.value;
    const knight = world.find("knight");

    // 1. Resolve player swings that landed through og.combat (og.Damaged).
    for (const dmg of world.events(og.Damaged)) {
      if (dmg.target === knight) continue;
      const oppRes = world.get(dmg.target, Opponent);
      if (!oppRes.ok) continue;

      const heavy = dmg.amount >= 35;
      const opp = { ...oppRes.value };
      const staggerGain = heavy ? 55 : 28;
      opp.stagger = Math.min(opp.maxStagger, opp.stagger + staggerGain);
      if (opp.stagger >= opp.maxStagger && opp.aiState !== "stagger" && !opp.dead) {
        opp.aiState = "stagger";
        opp.stateTicks = FOE_TUNING.staggerTicks;
      }
      world.set(dmg.target, Opponent, opp);

      if (knight !== null) {
        const hRes = world.get(knight, Hero);
        if (hRes.ok) {
          world.set(knight, Hero, {
            ...hRes.value,
            combo: hRes.value.combo + 1,
            comboTimer: HERO_TUNING.comboWindow,
          });
        }
      }

      arena.lastDamage = dmg.amount;
      world.emit(DamageDealt, { target: dmg.target, amount: dmg.amount, heavy, parried: false });
      og.time.hitStop(world, heavy ? 5 : 3);
      og.camera.shake(world, heavy ? 0.45 : 0.22);

      const pos = world.get(dmg.target, og.Transform);
      if (pos.ok) spawnImpactVfx(world, "base/vfx/cinematic-realism/impact", pos.value.position.x, pos.value.position.y + 1.15, pos.value.position.z);
      const hitSfx = og.load.sound(world, heavy ? "base/sounds/hit-heavy" : "base/sounds/hit-flesh");
      if (hitSfx.ok) og.audio.playFeedback(world, hitSfx.value, { volume: 0.95 });
    }

    // 2. Resolve revenant axe hits against the knight (checking dodge i-frames & parry window).
    for (const hit of world.events(og.HitEvent)) {
      if (knight === null || hit.target !== knight) continue;
      const hRes = world.get(knight, Hero);
      const hurtRes = world.get(knight, og.Hurt);
      const hpRes = world.get(knight, og.Health);
      if (!hRes.ok || !hurtRes.ok || !hpRes.ok || hpRes.value.dead) continue;

      // Dodge-roll invulnerability avoids damage cleanly.
      if (time.tick < hurtRes.value.invulnerableUntil) continue;

      // Active parry staggers the attacker and emits a parried DamageDealt event.
      if (hRes.value.parryTicks > 0) {
        const oppRes = world.get(hit.owner, Opponent);
        if (oppRes.ok) {
          world.set(hit.owner, Opponent, {
            ...oppRes.value,
            aiState: "stagger",
            stateTicks: FOE_TUNING.staggerTicks,
            stagger: oppRes.value.maxStagger,
          });
        }
        arena.parries += 1;
        world.emit(DamageDealt, { target: hit.owner, amount: 0, heavy: false, parried: true });
        og.time.hitStop(world, 6);
        og.camera.shake(world, 0.35);
        spawnImpactVfx(world, "base/vfx/cinematic-realism/impact", hit.point.x, hit.point.y, hit.point.z);
        const parrySfx = og.load.sound(world, "base/sounds/hit-armor");
        if (parrySfx.ok) og.audio.playFeedback(world, parrySfx.value, { volume: 1 });
        continue;
      }

      const nextHp = Math.max(0, hpRes.value.value - FOE_TUNING.damage);
      world.set(knight, og.Health, { value: nextHp, dead: nextHp <= 0 });
      world.set(knight, Hero, { ...hRes.value, flinchTicks: 16, hurtFlash: 0.35, combo: 0, comboTimer: 0 });
      og.camera.shake(world, 0.3);
      if (nextHp <= 0) {
        arena.defeat = true;
        triggerRagdoll(world, knight, { x: hit.normal.x * 160, y: 60, z: hit.normal.z * 160 });
      }
    }

    // 3. Resolve deaths (ragdoll + victory check).
    for (const died of world.events(og.Died)) {
      if (died.entity === knight) {
        arena.defeat = true;
        triggerRagdoll(world, knight, { x: 0, y: 40, z: 120 });
        continue;
      }
      const oppRes = world.get(died.entity, Opponent);
      if (!oppRes.ok || oppRes.value.dead) continue;
      world.set(died.entity, Opponent, { ...oppRes.value, dead: true, aiState: "dead" });
      if (oppRes.value.telegraphLight !== 0) world.set(oppRes.value.telegraphLight, og.PointLight, { intensity: 0 });
      triggerRagdoll(world, died.entity, { x: 0, y: 90, z: -180 });
      arena.foesAlive = Math.max(0, arena.foesAlive - 1);
      if (arena.foesAlive === 0) arena.victory = true;
      const deathSfx = og.load.sound(world, "base/sounds/revenant-death");
      if (deathSfx.ok) og.audio.playFeedback(world, deathSfx.value, { volume: 0.95 });
    }
  },
);
