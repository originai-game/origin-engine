import { defineSystem, math, og, type Entity } from "@origingame/engine";
import { EXPLORER_TUNING, Explorer } from "./state.ts";

export const ExplorerTraversal = defineSystem(
  "ExplorerTraversal",
  {
    queries: {
      explorers: {
        all: [Explorer, og.Transform, og.CharacterController, og.OrbitCamera],
        write: [Explorer, og.Transform, og.CharacterController],
      },
    },
    access: {
      write: [og.Transform],
      resourcesWrite: [og.PointerLock],
    },
    state: "session",
    value: "playing",
  },
  (q, time, world) => {
    const dt = time.scaledDt;
    const lock = world.resource(og.PointerLock);
    if (lock.ok && !lock.value.wanted && og.input.device(world) !== "touch") {
      lock.value.wanted = true;
    }

    let entity: Entity = 0 as Entity;
    for (const arch of q.archetypes()) {
      if (arch.count > 0) {
        entity = arch.entity(0);
        break;
      }
    }
    if (entity === 0) return;

    const exRes = world.get(entity, Explorer);
    const ccRes = world.get(entity, og.CharacterController);
    const orbitRes = world.get(entity, og.OrbitCamera);
    if (!exRes.ok || !ccRes.ok || !orbitRes.ok) return;

    const ex = { ...exRes.value };
    const cc = ccRes.value;
    const axis = og.input.actionVector(world, "move");
    const sa = math.sin(orbitRes.value.azimuth);
    const ca = math.cos(orbitRes.value.azimuth);
    let wx = ca * axis.x - sa * axis.y;
    let wz = -sa * axis.x - ca * axis.y;
    const len = math.sqrt(wx * wx + wz * wz);
    if (len > 1) {
      wx /= len;
      wz /= len;
    }

    const jumpPressed = og.input.consume(world, "jump");
    const jumpHeld = og.input.isActionDown(world, "jump");
    const sprintHeld = og.input.isActionDown(world, "sprint");

    if (cc.grounded) {
      ex.airTicks = 0;
      ex.gliding = false;
    } else {
      ex.airTicks += 1;
      if ((jumpPressed || (jumpHeld && ex.airTicks > 10 && cc.velocity.y < 1.5)) && ex.stamina > 6) {
        ex.gliding = true;
      }
      if (!jumpHeld && ex.airTicks > 14 && ex.gliding && jumpPressed) {
        ex.gliding = false;
      }
    }

    if (ex.gliding) {
      ex.stamina = Math.max(0, ex.stamina - EXPLORER_TUNING.glideDrain * dt);
      if (ex.stamina <= 0) ex.gliding = false;
      ex.sprinting = false;
    } else {
      ex.sprinting = cc.grounded && sprintHeld && len > 0.1 && ex.stamina > 2;
      if (ex.sprinting) {
        ex.stamina = Math.max(0, ex.stamina - EXPLORER_TUNING.sprintDrain * dt);
      } else {
        ex.stamina = Math.min(ex.maxStamina, ex.stamina + EXPLORER_TUNING.staminaRegen * dt);
      }
    }

    const speed = ex.gliding ? EXPLORER_TUNING.glideSpeed : ex.sprinting ? EXPLORER_TUNING.sprintSpeed : EXPLORER_TUNING.walkSpeed;
    const moveX = wx * speed;
    const moveZ = wz * speed;
    if (len > 0.1) ex.heading = math.atan2(wx, wz);

    // Glider softens gravity and gently cushions downward fall velocity.
    world.set(entity, og.CharacterController, {
      move: { x: moveX, y: 0, z: moveZ },
      jump: cc.grounded && jumpPressed,
      gravityScale: ex.gliding ? 0.18 : 1.0,
      ...(ex.gliding && cc.velocity.y < -2.2 ? { velocityOp: "setY" as const, velocityArg: { x: 0, y: -2.2, z: 0 } } : {}),
    });
    world.set(entity, og.Transform, {
      quaternion: { x: 0, y: math.sin(ex.heading * 0.5), z: 0, w: math.cos(ex.heading * 0.5) },
    });

    if (ex.wingEntity !== 0) {
      const s = ex.gliding ? 1 : 0.001;
      world.set(ex.wingEntity, og.Transform, { scale: { x: s, y: s, z: s } });
    }

    world.set(entity, Explorer, ex);
  },
);
