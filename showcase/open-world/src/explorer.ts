import { bool, defineComponent, defineSystem, Entity, f32, math, og, u32, type Vector3, type World } from "@origingame/engine";
import { SEA_LEVEL } from "../lib/landmarks.ts";
import { groundAt } from "./island.ts";
import { traveller } from "./traveller.ts";

export const EXPLORER_TUNING = {
  walkSpeed: 5.5,
  sprintSpeed: 9.2,
  glideSpeed: 10.5,
  jumpSpeed: 8.6,
  maxStamina: 100,
  sprintDrain: 18,
  glideDrain: 10,
  staminaRegen: 26,
  swimStroke: 2.4,
  swimDrain: 6,
} as const;

/** The trough of a wave should not switch a swimmer back to a ground gait. */
const SWIM_ENTER = 0.45;
const SWIM_EXIT = 0.32;

/** The explorer's stamina and stride, and whether it glides or swims (read by the HUD). */
export const Explorer = defineComponent("Explorer", {
  stamina: f32(EXPLORER_TUNING.maxStamina),
  maxStamina: f32(EXPLORER_TUNING.maxStamina),
  sprinting: bool(false),
  gliding: bool(false),
  glideArmed: bool(false),
  swimming: bool(false),
  swimBlend: f32(0),
  dryTargetY: f32(0),
  heading: f32(0),
  airTicks: u32(0),
  body: Entity(),
  leftFoot: Entity(),
  rightFoot: Entity(),
  wingEntity: Entity(),
  clearance: f32(0),
});

function defineExplorerInputs(world: World): void {
  og.input.defineAction(world, { name: "move", label: "Move", kind: "axis2", actionMap: "gameplay", bindings: [{ up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }, { control: "pad.leftXY" }] });
  og.input.defineAction(world, { name: "look", label: "Look", kind: "axis2", actionMap: "gameplay", bindings: [{ control: "mouse.xy" }, { control: "pad.rightXY", scale: 12 }] });
  og.input.defineAction(world, { name: "jump", label: "Jump / Glide", actionMap: "gameplay", bufferTicks: 8, bindings: [{ control: "Space" }, { control: "pad.a" }] });
  og.input.defineAction(world, { name: "sprint", label: "Sprint", actionMap: "gameplay", bindings: [{ control: "ShiftLeft" }, { control: "pad.leftStick" }] });
  og.input.defineAction(world, { name: "use", label: "Use", actionMap: "gameplay", bufferTicks: 4, bindings: [{ control: "KeyE" }, { control: "pad.b" }] });
  og.input.defineAction(world, { name: "weather", label: "Weather", actionMap: "gameplay", bindings: [{ control: "KeyR" }, { control: "pad.x" }] });
  og.input.defineAction(world, { name: "time", label: "Time", actionMap: "gameplay", bindings: [{ control: "KeyT" }, { control: "pad.y" }] });
}

/** Where the explorer starts: 10 m from the first wayshrine on dry ground, facing it. */
export function explorerStart(world: World): { position: Vector3; heading: number } {
  const first = world.find("shrine-0");
  const at = first !== null ? world.get(first, og.Transform) : null;
  const sx = at?.ok ? at.value.position.x : 0;
  const sz = at?.ok ? at.value.position.z : -50;
  const offsetZ = groundAt(world, sx, sz + 10) > SEA_LEVEL + 1.5 ? 10 : -10;
  const z = sz + offsetZ;
  const heading = offsetZ > 0 ? Math.PI : 0;
  return { position: { x: sx, y: groundAt(world, sx, z) + 0.1, z }, heading };
}

