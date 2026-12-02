import { og, math, type Entity, type World } from "@origingame/engine";
import { must } from "../kit-support.ts";
import { KitFraming } from "../kit-framing.ts";
import { readLook, readMove } from "./input.ts";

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
  form: "2.5d",
  view: "isometric-2.5d",
  is2d: false,
  isFirstPerson: false,
  usesPointerLock: false,
};

export const rigCameraSystems = [...og.systems.cameras, KitFraming];

export function attachRigCamera(world: World, hero: Entity, opts: RigCameraOptions = {}) {
  const camera = must(world.resource(og.Camera));
  camera.orthographic = false;
  camera.fov = opts.fov ?? 36;
  must(world.insert(hero, og.FollowCamera, {
    offset: opts.offset ?? { x: 0, y: 15, z: 12 },
    lookOffset: opts.lookOffset ?? { x: 0, y: 0.6, z: 0 },
    smoothTime: 0.12,
  }));
}

export function rigMoveDirection(world: World, _hero: Entity) {
  const m = readMove(world);
  const len = math.sqrt(m.x * m.x + m.y * m.y);
  const scale = len > 1 ? 1 / len : 1;
  return { x: m.x * scale, y: 0, z: -m.y * scale };
}

export function rigAimDirection(
  world: World,
  _hero: Entity,
  origin: { x: number; y: number; z: number },
  fallback: { x: number; y: number; z: number },
) {
  const look = readLook(world);
  const lookLen = math.sqrt(look.x * look.x + look.y * look.y);
  if (lookLen > 0.15) {
    const dir = { x: look.x / lookLen, y: 0, z: -look.y / lookLen };
    return {
      dir,
      aimPoint: { x: origin.x + dir.x * 10, y: origin.y, z: origin.z + dir.z * 10 },
      fromPointer: false,
      centeredReticle: false,
    };
  }
  const input = must(world.resource(og.Input));
  if (og.input.device(world) === "keyboardMouse" && input.pointerInside) {
    const ray = must(world.resource(og.Camera)).screenToRay(input.pointer.x, input.pointer.y);
    if (Math.abs(ray.direction.y) > 0.001) {
      const dist = (origin.y - ray.origin.y) / ray.direction.y;
      if (dist > 0) {
        const px = ray.origin.x + ray.direction.x * dist;
        const pz = ray.origin.z + ray.direction.z * dist;
        const dx = px - origin.x;
        const dz = pz - origin.z;
        const len = math.sqrt(dx * dx + dz * dz);
        if (len > 0.05) {
          return {
            dir: { x: dx / len, y: 0, z: dz / len },
            aimPoint: { x: px, y: origin.y, z: pz },
            fromPointer: true,
            centeredReticle: false,
          };
        }
      }
    }
  }
  const fLen = math.sqrt(fallback.x * fallback.x + fallback.z * fallback.z) || 1;
  const dir = { x: fallback.x / fLen, y: 0, z: fallback.z / fLen };
  return {
    dir,
    aimPoint: { x: origin.x + dir.x * 10, y: origin.y, z: origin.z + dir.z * 10 },
    fromPointer: false,
    centeredReticle: false,
  };
}

export function rigSetAimLead(world: World, hero: Entity, x: number, y: number, z: number) {
  if (world.has(hero, og.FollowCamera)) must(world.set(hero, og.FollowCamera, { focusOffset: { x, y, z } }));
}

export function rigSetCameraEnabled(_world: World, _hero: Entity, _enabled: boolean) {}

export function rigUpdatePointerLock(_world: World, _uiOpen = false) {}
