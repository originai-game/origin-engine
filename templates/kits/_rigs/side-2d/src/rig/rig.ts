import { og, type Entity, type World } from "@origingame/engine";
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
  form: "2d",
  view: "side-2d",
  is2d: true,
  isFirstPerson: false,
  usesPointerLock: false,
};

export const rigCameraSystems = [...og.systems.cameras, KitFraming];

export function attachRigCamera(world: World, hero: Entity, opts: RigCameraOptions = {}) {
  const camera = must(world.resource(og.Camera));
  camera.orthographic = true;
  camera.height = opts.height ?? 11;
  camera.position = { x: 0, y: 1.5, z: 20 };
  camera.lookAt({ x: 0, y: 1.5, z: 0 });
  must(world.insert(hero, og.Follow2D, {
    offset: { x: 0, y: 1.4 },
    deadZone: { x: 1.1, y: 0.9 },
    smoothTime: 0.14,
    smoothTimeY: 0.2,
    lookAhead: opts.lookAhead ?? 1.8,
    lookAheadMax: { x: 2.2, y: 0.4 },
    lookAheadSmoothing: 0.25,
    clamp: opts.boundsMin !== undefined && opts.boundsMax !== undefined,
    ...(opts.boundsMin ? { boundsMin: opts.boundsMin } : {}),
    ...(opts.boundsMax ? { boundsMax: opts.boundsMax } : {}),
  }));
}

export function rigMoveDirection(world: World, _hero: Entity) {
  const m = readMove(world);
  return { x: Math.max(-1, Math.min(1, m.x)), y: 0, z: 0 };
}

export function rigAimDirection(
  _world: World,
  _hero: Entity,
  origin: { x: number; y: number; z: number },
  fallback: { x: number; y: number; z: number },
) {
  const sx = fallback.x < 0 ? -1 : 1;
  const dir = { x: sx, y: 0, z: 0 };
  return {
    dir,
    aimPoint: { x: origin.x + sx * 8, y: origin.y, z: origin.z },
    fromPointer: false,
    centeredReticle: false,
  };
}

export function rigSetAimLead(world: World, hero: Entity, x: number, y: number, _z: number) {
  if (world.has(hero, og.Follow2D)) must(world.set(hero, og.Follow2D, { focusOffset: { x, y } }));
}

export function rigSetCameraEnabled(_world: World, _hero: Entity, _enabled: boolean) {}

export function rigUpdatePointerLock(_world: World, _uiOpen = false) {}
