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
  form: "2d",
  view: "top-down-2d",
  is2d: true,
  isFirstPerson: false,
  usesPointerLock: false,
};

export const rigCameraSystems = [...og.systems.cameras, KitFraming];

export function attachRigCamera(world: World, hero: Entity, opts: RigCameraOptions = {}) {
  const camera = must(world.resource(og.Camera));
  camera.orthographic = true;
  camera.height = opts.height ?? 14;
  camera.position = { x: 0, y: 0, z: 20 };
  camera.lookAt({ x: 0, y: 0, z: 0 });
  must(world.insert(hero, og.Follow2D, {
    smoothTime: 0.14,
    smoothTimeY: 0.14,
    clamp: opts.boundsMin !== undefined && opts.boundsMax !== undefined,
    ...(opts.boundsMin ? { boundsMin: opts.boundsMin } : {}),
    ...(opts.boundsMax ? { boundsMax: opts.boundsMax } : {}),
  }));
}

export function rigMoveDirection(world: World, _hero: Entity) {
  const m = readMove(world);
  const len = math.sqrt(m.x * m.x + m.y * m.y);
  if (len > 1) return { x: m.x / len, y: m.y / len, z: 0 };
  return { x: m.x, y: m.y, z: 0 };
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
    const dir = { x: look.x / lookLen, y: look.y / lookLen, z: 0 };
    return {
      dir,
      aimPoint: { x: origin.x + dir.x * 8, y: origin.y + dir.y * 8, z: origin.z },
      fromPointer: false,
      centeredReticle: false,
    };
  }
  const input = must(world.resource(og.Input));
  if (og.input.device(world) === "keyboardMouse" && input.pointerInside) {
    const ray = must(world.resource(og.Camera)).screenToRay(input.pointer.x, input.pointer.y);
    if (Math.abs(ray.direction.z) > 0.001) {
      const dist = (origin.z - ray.origin.z) / ray.direction.z;
      if (dist > 0) {
        const px = ray.origin.x + ray.direction.x * dist;
        const py = ray.origin.y + ray.direction.y * dist;
        const dx = px - origin.x;
        const dy = py - origin.y;
        const len = math.sqrt(dx * dx + dy * dy);
        if (len > 0.05) {
          return {
            dir: { x: dx / len, y: dy / len, z: 0 },
            aimPoint: { x: px, y: py, z: origin.z },
            fromPointer: true,
            centeredReticle: false,
          };
        }
      }
    }
  }
  const fLen = math.sqrt(fallback.x * fallback.x + fallback.y * fallback.y) || 1;
  const dir = { x: fallback.x / fLen, y: fallback.y / fLen, z: 0 };
  return {
    dir,
    aimPoint: { x: origin.x + dir.x * 8, y: origin.y + dir.y * 8, z: origin.z },
    fromPointer: false,
    centeredReticle: false,
  };
}

export function rigSetAimLead(world: World, hero: Entity, x: number, y: number, _z: number) {
  if (world.has(hero, og.Follow2D)) must(world.set(hero, og.Follow2D, { focusOffset: { x, y } }));
}

export function rigSetCameraEnabled(_world: World, _hero: Entity, _enabled: boolean) {}

export function rigUpdatePointerLock(_world: World, _uiOpen = false) {}