/** The explorer, at its start. */
export function startExplorer(world: World): void {
  defineExplorerInputs(world);
  const { position, heading } = explorerStart(world);
  const spawned = world.spawn({ name: "explorer", position, quaternion: og.transform.fromHeading(heading) });
  if (!spawned.ok) throw new Error(spawned.reason);
  const explorer = spawned.value;

  const body = traveller(world, explorer, "explorer/body", 1, "guide");
  function lockFoot(bone: string): Entity {
    const foot = world.spawn({ name: `explorer/${bone}`, parent: body });
    if (!foot.ok) throw new Error(foot.reason);
    const lock = world.insert(foot.value, og.FootLock, {
      skeleton: body, bone, groundReach: 0.3, pelvisDrop: 0.1, release: 0.06, maxDistance: 0.28,
    });
    if (!lock.ok) throw new Error(lock.reason);
    return foot.value;
  }

  // The glider's wing, folded to nothing on the ground and spread while gliding.
  const wing = world.spawn({ name: "explorer/glider", parent: explorer, position: { x: 0, y: 1.95, z: 0 }, scale: { x: 0.001, y: 0.001, z: 0.001 } });
  const glider = og.load.gltf(world, "base/models/glider");
  if (wing.ok && glider.ok) world.instantiate(glider.value, { name: "explorer/glider-mesh", parent: wing.value, scale: { x: 2.6, y: 2.6, z: 2.6 } });

  world.insert(explorer, Explorer, { body, leftFoot: lockFoot("LeftFoot"), rightFoot: lockFoot("RightFoot"), wingEntity: wing.ok ? wing.value : (0 as Entity), heading });
  world.insert(explorer, og.Collider, { shape: "capsule", radius: 0.34, height: 1.1, offset: { x: 0, y: 0.9, z: 0 }, layers: 2 });
  world.insert(explorer, og.CharacterController, {
    mass: 75,
    jumpSpeed: EXPLORER_TUNING.jumpSpeed,
    maxSlope: 50,
    stepHeight: 0.45,
    snapDistance: 0.4,
    coyoteTime: 0.14,
    waterSpeed: 0.55,
  });
  // The controller balances gravity at density × submerged = 1, near the waist.
  world.insert(explorer, og.Buoyancy, { waterDensity: 1.85, drag: 6 });
  world.insert(explorer, og.CoverPusher, { radius: 0.6, height: 1.7, strength: 0.8 });
  world.insert(explorer, og.Weathered, {});
  world.insert(explorer, og.NavAgent, { drive: false, radius: 0.34, speed: EXPLORER_TUNING.sprintSpeed });
  // The island's folk see the explorer (og.Perception of another team).
  world.insert(explorer, og.Perceivable, { team: 1, eyeHeight: 1.4 });
  // It uses what it faces and sees: a thing behind a solid collider (layer 1) is never focused.
  world.insert(explorer, og.Interactor, { action: "use", range: 4, cone: 1.4, sight: true, sightMask: 1, rule: "centred", aimMode: "entity", eye: { x: 0, y: 1.4, z: 0 } });
  world.insert(explorer, og.OrbitCamera, {
    target: { x: 0, y: 1.6, z: 0 },
    shoulderOffset: { x: 0.4, y: 0.2 },
    distance: 5.5,
    minDistance: 2.5,
    maxDistance: 12,
    azimuth: heading === 0 ? Math.PI : 0,
    polar: 1.32,
    minPolarAngle: 0.6,
    maxPolarAngle: 1.75,
    lookAction: "look",
    rotateSpeed: 1,
    smoothTime: 0.08,
    collide: true,
    hideWithin: 0.8,
    radius: 0.3,
    recoverTime: 0.25,
    collisionMask: 1,
  });
  const cam = world.resource(og.Camera);
  if (cam.ok) {
    cam.value.fov = 58;
    cam.value.near = 0.1;
    cam.value.far = 1000;
  }
}

