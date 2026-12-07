import { defineSystem, math, og, type Entity, type World } from "@origingame/engine";
import { flatDistance, headingOf, HERO_TUNING, Hero, Opponent, shortestTurn, yawQuaternion } from "./state.ts";

const enum KnightAct {
  Move = 0,
  Slash = 1,
  Backslash = 2,
  Heavy = 3,
  Roll = 4,
  Flinch = 5,
}

function actionForMove(world: World, moveEntity: Entity): KnightAct {
  if (moveEntity === world.find("move/slash")) return KnightAct.Slash;
  if (moveEntity === world.find("move/backslash")) return KnightAct.Backslash;
  if (moveEntity === world.find("move/heavy")) return KnightAct.Heavy;
  return KnightAct.Move;
}

function playFeedbackSound(world: World, id: string, volume = 0.85): void {
  const s = og.load.sound(world, id);
  if (s.ok) og.audio.playFeedback(world, s.value, { volume });
}

export const HeroCombat = defineSystem(
  "HeroCombat",
  {
    queries: {
      heroes: {
        all: [Hero, og.Transform, og.Health, og.CharacterController, og.OrbitCamera, og.Attack],
        write: [Hero, og.Transform, og.CharacterController, og.Attack, og.Hurt, og.AnimationGraph],
      },
    },
    reads: [og.Damaged],
    access: {
      read: [og.AttackMove, Opponent, og.Transform],
      resourcesWrite: [og.PostEffects, og.PointerLock],
    },
    after: ["og.combat"],
    state: "session",
    value: "playing",
  },
  (q, time, world) => {
    const dt = time.scaledDt;
    const moving = dt > 0;
    const lock = world.resource(og.PointerLock);
    if (lock.ok && !lock.value.wanted && og.input.device(world) !== "touch") {
      lock.value.wanted = true;
    }

    let heroEntity: Entity = 0 as Entity;
    for (const arch of q.archetypes()) {
      if (arch.count > 0) {
        heroEntity = arch.entity(0);
        break;
      }
    }
    if (heroEntity === 0) return;

    const hRes = world.get(heroEntity, Hero);
    const hpRes = world.get(heroEntity, og.Health);
    const ccRes = world.get(heroEntity, og.CharacterController);
    const tRes = world.get(heroEntity, og.Transform);
    const orbitRes = world.get(heroEntity, og.OrbitCamera);
    const atkRes = world.get(heroEntity, og.Attack);
    if (!hRes.ok || !hpRes.ok || !ccRes.ok || !tRes.ok || !orbitRes.ok || !atkRes.ok) return;

    const hero = { ...hRes.value };
    if (hpRes.value.dead) {
      world.set(heroEntity, og.CharacterController, { move: { x: 0, y: 0, z: 0 } });
      return;
    }

    // Regenerate stamina while not rolling or parrying.
    if (moving && hero.rollTicks === 0 && hero.parryTicks === 0) {
      hero.stamina = Math.min(hero.maxStamina, hero.stamina + HERO_TUNING.staminaRegen * dt);
    }
    if (moving && hero.parryCooldown > 0) hero.parryCooldown -= 1;
    if (moving && hero.comboTimer > 0) {
      hero.comboTimer = Math.max(0, hero.comboTimer - dt);
      if (hero.comboTimer === 0) hero.combo = 0;
    }

    // React to incoming damage events.
    for (const dmg of world.events(og.Damaged)) {
      if (dmg.target !== heroEntity) continue;
      hero.flinchTicks = 18;
      hero.rollTicks = 0;
      hero.parryTicks = 0;
      hero.combo = 0;
      hero.comboTimer = 0;
      hero.hurtFlash = 0.32;
      world.set(heroEntity, og.CharacterController, { velocityOp: "add", velocityArg: dmg.knockback });
      playFeedbackSound(world, "base/sounds/player-hurt", 0.9);
    }

    // Camera-relative movement input.
    const moveAxis = og.input.actionVector(world, "move");
    const sa = math.sin(orbitRes.value.azimuth);
    const ca = math.cos(orbitRes.value.azimuth);
    let wx = ca * moveAxis.x - sa * moveAxis.y;
    let wz = -sa * moveAxis.x - ca * moveAxis.y;
    const len = math.sqrt(wx * wx + wz * wz);
    if (len > 1) {
      wx /= len;
      wz /= len;
    }
    const inputMag = Math.min(1, len);

    // Parry stance (grants brief counter window against enemy strikes).
    if (
      hero.rollTicks === 0 &&
      hero.flinchTicks === 0 &&
      hero.parryTicks === 0 &&
      hero.parryCooldown === 0 &&
      hero.stamina >= HERO_TUNING.parryCost &&
      og.input.consume(world, "parry")
    ) {
      hero.stamina = Math.max(0, hero.stamina - HERO_TUNING.parryCost);
      hero.parryTicks = HERO_TUNING.parryTicks;
      hero.parryCooldown = HERO_TUNING.parryCooldownTicks;
      world.set(heroEntity, og.Attack, { move: 0 as Entity });
      playFeedbackSound(world, "base/sounds/hit-armor", 0.7);
    }

    // Dodge-roll with i-frames (can cancel attack recovery).
    if (
      hero.rollTicks === 0 &&
      hero.flinchTicks === 0 &&
      (atkRes.value.move === 0 || atkRes.value.cancelable) &&
      ccRes.value.grounded &&
      hero.stamina >= HERO_TUNING.dodgeCost &&
      og.input.consume(world, "dodge")
    ) {
      const dir = inputMag > 0.15 ? headingOf(wx, wz) : hero.facing;
      hero.stamina = Math.max(0, hero.stamina - HERO_TUNING.dodgeCost);
      hero.rollTicks = HERO_TUNING.rollTicks;
      hero.rollX = math.sin(dir);
      hero.rollZ = math.cos(dir);
      hero.facing = dir;
      hero.parryTicks = 0;
      world.set(heroEntity, og.Attack, { move: 0 as Entity });
      world.set(heroEntity, og.Hurt, { invulnerableUntil: time.tick + HERO_TUNING.iframeTicks });
      playFeedbackSound(world, "base/sounds/roll", 0.8);
    }

    const activeMove = world.get(heroEntity, og.Attack);
    const moveEntity = activeMove.ok ? activeMove.value.move : (0 as Entity);
    const swingId = activeMove.ok ? activeMove.value.swing : 0;
    const moveTick = activeMove.ok ? activeMove.value.tick : 0;

    let vx = 0;
    let vz = 0;
    let animAction: KnightAct = KnightAct.Move;

    if (hero.rollTicks > 0) {
      const elapsed = HERO_TUNING.rollTicks - hero.rollTicks;
      const speed = elapsed < 4 ? HERO_TUNING.rollSpeed * 0.55 : elapsed < 24 ? HERO_TUNING.rollSpeed : HERO_TUNING.rollSpeed * ((HERO_TUNING.rollTicks - elapsed) / 10);
      vx = hero.rollX * speed;
      vz = hero.rollZ * speed;
      animAction = KnightAct.Roll;
      if (moving) hero.rollTicks -= 1;
    } else if (hero.flinchTicks > 0) {
      animAction = KnightAct.Flinch;
      if (moving) hero.flinchTicks -= 1;
    } else if (hero.parryTicks > 0) {
      animAction = KnightAct.Move;
      if (moving) hero.parryTicks -= 1;
    } else if (moveEntity !== 0) {
      animAction = actionForMove(world, moveEntity);
      const moveData = world.get(moveEntity, og.AttackMove);
      if (swingId !== hero.lastSwing) {
        hero.lastSwing = swingId;
        if (inputMag > 0.15) hero.facing = headingOf(wx, wz);
        const foe = world.find("revenant-0");
        if (foe !== null) {
          const foeT = world.get(foe, og.Transform);
          const foeAi = world.get(foe, Opponent);
          if (foeT.ok && foeAi.ok && !foeAi.value.dead && flatDistance(tRes.value.position, foeT.value.position) < 5.5) {
            hero.facing = headingOf(foeT.value.position.x - tRes.value.position.x, foeT.value.position.z - tRes.value.position.z);
          }
        }
        playFeedbackSound(world, animAction === KnightAct.Heavy ? "base/sounds/swing-heavy" : "base/sounds/swing-light", 0.9);
      }
      if (moveData.ok && moveTick >= moveData.value.startup - 6 && moveTick < moveData.value.startup + moveData.value.active) {
        const lunge = animAction === KnightAct.Heavy ? 3.8 : 2.4;
        vx = math.sin(hero.facing) * lunge;
        vz = math.cos(hero.facing) * lunge;
      }
    } else {
      vx = wx * HERO_TUNING.runSpeed;
      vz = wz * HERO_TUNING.runSpeed;
      if (inputMag > 0.1) hero.facing = headingOf(wx, wz);
    }

    const currentYaw = 2 * math.atan2(tRes.value.quaternion.y, tRes.value.quaternion.w);
    const turnRate = animAction === KnightAct.Move ? 14 : 22;
    const step = shortestTurn(currentYaw, hero.facing);
    const nextYaw = currentYaw + Math.max(-turnRate * dt, Math.min(turnRate * dt, step));

    world.set(heroEntity, og.Transform, { quaternion: yawQuaternion(nextYaw) });
    world.set(heroEntity, og.CharacterController, { move: { x: vx, y: 0, z: vz } });

    const groundSpeed = math.sqrt(ccRes.value.velocity.x ** 2 + ccRes.value.velocity.z ** 2);
    // Named animation parameters via og.anim.setParams (zero numbered p0..p4 slots).
    og.anim.setParams(world, heroEntity, { speed: animAction === KnightAct.Move ? groundSpeed : 0, action: animAction });

    const post = world.resource(og.PostEffects);
    if (post.ok) {
      if (hero.hurtFlash > 0) {
        hero.hurtFlash = Math.max(0, hero.hurtFlash - time.dt);
        post.value.flash = hero.hurtFlash * 0.35;
        post.value.flashColor = { r: 0.48, g: 0.03, b: 0.02 };
      } else if (post.value.flash !== 0) {
        post.value.flash = 0;
      }
    }

    world.set(heroEntity, Hero, hero);
  },
);
