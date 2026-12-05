// og.rig (IDL `rig`): a hero played from one of the five creation views. One
// table of numbers per view, one implementation: og.rig.attach puts the
// view's camera controller (og.Follow2D, og.FollowCamera, og.OrbitCamera,
// og.FirstPersonCamera) on the hero, og.rig.defineInput defines `rig.move`
// and `rig.look`, and og.rig.move and og.rig.aim read them for the view the
// caller names. All rig state is in those components, so saves, restores and
// replays carry it.
//
// og.systems.rig is og.systems.cameras then og.viewportFit, which keeps a 4:3
// play area across on narrow viewports; og.systems.viewportFit is that system
// alone, for a game without a rig.
//
// Every number that reaches the world comes from + - * /, sqrt and the
// engine's own sin, cos, tan and atan2 (math.ts), which every host rounds
// alike.

import type { Entity, RigView, Vector3, World } from "@origingame/engine";
import { math } from "../math.ts";
import { calls, defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";
import { cameras } from "./cameras.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const Camera = T.Camera!;
const Collider = T.Collider!;
const Input = T.Input!;
const PointerLock = T.PointerLock!;
const Follow2D = T.Follow2D!;
const FollowCamera = T.FollowCamera!;
const OrbitCamera = T.OrbitCamera!;
const FirstPersonCamera = T.FirstPersonCamera!;

type W = { readonly id: number };
type V2 = { x: number; y: number };
type V3 = { x: number; y: number; z: number };
type Got<V> = { ok: true; value: V } | { ok: false; reason: string };
type Done = { ok: true; value: undefined } | { ok: false; reason: string };

interface RigInfo {
  form: "2d" | "2.5d" | "3d";
  is2d: boolean;
  firstPerson: boolean;
  pointerLock: boolean;
}

interface RigDesc {
  view: RigView;
  height?: number;
  fov?: number;
  distance?: number;
  polar?: number;
  azimuth?: number;
  shoulder?: V2;
  eyeHeight?: number;
  offset?: V3;
  lookOffset?: V3;
  boundsMin?: V2;
  boundsMax?: V2;
  lookAhead?: number;
}

interface RigAim {
  dir: V3;
  aimPoint: V3;
  fromPointer: boolean;
  centeredReticle: boolean;
}

interface CameraHandle {
  position: V3;
  fov: number;
  zoom: number;
  orthographic: boolean;
  height: number;
  lookAt(target: V3): void;
  screenToRay(x: number, y: number): { origin: V3; direction: V3 };
}

interface InputHandle {
  pointer: V2;
  pointerInside: boolean;
}

const INFO: Readonly<Record<RigView, RigInfo>> = Object.freeze({
  "side-2d": { form: "2d", is2d: true, firstPerson: false, pointerLock: false },
  "top-down-2d": { form: "2d", is2d: true, firstPerson: false, pointerLock: false },
  "isometric-2.5d": { form: "2.5d", is2d: false, firstPerson: false, pointerLock: false },
  "third-person-3d": { form: "3d", is2d: false, firstPerson: false, pointerLock: true },
  "first-person-3d": { form: "3d", is2d: false, firstPerson: true, pointerLock: true },
});

function get<V>(world: World, e: Entity, token: Token): Got<V> {
  return (world.get as (e: Entity, t: Token) => Got<V>)(e, token);
}

function set(world: World, op: string, e: Entity, token: Token, value: object): void {
  const r = (world.set as (e: Entity, t: Token, v: object) => Got<unknown>)(e, token, value);
  if (!r.ok) throw new Error(`og.rig.${op}: ${r.reason}`);
}

function has(world: World, e: Entity, token: Token): boolean {
  return (world.has as (e: Entity, t: Token) => boolean)(e, token);
}

function resource<V>(world: World, token: Token): Got<V> {
  return (world.resource as unknown as (t: Token) => Got<V>)(token);
}

const actionVector = (world: World, name: string) => calls.input.actionVector(world as unknown as W, name) as V2;

/** `dir` and the point `reach` along it from `origin`. */
function along(dir: V3, reach: number, origin: V3): { dir: V3; aimPoint: V3 } {
  return { dir, aimPoint: { x: origin.x + dir.x * reach, y: origin.y + dir.y * reach, z: origin.z + dir.z * reach } };
}

/** `dir` and the point `reach` along it from `origin` on the view's plane (x-y in 2D, x-z on the ground). */
function onPlane(dir: V3, reach: number, origin: V3, flat: boolean): { dir: V3; aimPoint: V3 } {
  return {
    dir,
    aimPoint: flat
      ? { x: origin.x + dir.x * reach, y: origin.y + dir.y * reach, z: origin.z }
      : { x: origin.x + dir.x * reach, y: origin.y, z: origin.z + dir.z * reach },
  };
}

export function info(view: RigView): RigInfo {
  const i = INFO[view];
  if (!i) throw new Error(`og.rig.info: '${view}' is not a view (side-2d, top-down-2d, isometric-2.5d, third-person-3d, first-person-3d)`);
  return { ...i };
}

export function attach(world: World, hero: Entity, desc: RigDesc): Done {
  const view = desc.view;
  if (!INFO[view]) return { ok: false, reason: `og.rig.attach: '${view}' is not a view (side-2d, top-down-2d, isometric-2.5d, third-person-3d, first-person-3d)` };
  const cam = resource<CameraHandle>(world, Camera);
  if (!cam.ok) return { ok: false, reason: `og.rig.attach: ${cam.reason}` };
  const camera = cam.value;
  const insert = (token: Token, value: object): Got<unknown> =>
    (world.insert as (e: Entity, t: Token, v: object) => Got<unknown>)(hero, token, value);
  const bounds = {
    clamp: desc.boundsMin !== undefined && desc.boundsMax !== undefined,
    ...(desc.boundsMin ? { boundsMin: desc.boundsMin } : {}),
    ...(desc.boundsMax ? { boundsMax: desc.boundsMax } : {}),
  };
  let put: Got<unknown>;
  if (view === "side-2d") {
    camera.orthographic = true;
    camera.height = desc.height ?? 11;
    camera.position = { x: 0, y: 1.5, z: 20 };
    camera.lookAt({ x: 0, y: 1.5, z: 0 });
    put = insert(Follow2D, {
      offset: { x: 0, y: 1.4 },
      deadZone: { x: 1.1, y: 0.9 },
      smoothTime: 0.14,
      smoothTimeY: 0.2,
      lookAhead: desc.lookAhead ?? 1.8,
      lookAheadMax: { x: 2.2, y: 0.4 },
      lookAheadSmoothing: 0.25,
      ...bounds,
    });
  } else if (view === "top-down-2d") {
    camera.orthographic = true;
    camera.height = desc.height ?? 14;
    camera.position = { x: 0, y: 0, z: 20 };
    camera.lookAt({ x: 0, y: 0, z: 0 });
    put = insert(Follow2D, { smoothTime: 0.14, smoothTimeY: 0.14, ...bounds });
  } else if (view === "isometric-2.5d") {
    camera.orthographic = false;
    camera.fov = desc.fov ?? 36;
    put = insert(FollowCamera, {
      offset: desc.offset ?? { x: 0, y: 15, z: 12 },
      lookOffset: desc.lookOffset ?? { x: 0, y: 0.6, z: 0 },
      smoothTime: 0.12,
    });
  } else if (view === "third-person-3d") {
    camera.orthographic = false;
    camera.fov = desc.fov ?? 52;
    let distance = desc.distance;
    if (distance === undefined) {
      const collider = get<{ height: number; radius: number }>(world, hero, Collider);
      if (!collider.ok) return { ok: false, reason: `og.rig.attach: third-person-3d frames the hero's og.Collider when no distance is given: ${collider.reason}` };
      // The capsule fills 30% of the view's height, whatever the hero's size.
      distance = (collider.value.height + 2 * collider.value.radius) / (2 * math.tan(camera.fov * Math.PI / 360) * 0.3);
    }
    put = insert(OrbitCamera, {
      target: { x: 0, y: desc.eyeHeight ?? 1.25, z: 0 },
      shoulderOffset: desc.shoulder ?? { x: 0.55, y: 0.15 },
      distance,
      minDistance: 2.2,
      maxDistance: 12,
      azimuth: desc.azimuth ?? 0,
      polar: desc.polar ?? 1.28,
      minPolarAngle: 0.55,
      maxPolarAngle: 1.88,
      lookAction: "rig.look",
      rotateSpeed: 1,
      smoothTime: 0.08,
      collide: true,
      radius: 0.25,
      recoverTime: 0.22,
      collisionMask: 1,
      enabled: true,
    });
  } else {
    camera.orthographic = false;
    camera.fov = desc.fov ?? 72;
    put = insert(FirstPersonCamera, {
      eyeOffset: { x: 0, y: desc.eyeHeight ?? 1.45, z: 0 },
      lookAction: "rig.look",
      yaw: desc.azimuth ?? 0,
      pitch: 0,
      minPitch: -1.3,
      maxPitch: 1.3,
      sensitivity: 0.003,
      syncBodyYaw: true,
      enabled: true,
    });
  }
  if (!put.ok) return { ok: false, reason: `og.rig.attach: ${put.reason}` };
  return { ok: true, value: undefined };
}

const MOVE = {
  name: "rig.move",
  label: "Move",
  kind: "axis2",
  bindings: [
    { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" },
    { control: "pad.leftXY" },
    { control: "pad.dpad" },
  ],
};

// Up-positive look across mouse.xy (-movementY), pad.rightXY, the arrows and
// a touch look pad: og.OrbitCamera adds look.y to polar and
// og.FirstPersonCamera to pitch, so both tilt up alike.
const TURN_BINDINGS = [
  { control: "mouse.xy", scale: 1 },
  { control: "pad.rightXY", scale: 12 },
  { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", scale: 10 },
];

const AIM_BINDINGS = [
  { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" },
  { control: "pad.rightXY" },
];

export function defineInput(world: World, view: RigView): Done {
  if (!INFO[view]) return { ok: false, reason: `og.rig.defineInput: '${view}' is not a view` };
  const define = (desc: object) => calls.input.defineAction(world as unknown as W, desc as never) as Done;
  if (view === "side-2d") {
    return define({
      ...MOVE,
      bindings: [
        MOVE.bindings[0],
        { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" },
        ...MOVE.bindings.slice(1),
      ],
    });
  }
  const moved = define(MOVE);
  if (!moved.ok) return moved;
  if (view === "third-person-3d") return define({ name: "rig.look", label: "Camera Look", kind: "axis2", bindings: TURN_BINDINGS });
  if (view === "first-person-3d") return define({ name: "rig.look", label: "Look", kind: "axis2", bindings: TURN_BINDINGS });
  return define({ name: "rig.look", label: "Aim", kind: "axis2", bindings: AIM_BINDINGS });
}

/** World right and forward on the ground for a heading: the camera sits at +sin, +cos behind what it looks at. */
function headingMove(m: V2, heading: number): V3 {
  const s = math.sin(heading), c = math.cos(heading);
  const fx = -s, fz = -c;
  const rx = c, rz = -s;
  let wx = rx * m.x + fx * m.y;
  let wz = rz * m.x + fz * m.y;
  const len = math.sqrt(wx * wx + wz * wz);
  if (len > 1) {
    wx /= len;
    wz /= len;
  }
  return { x: wx, y: 0, z: wz };
}

function move_(world: World, hero: Entity, view: RigView): V3 {
  const m = actionVector(world, "rig.move");
  if (view === "side-2d") return { x: Math.max(-1, Math.min(1, m.x)), y: 0, z: 0 };
  if (view === "top-down-2d") {
    const len = math.sqrt(m.x * m.x + m.y * m.y);
    if (len > 1) return { x: m.x / len, y: m.y / len, z: 0 };
    return { x: m.x, y: m.y, z: 0 };
  }
  if (view === "isometric-2.5d") {
    const len = math.sqrt(m.x * m.x + m.y * m.y);
    const scale = len > 1 ? 1 / len : 1;
    return { x: m.x * scale, y: 0, z: -m.y * scale };
  }
  if (view === "third-person-3d") {
    const orbit = get<{ azimuth: number }>(world, hero, OrbitCamera);
    return headingMove(m, orbit.ok ? orbit.value.azimuth : 0);
  }
  const fp = get<{ yaw: number }>(world, hero, FirstPersonCamera);
  return headingMove(m, fp.ok ? fp.value.yaw : 0);
}

/** The pointer's ray met with the plane through `origin` across `axis` (z for 2D, y for the ground), or null. */
function pointerOnPlane(world: World, origin: V3, axis: "y" | "z"): V3 | null {
  const input = resource<InputHandle>(world, Input);
  if (!input.ok) throw new Error(`og.rig.aim: ${input.reason}`);
  if (calls.input.device(world as unknown as W) !== "keyboardMouse" || !input.value.pointerInside) return null;
  const cam = resource<CameraHandle>(world, Camera);
  if (!cam.ok) throw new Error(`og.rig.aim: ${cam.reason}`);
  const ray = cam.value.screenToRay(input.value.pointer.x, input.value.pointer.y);
  if (Math.abs(ray.direction[axis]) <= 0.001) return null;
  const dist = (origin[axis] - ray.origin[axis]) / ray.direction[axis];
  if (dist <= 0) return null;
  return {
    x: ray.origin.x + ray.direction.x * dist,
    y: axis === "z" ? ray.origin.y + ray.direction.y * dist : origin.y,
    z: axis === "y" ? ray.origin.z + ray.direction.z * dist : origin.z,
  };
}

function centred(origin: V3, fallback: V3): RigAim {
  const fLen = math.sqrt(fallback.x * fallback.x + fallback.y * fallback.y + fallback.z * fallback.z) || 1;
  const dir = { x: fallback.x / fLen, y: fallback.y / fLen, z: fallback.z / fLen };
  return { ...along(dir, 24, origin), fromPointer: false, centeredReticle: true };
}

export function aim(world: World, hero: Entity, view: RigView, origin: V3, fallback: V3): RigAim {
  if (view === "side-2d") {
    const sx = fallback.x < 0 ? -1 : 1;
    return { dir: { x: sx, y: 0, z: 0 }, aimPoint: { x: origin.x + sx * 8, y: origin.y, z: origin.z }, fromPointer: false, centeredReticle: false };
  }
  if (view === "top-down-2d" || view === "isometric-2.5d") {
    const flat = view === "top-down-2d";
    const reach = flat ? 8 : 10;
    const look = actionVector(world, "rig.look");
    const lookLen = math.sqrt(look.x * look.x + look.y * look.y);
    if (lookLen > 0.15) {
      const dir = flat ? { x: look.x / lookLen, y: look.y / lookLen, z: 0 } : { x: look.x / lookLen, y: 0, z: -look.y / lookLen };
      return { ...onPlane(dir, reach, origin, flat), fromPointer: false, centeredReticle: false };
    }
    const p = pointerOnPlane(world, origin, flat ? "z" : "y");
    if (p) {
      const dx = p.x - origin.x;
      const d2 = flat ? p.y - origin.y : p.z - origin.z;
      const len = math.sqrt(dx * dx + d2 * d2);
      if (len > 0.05) {
        return {
          dir: flat ? { x: dx / len, y: d2 / len, z: 0 } : { x: dx / len, y: 0, z: d2 / len },
          aimPoint: p,
          fromPointer: true,
          centeredReticle: false,
        };
      }
    }
    const f2 = flat ? fallback.y : fallback.z;
    const fLen = math.sqrt(fallback.x * fallback.x + f2 * f2) || 1;
    const dir = flat ? { x: fallback.x / fLen, y: fallback.y / fLen, z: 0 } : { x: fallback.x / fLen, y: 0, z: fallback.z / fLen };
    return { ...onPlane(dir, reach, origin, flat), fromPointer: false, centeredReticle: false };
  }
  if (view === "third-person-3d") {
    const orbit = get<{ azimuth: number; polar: number }>(world, hero, OrbitCamera);
    if (!orbit.ok) return centred(origin, fallback);
    const sa = math.sin(orbit.value.azimuth), ca = math.cos(orbit.value.azimuth);
    const sp = math.sin(orbit.value.polar), cp = math.cos(orbit.value.polar);
    // The camera looks from its eye towards the orbited point along (-sp*sa, -cp, -sp*ca).
    const camFwd = { x: -sp * sa, y: -cp, z: -sp * ca };
    const cam = resource<CameraHandle>(world, Camera);
    if (!cam.ok) throw new Error(`og.rig.aim: ${cam.reason}`);
    const eye = cam.value.position;
    const hit = calls.physics.castRay(world as unknown as W, {
      origin: eye,
      direction: camFwd,
      maxDistance: 40,
      solid: true,
      filter: { mask: 1, includeSensors: false, exclude: hero },
    } as never) as Got<{ distance: number } | null>;
    const dist = hit.ok && hit.value && hit.value.distance > 1.5 ? hit.value.distance : 24;
    const aimPoint = { x: eye.x + camFwd.x * dist, y: eye.y + camFwd.y * dist, z: eye.z + camFwd.z * dist };
    const dx = aimPoint.x - origin.x;
    const dy = aimPoint.y - origin.y;
    const dz = aimPoint.z - origin.z;
    const len = math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
    return { dir: { x: dx / len, y: dy / len, z: dz / len }, aimPoint, fromPointer: false, centeredReticle: true };
  }
  const fp = get<{ yaw: number; pitch: number }>(world, hero, FirstPersonCamera);
  if (!fp.ok) return centred(origin, fallback);
  const sy = math.sin(fp.value.yaw), cy = math.cos(fp.value.yaw);
  const sp = math.sin(fp.value.pitch), cp = math.cos(fp.value.pitch);
  return { ...along({ x: -sy * cp, y: sp, z: -cy * cp }, 24, origin), fromPointer: false, centeredReticle: true };
}

export function setAimLead(world: World, hero: Entity, view: RigView, lead: Vector3): void {
  if (view === "side-2d" || view === "top-down-2d") {
    if (has(world, hero, Follow2D)) set(world, "setAimLead", hero, Follow2D, { focusOffset: { x: lead.x, y: lead.y } });
  } else if (view === "isometric-2.5d") {
    if (has(world, hero, FollowCamera)) set(world, "setAimLead", hero, FollowCamera, { focusOffset: { x: lead.x, y: lead.y, z: lead.z } });
  }
}

export function setEnabled(world: World, hero: Entity, view: RigView, enabled: boolean): void {
  if (view === "third-person-3d") {
    if (has(world, hero, OrbitCamera)) set(world, "setEnabled", hero, OrbitCamera, { enabled });
  } else if (view === "first-person-3d") {
    if (has(world, hero, FirstPersonCamera)) set(world, "setEnabled", hero, FirstPersonCamera, { enabled });
  }
}

export function pointerLock(world: World, view: RigView, uiOpen: boolean): void {
  if (!INFO[view].pointerLock) return;
  const lock = resource<{ wanted: boolean }>(world, PointerLock);
  if (!lock.ok) return;
  // Armed while playing on a desktop, so the first click on the canvas
  // captures the mouse (PointerLockMachine asks on a press only when armed);
  // released for touch and while a UI panel is open.
  const want = !uiOpen && calls.input.device(world as unknown as W) !== "touch";
  if (lock.value.wanted !== want) lock.value.wanted = want;
}

export const rigModule = Object.freeze({ info, attach, defineInput, move: move_, aim, setAimLead, setEnabled, pointerLock });

// og.viewportFit: keep at least a 4:3 play area across on portrait screens.
// An orthographic camera zooms out fully; a perspective one only as far as
// its vertical field of view reaching 75°, and never under 0.72.
const MAX_PERSP_VFOV_RAD = (75 * Math.PI) / 360;
const MIN_PERSP_ZOOM = 0.72;
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

export const viewportFitSystem = defineSystem(
  "og.viewportFit",
  { writes: [Camera] },
  (_q: unknown, _time: unknown, world: World) => {
    const viewport = calls.ui.viewport(world as unknown as W) as { width: number; height: number };
    const aspect = viewport.width / Math.max(1, viewport.height);
    const ratio = aspect / (4 / 3);
    const cam = resource<CameraHandle>(world, Camera);
    if (!cam.ok) throw new Error(`og.viewportFit: ${cam.reason}`);
    const camera = cam.value;
    if (camera.orthographic) {
      camera.zoom = Math.min(1, ratio);
      return;
    }
    if (ratio >= 1) {
      camera.zoom = 1;
      return;
    }
    const halfFov = (clamp(camera.fov, 10, 120) * Math.PI) / 360;
    const fovFloor = math.tan(halfFov) / math.tan(MAX_PERSP_VFOV_RAD);
    const minZoom = Math.min(1, Math.max(MIN_PERSP_ZOOM, fovFloor));
    camera.zoom = clamp(ratio, minZoom, 1);
  },
);

/** og.systems.viewportFit. */
export const viewportFit: readonly SystemToken[] = Object.freeze([viewportFitSystem]);

/** og.systems.rig: the camera controllers, then og.viewportFit. */
export const rig: readonly SystemToken[] = Object.freeze([...cameras, viewportFitSystem]);