export const ExplorerTraversal = defineSystem(
  "ExplorerTraversal",
  {
    queries: {
      explorers: {
        all: [Explorer, og.Transform, og.CharacterController, og.OrbitCamera, og.Buoyancy],
        write: [Explorer, og.Transform, og.CharacterController, og.OrbitCamera],
      },
    },
    reads: [og.Water, og.Sea, og.TerrainWater, og.Wind, og.Weather],
    access: { write: [og.Transform, og.AnimationGraph, og.FootLock], resourcesWrite: [og.PointerLock] },
    state: "session",
    value: "playing",
  },
  (q, time, world) => {
    const dt = time.scaledDt;
    const lock = world.resource(og.PointerLock);
    if (lock.ok) lock.value.wanted = og.input.device(world) !== "touch";

    for (const arch of q.archetypes()) {
      for (let i = 0; i < arch.count; i++) {
        const entity = arch.entity(i);
        const exRes = world.get(entity, Explorer);
        const ccRes = world.get(entity, og.CharacterController);
        const orbitRes = world.get(entity, og.OrbitCamera);
        if (!exRes.ok || !ccRes.ok || !orbitRes.ok) continue;
        const ex = { ...exRes.value };
        const cc = ccRes.value;
        const buoy = world.get(entity, og.Buoyancy);
        const under = buoy.ok ? buoy.value.submerged : 0;

        // The stick turned into the ground plane by the camera's azimuth.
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

        ex.swimming = under > (ex.swimming ? SWIM_EXIT : SWIM_ENTER);
        if (cc.grounded || ex.swimming) {
          ex.airTicks = 0;
          ex.gliding = false;
          ex.glideArmed = !ex.swimming && jumpPressed;
        } else {
          ex.airTicks += 1;
          // Holding the launch opens at the apex. Each subsequent press toggles once.
          if (jumpPressed) {
            ex.gliding = !ex.gliding && ex.stamina > 6;
            ex.glideArmed = false;
          } else if (ex.glideArmed && jumpHeld && ex.airTicks > 10 && cc.velocity.y < 1.5) {
            ex.gliding = ex.stamina > 6;
            ex.glideArmed = false;
          }
        }

        if (ex.swimming) {
          ex.sprinting = false;
          ex.stamina = Math.max(0, ex.stamina - EXPLORER_TUNING.swimDrain * dt);
          og.assert.reachable("the explorer swims", { under });
        } else if (ex.gliding) {
          ex.stamina = Math.max(0, ex.stamina - EXPLORER_TUNING.glideDrain * dt);
          if (ex.stamina <= 0) ex.gliding = false;
          ex.sprinting = false;
        } else {
          ex.sprinting = cc.grounded && sprintHeld && len > 0.1 && ex.stamina > 2;
          ex.stamina = ex.sprinting
            ? Math.max(0, ex.stamina - EXPLORER_TUNING.sprintDrain * dt)
            : Math.min(ex.maxStamina, ex.stamina + EXPLORER_TUNING.staminaRegen * dt);
        }

        const speed = ex.gliding ? EXPLORER_TUNING.glideSpeed : ex.sprinting ? EXPLORER_TUNING.sprintSpeed : EXPLORER_TUNING.walkSpeed;
        if (len > 0.1) ex.heading = math.atan2(wx, wz);

        // The glider softens gravity and caps the fall.
        world.set(entity, og.CharacterController, {
          move: { x: wx * speed, y: ex.swimming && jumpHeld ? EXPLORER_TUNING.swimStroke : 0, z: wz * speed },
          stepLength: ex.swimming || len <= 0.1 ? 0 : 1.1 + 0.16 * speed,
          jump: cc.grounded && jumpPressed,
          gravityScale: ex.gliding ? 0.18 : 1.0,
          ...(ex.gliding && cc.velocity.y < -2.2 ? { velocityOp: "setY" as const, velocityArg: { x: 0, y: -2.2, z: 0 } } : {}),
        });
        const at = world.get(entity, og.Transform);
        if (at.ok) world.set(entity, og.Transform, { quaternion: og.anim.turn(at.value.quaternion, ex.heading, dt, 18) });
        // UAL swim poses use the waterline as their origin; the controller
        // stays at the capsule base. Frame the swimmer, not the sinking capsule.
        if (at.ok && (ex.swimming || ex.swimBlend > 0)) {
          const target = orbitRes.value.target;
          if (ex.swimBlend === 0) ex.dryTargetY = target.y;
          ex.swimBlend = ex.swimming ? Math.min(1, ex.swimBlend + dt / 0.24) : Math.max(0, ex.swimBlend - dt / 0.16);
          const water = og.physics.water(world, at.value.position);
          if (!water.ok) throw new Error(water.reason);
          const height = water.value?.depth ?? 0;
          world.set(ex.body, og.Transform, { position: { x: 0, y: height * ex.swimBlend, z: 0 } });
          const y = ex.dryTargetY * (1 - ex.swimBlend) + height * ex.swimBlend;
          world.set(entity, og.OrbitCamera, { target: { ...target, y } });
        }
        const launching = cc.grounded && jumpPressed;
        const airborne = launching || ex.airTicks > 2 || (!cc.grounded && cc.velocity.y > 0);
        const weight = cc.grounded && !launching && !ex.swimming ? 1 : 0;
        world.set(ex.leftFoot, og.FootLock, { weight });
        world.set(ex.rightFoot, og.FootLock, { weight });
        const graph = world.get(ex.body, og.AnimationGraph);
        if (graph.ok) og.anim.setParams(world, ex.body, {
          speed: og.anim.gaitSpeed(graph.value.params[0] ?? 0, cc.velocity, dt, ex.swimming ? 12 : 140, 1),
          mode: ex.swimming ? 2 : airborne ? 1 : 0,
          vertical: launching ? cc.jumpSpeed : cc.velocity.y,
        });
        // How high the glider rides over the ground, by a ray cast straight down onto the island's solid layer.
        const below = at.ok ? og.physics.castRay(world, { origin: at.value.position, direction: { x: 0, y: -1, z: 0 }, maxDistance: 200, filter: { mask: 1 } }) : null;
        ex.clearance = below?.ok && below.value ? below.value.distance : 0;
        if (ex.gliding) og.assert.sometimes(ex.clearance > 4, "the explorer glides high over the ground", { clearance: ex.clearance });
        if (ex.wingEntity !== 0) {
          const s = ex.gliding ? 1 : 0.001;
          world.set(ex.wingEntity, og.Transform, { scale: { x: s, y: s, z: s } });
        }
        world.set(entity, Explorer, ex);
      }
    }
  },
);

export function explorerFacts(world: World) {
  const e = world.find("explorer");
  const t = e !== null ? world.get(e, og.Transform) : null;
  const cc = e !== null ? world.get(e, og.CharacterController) : null;
  const ex = e !== null ? world.get(e, Explorer) : null;
  const round = (v: number) => Math.round(v * 100) / 100;
  return {
    x: t?.ok ? round(t.value.position.x) : 0,
    y: t?.ok ? round(t.value.position.y) : 0,
    z: t?.ok ? round(t.value.position.z) : 0,
    grounded: cc?.ok && cc.value.grounded ? 1 : 0,
    gliding: ex?.ok && ex.value.gliding ? 1 : 0,
    swimming: ex?.ok && ex.value.swimming ? 1 : 0,
    clearance: ex?.ok ? Math.round(ex.value.clearance * 10) / 10 : 0,
    stamina: ex?.ok ? Math.round(ex.value.stamina * 10) / 10 : 0,
  };
}
