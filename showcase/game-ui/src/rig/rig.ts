import { og, math, type Entity, type World } from "@origingame/engine";
import { must } from "../kit-support.ts";
import { KitFraming } from "../kit-framing.ts";
import { readMove } from "./input.ts";

export interface RigCameraOptions {
  readonly height?: number;
  readonly fov?: number;
  readonly distance?: number;
  readonly polar?: number;
  readonly azimuth?: number;
  readonly shoulderX?: number;
  readonly shoulderY?: number;
  readonly eyeHeight?: number;
  readonly offset?: { x: number; y: number; z: number };
  readonly lookOffset?: { x: number; y: number; z: number };
  readonly boundsMin?: { x: number; y: number };
  readonly boundsMax?: { x: number; y: number };
  readonly lookAhead?: number;
}

export interface RigMeta {
  readonly form: "2d" | "2.5d" | "3d";
  readonly view: "side-2d" | "top-down-2d" | "isometric-2.5d" | "third-person-3d" | "first-person-3d";
  readonly is2d: boolean;
  readonly isFirstPerson: boolean;
  readonly usesPointerLock: boolean;
}

export const rigMeta: RigMeta = {
  form: "3d",
  view: "third-person-3d",
  is2d: false,
  isFirstPerson: false,
  usesPointerLock: true,
};

export const rigCameraSystems = [...og.systems.cameras, KitFraming];

export function attachRigCamera(world: World, hero: Entity, opts: RigCameraOptions = {}) {
  const camera = must(world.resource(og.Camera));
  camera.orthographic = false;
  camera.fov = opts.fov ?? 52;
  const collider = must(world.get(hero, og.Collider));
  // Frame the capsule at 30% of the vertical view, rather than placing
  // differently sized heroes at one fixed distance. Course/arena cameras
  // can still request an explicit play-area distance.
  const distance = opts.distance ?? (collider.height + 2 * collider.radius)
    / (2 * math.tan(camera.fov * Math.PI / 360) * 0.3);
  must(world.insert(hero, og.OrbitCamera, {
    target: { x: 0, y: opts.eyeHeight ?? 1.25, z: 0 },
    shoulderOffset: { x: opts.shoulderX ?? 0.55, y: opts.shoulderY ?? 0.15 },
    distance,
    minDistance: 2.2,
    maxDistance: 12,
    azimuth: opts.azimuth ?? 0,
    polar: opts.polar ?? 1.28,
    minPolarAngle: 0.55,
    maxPolarAngle: 1.88,
    lookAction: "kit.look",
    rotateSpeed: 1,
    smoothTime: 0.08,
    collide: true,
    radius: 0.25,
    recoverTime: 0.22,
    collisionMask: 1,
    enabled: true,
  }));
}

export function rigMoveDirection(world: World, hero: Entity) {
  const m = readMove(world);
  const orbit = world.get(hero, og.OrbitCamera);
  const az = orbit.ok ? orbit.value.azimuth : 0;
  const sa = math.sin(az), ca = math.cos(az);
  // Orbit eye sits at +sin(az), +cos(az) behind target, so forward is (-sa, -ca) and right is (ca, -sa).
  const fx = -sa, fz = -ca;
  const rx = ca, rz = -sa;
  let wx = rx * m.x + fx * m.y;
  let wz = rz * m.x + fz * m.y;
  const len = math.sqrt(wx * wx + wz * wz);
  if (len > 1) { wx /= len; wz /= len; }
  return { x: wx, y: 0, z: wz };
}

export function rigAimDirection(
  world: World,
  hero: Entity,
  origin: { x: number; y: number; z: number },
  fallback: { x: number; y: number; z: number },
) {
  const orbit = world.get(hero, og.OrbitCamera);
  if (!orbit.ok) {
    const fLen = math.sqrt(fallback.x * fallback.x + fallback.y * fallback.y + fallback.z * fallback.z) || 1;
    const dir = { x: fallback.x / fLen, y: fallback.y / fLen, z: fallback.z / fLen };
    return {
      dir,
      aimPoint: { x: origin.x + dir.x * 24, y: origin.y + dir.y * 24, z: origin.z + dir.z * 24 },
      fromPointer: false,
      centeredReticle: true,
    };
  }
  const sa = math.sin(orbit.value.azimuth), ca = math.cos(orbit.value.azimuth);
  const sp = math.sin(orbit.value.polar), cp = math.cos(orbit.value.polar);
  // Camera looks from eye towards lookPoint along (-sp*sa, -cp, -sp*ca).
  const camFwd = { x: -sp * sa, y: -cp, z: -sp * ca };
  const cam = must(world.resource(og.Camera));
  const eye = cam.position;
  const maxDist = 40;
  const hit = og.physics.castRay(world, {
    origin: eye,
    direction: camFwd,
    maxDistance: maxDist,
    solid: true,
    filter: { mask: 1, includeSensors: false, exclude: hero },
  });
  const dist = hit.ok && hit.value && hit.value.distance > 1.5 ? hit.value.distance : 24;
  const aimPoint = {
    x: eye.x + camFwd.x * dist,
    y: eye.y + camFwd.y * dist,
    z: eye.z + camFwd.z * dist,
  };
  const dx = aimPoint.x - origin.x;
  const dy = aimPoint.y - origin.y;
  const dz = aimPoint.z - origin.z;
  const len = math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
  return {
    dir: { x: dx / len, y: dy / len, z: dz / len },
    aimPoint,
    fromPointer: false,
    centeredReticle: true,
  };
}

export function rigSetAimLead(_world: World, _hero: Entity, _x: number, _y: number, _z: number) {}

export function rigSetCameraEnabled(world: World, hero: Entity, enabled: boolean) {
  if (world.has(hero, og.OrbitCamera)) {
    must(world.set(hero, og.OrbitCamera, { enabled }));
  }
}

export function rigUpdatePointerLock(world: World, uiOpen = false) {
  const lock = world.resource(og.PointerLock);
  if (!lock.ok) return;
  // Arm pointer lock while playing on desktop so the very first canvas click
  // engages lock (PointerLockMachine requests on press only when already armed),
  // and release cleanly whenever touch input is active or a modal UI panel opens.
  const want = !uiOpen && og.input.device(world) !== "touch";
  if (lock.value.wanted !== want) lock.value.wanted = want;
}
