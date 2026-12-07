import { defineSystem, math, og, type Entity, type World } from "@origingame/engine";
import { flatDistance, FOE_TUNING, headingOf, Opponent, shortestTurn, yawQuaternion } from "./state.ts";

const enum FoeAct {
  Move = 0,
  Cleave = 1,
  Overhead = 2,
  Flinch = 3,
  Stagger = 4,
  Scream = 5,
}

export const OpponentAI = defineSystem(
  "OpponentAI",
  {
    queries: {
      foes: {
        all: [Opponent, og.Transform, og.Health, og.CharacterController],
        write: [Opponent, og.Transform, og.CharacterController, og.AnimationGraph],
      },
    },
    access: {
      read: [og.Transform, og.Health],
      write: [og.PointLight, og.HitVolume],
    },
    state: "session",
    value: "playing",
  },
  (q, time, world) => {
    const dt = time.scaledDt;
    const moving = dt > 0;
    const knight = world.find("knight");
    const knightT = knight !== null ? world.get(knight, og.Transform) : null;
    const knightHp = knight !== null ? world.get(knight, og.Health) : null;
    const axe = world.find("revenant-0/axe");

    const foes: Entity[] = [];
    for (const arch of q.archetypes()) {
      for (let i = 0; i < arch.count; i++) foes.push(arch.entity(i));
    }

    for (const foe of foes) {
      const oppRes = world.get(foe, Opponent);
      const tRes = world.get(foe, og.Transform);
      const hpRes = world.get(foe, og.Health);
      const ccRes = world.get(foe, og.CharacterController);
      if (!oppRes.ok || !tRes.ok || !hpRes.ok || !ccRes.ok) continue;

      const opp = { ...oppRes.value };
      if (opp.dead || hpRes.value.dead) {
        opp.aiState = "dead";
        world.set(foe, og.CharacterController, { move: { x: 0, y: 0, z: 0 } });
        if (opp.telegraphLight !== 0) world.set(opp.telegraphLight, og.PointLight, { intensity: 0 });
        if (axe !== null) world.set(axe, og.HitVolume, { active: false });
        world.set(foe, Opponent, opp);
        continue;
      }

      const targetAlive = knightT?.ok && knightHp?.ok && !knightHp.value.dead;
      const dx = targetAlive ? knightT.value.position.x - tRes.value.position.x : 0;
      const dz = targetAlive ? knightT.value.position.z - tRes.value.position.z : 1;
      const dist = targetAlive ? flatDistance(tRes.value.position, knightT.value.position) : 99;

      if (moving && opp.cooldownTicks > 0) opp.cooldownTicks -= 1;
      if (moving && opp.aiState !== "stagger" && opp.stagger > 0) {
        opp.stagger = Math.max(0, opp.stagger - 8 * dt);
      }

      let vx = 0;
      let vz = 0;
      let animAction = FoeAct.Move;
      let axeActive = false;
      let glowIntensity = 0;

      if (opp.aiState === "stagger") {
        animAction = FoeAct.Stagger;
        if (moving) {
          opp.stateTicks = Math.max(0, opp.stateTicks - 1);
          if (opp.stateTicks === 0) {
            opp.aiState = "engage";
            opp.stagger = 0;
            opp.cooldownTicks = 30;
          }
        }
      } else if (opp.aiState === "telegraph") {
        opp.facing = headingOf(dx, dz);
        animAction = FoeAct.Scream;
        glowIntensity = 24;
        if (moving) {
          opp.stateTicks = Math.max(0, opp.stateTicks - 1);
          if (opp.stateTicks === 0) {
            opp.aiState = "attack";
            opp.stateTicks = FOE_TUNING.attackTicks;
            if (axe !== null) world.set(axe, og.HitVolume, { swing: time.tick });
          }
        }
      } else if (opp.aiState === "attack") {
        animAction = FoeAct.Cleave;
        const elapsed = FOE_TUNING.attackTicks - opp.stateTicks;
        axeActive = elapsed >= 6 && elapsed <= 14;
        if (elapsed >= 4 && elapsed <= 12 && dist > 1.3) {
          vx = math.sin(opp.facing) * 2.8;
          vz = math.cos(opp.facing) * 2.8;
        }
        if (moving) {
          opp.stateTicks = Math.max(0, opp.stateTicks - 1);
          if (opp.stateTicks === 0) {
            opp.aiState = "engage";
            opp.cooldownTicks = FOE_TUNING.recoverTicks;
          }
        }
      } else if (targetAlive) {
        opp.facing = headingOf(dx, dz);
        if (dist > FOE_TUNING.attackRange) {
          const inv = 1 / Math.max(dist, 0.001);
          vx = dx * inv * FOE_TUNING.walkSpeed;
          vz = dz * inv * FOE_TUNING.walkSpeed;
        } else if (opp.cooldownTicks === 0) {
          opp.aiState = "telegraph";
          opp.stateTicks = FOE_TUNING.telegraphTicks;
          const growl = og.load.sound(world, "base/sounds/revenant-growl");
          if (growl.ok) og.audio.playFeedback(world, growl.value, { volume: 0.75 });
        }
      }

      const curYaw = 2 * math.atan2(tRes.value.quaternion.y, tRes.value.quaternion.w);
      const step = shortestTurn(curYaw, opp.facing);
      const nextYaw = curYaw + Math.max(-8 * dt, Math.min(8 * dt, step));

      world.set(foe, og.Transform, { quaternion: yawQuaternion(nextYaw) });
      world.set(foe, og.CharacterController, { move: { x: vx, y: 0, z: vz } });
      if (opp.telegraphLight !== 0) world.set(opp.telegraphLight, og.PointLight, { intensity: glowIntensity });
      if (axe !== null) world.set(axe, og.HitVolume, { active: axeActive });

      const speed = math.sqrt(ccRes.value.velocity.x ** 2 + ccRes.value.velocity.z ** 2);
      og.anim.setParams(world, foe, { speed: animAction === FoeAct.Move ? speed : 0, action: animAction });
      world.set(foe, Opponent, opp);
    }
  },
);
