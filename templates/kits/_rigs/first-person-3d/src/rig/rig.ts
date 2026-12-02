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
  view: "first-person-3d",
  is2d: false,
  isFirstPerson: true,
  usesPointerLock: true,
};

export const rigCameraSystems = [...og.systems.cameras, KitFraming];

export function attachRigCamera(world: World, hero: Entity, opts: RigCameraOptions = {}) {
  const camera = must(world.resource(og.Camera));
  camera.orthographic = false;
  camera.fov = opts.fov ?? 72;
  must(world.insert(hero, og.FirstPersonCamera, {
    eyeOffset: { x: 0, y: opts.eyeHeight ?? 1.45, z: 0 },
    lookAction: "kit.look",
    yaw: opts.azimuth ?? 0,
    pitch: 0,
    minPitch: -1.3,
    maxPitch: 1.3,
    sensitivity: 0.003,
    syncBodyYaw: true,
    enabled: true,
  }));
}

export function rigMoveDirection(world: World, hero: Entity) {
  const m = readMove(world);
  const fp = world.get(hero, og.FirstPersonCamera);
  const yaw = fp.ok ? fp.value.yaw : 0;
  const sy = math.sin(yaw), cy = math.cos(yaw);
  const fx = -sy, fz = -cy;
  const rx = cy, rz = -sy;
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
  const fp = world.get(hero, og.FirstPersonCamera);
  if (!fp.ok) {
    const fLen = math.sqrt(fallback.x * fallback.x + fallback.y * fallback.y + fallback.z * fallback.z) || 1;
    const dir = { x: fallback.x / fLen, y: fallback.y / fLen, z: fallback.z / fLen };
    return {
      dir,
      aimPoint: { x: origin.x + dir.x * 24, y: origin.y + dir.y * 24, z: origin.z + dir.z * 24 },
      fromPointer: false,
      centeredReticle: true,
    };
  }
  const sy = math.sin(fp.value.yaw), cy = math.cos(fp.value.yaw);
  const sp = math.sin(fp.value.pitch), cp = math.cos(fp.value.pitch);
  const dir = { x: -sy * cp, y: sp, z: -cy * cp };
  return {
    dir,
    aimPoint: { x: origin.x + dir.x * 24, y: origin.y + dir.y * 24, z: origin.z + dir.z * 24 },
    fromPointer: false,
    centeredReticle: true,
  };
}

export function rigSetAimLead(_world: World, _hero: Entity, _x: number, _y: number, _z: number) {}

export function rigSetCameraEnabled(world: World, hero: Entity, enabled: boolean) {
  if (world.has(hero, og.FirstPersonCamera)) {
    must(world.set(hero, og.FirstPersonCamera, { enabled }));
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
