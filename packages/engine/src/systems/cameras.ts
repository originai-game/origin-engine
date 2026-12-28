// The camera controllers of og.systems.cameras (IDL `camera`: og.OrbitCamera,
// og.FollowCamera, og.Follow2D, og.FirstPersonCamera, og.PanCamera,
// og.FramingCamera). They are game-level systems the engine ships in
// TypeScript: a game lists them in GameDesc.systems, so the schedule shows
// them and nothing moves the camera unless the game asked. Each drives
// og.Camera (or poses its `vcam`'s og.VirtualCamera when set, so og.CameraBrain
// blends it) from the first entity in query order that carries its component.
// The ones that follow an entity run in the late phase, after og.physics, so
// they place the camera at the tick's final pose; og.panCamera, which follows
// only input, runs with the update systems.
//
// The engine's og.camera system (Rust, after the late systems) adds what
// needs more than one query: og.CameraRail, og.CameraZone (on the frame),
// og.VirtualCamera / og.CameraBrain, and the decay of shake, punch and kick.
//
// og.Camera, the shots and the controllers' own fields are this machine's view
// and stay out of the world hash. What they write of the world is not:
// `syncBodyYaw` turns the body, and a `vcam` with no og.VirtualCamera is posed
// by its og.Transform. So every number here comes from + - * / and sqrt, which
// JavaScript engines round identically: angles go through `sincos` (math.ts),
// never Math.sin, and rotations through og.transform.lookAt /
// og.transform.face, which the engine computes.

import type { Entity, World } from "@origingame/engine";
import { sincos } from "../math.ts";
import { calls, defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const Transform = T.Transform!;
const Input = T.Input!;
const Camera = T.Camera!;
const VirtualCamera = T.VirtualCamera!;
const OrbitCamera = T.OrbitCamera!;
const FollowCamera = T.FollowCamera!;
const Follow2D = T.Follow2D!;
const FirstPersonCamera = T.FirstPersonCamera!;
const PanCamera = T.PanCamera!;
const FramingCamera = T.FramingCamera!;

const PI = 3.141592653589793;
const TAU = 2 * PI;
const DEG = PI / 180;
const LOOK_SCALE = 0.003;
const CANONICAL_VIEWPORT_HEIGHT = 720;

const clamp = (v: number, lo: number, hi: number) => (v < lo ? lo : v > hi ? hi : v);
/** The fraction of the gap a smoothed follower closes in one tick. */
const ease = (dt: number, smoothTime: number) => (smoothTime > 0 ? Math.min(1, dt / smoothTime) : 1);

type W = { readonly id: number };
type V2 = { x: number; y: number };
type V3 = { x: number; y: number; z: number };
type Q = { x: number; y: number; z: number; w: number };
type Got<V> = { ok: true; value: V } | { ok: false; reason?: string };

interface TransformValue {
  position: V3;
  quaternion: Q;
}

interface CameraValue {
  position: V3;
  quaternion: Q;
  fov: number;
  zoom: number;
  orthographic: boolean;
  height: number;
  zoneActive: boolean;
  zoneMin: V2;
  zoneMax: V2;
  zoneFromActive: boolean;
  zoneFromMin: V2;
  zoneFromMax: V2;
  zoneScroll: number;
}

interface InputValue {
  pointer: V2;
  pointerInside: boolean;
  wheel: V2;
  buttonDown(b: string): boolean;
  buttonJustPressed(b: string): boolean;
}

interface ShapeCastHit {
  distance: number;
}

interface QueryLike {
  archetypes(): readonly {
    readonly count: number;
    entity(i: number): number;
  }[];
}

function get<V>(world: World, e: Entity, token: Token): V | null {
  if (!e) return null;
  const r = (world.get as (e: Entity, t: Token) => Got<V>)(e, token);
  return r.ok ? r.value : null;
}

function set(world: World, e: Entity, token: Token, value: object, owner: string): void {
  const r = (world.set as (e: Entity, t: Token, v: object) => Got<unknown>)(e, token, value);
  if (!r.ok) throw new Error(`${owner}: ${r.reason}`);
}

function camera(world: World): CameraValue | null {
  const c = world.resource(Camera as never);
  return c.ok ? (c.value as unknown as CameraValue) : null;
}

/** q * v * q^-1. */
export function rotate(q: Q, v: V3): V3 {
  const tx = 2 * (q.y * v.z - q.z * v.y);
  const ty = 2 * (q.z * v.x - q.x * v.z);
  const tz = 2 * (q.x * v.y - q.y * v.x);
  return {
    x: v.x + q.w * tx + (q.y * tz - q.z * ty),
    y: v.y + q.w * ty + (q.z * tx - q.x * tz),
    z: v.z + q.w * tz + (q.x * ty - q.y * tx),
  };
}

/** Pose the shot `vcam` (an entity without og.VirtualCamera by its Transform), else og.Camera itself. */
function deliver(world: World, vcam: Entity, eye: V3, target: V3, owner: string): void {
  const quaternion = calls.transform.lookAt(eye, target) as Q;
  if (get(world, vcam, VirtualCamera)) {
    set(world, vcam, VirtualCamera, { posed: true, posedPosition: eye, posedQuaternion: quaternion }, owner);
    return;
  }
  if (get(world, vcam, Transform)) {
    set(world, vcam, Transform, { position: eye, quaternion }, owner);
    return;
  }
  const cam = camera(world);
  if (!cam) return;
  cam.position = eye;
  cam.quaternion = quaternion;
}

/**
 * Spring-arm sphere sweep from `origin` towards `desiredEye`, pulling in immediately and recovering over `recoverTime`.
 * What only grazes the sweep (the straight line to the eye is clear and the eye's sphere touches nothing) does not pull.
 */
function resolveSpringArm(
  world: World,
  origin: V3,
  desiredEye: V3,
  exclude: Entity,
  collide: boolean,
  radius: number,
  mask: number,
  prevPull: number,
  recoverTime: number,
  dt: number,
  snap: boolean,
): { eye: V3; pull: number } {
  if (!collide) return { eye: desiredEye, pull: 0 };
  const dx = desiredEye.x - origin.x;
  const dy = desiredEye.y - origin.y;
  const dz = desiredEye.z - origin.z;
  const dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
  if (dist <= 1e-4) return { eye: desiredEye, pull: 0 };
  const dir = { x: dx / dist, y: dy / dist, z: dz / dist };
  const cast = (
    radius > 0
      ? calls.physics.castShape(world as unknown as W, {
          shape: { shape: "sphere", radius },
          position: origin,
          direction: dir,
          maxDistance: dist,
          filter: { mask, includeSensors: false, exclude },
        })
      : calls.physics.castRay(world as unknown as W, {
          origin,
          direction: dir,
          maxDistance: dist,
          solid: true,
          filter: { mask, includeSensors: false, exclude },
        })
  ) as Got<ShapeCastHit | null>;
  let clear = cast.ok && cast.value ? clamp(cast.value.distance, 0, dist) : dist;
  if (radius > 0) {
    const up = Math.abs(dir.y) < 0.9 ? { x: 0, y: 1, z: 0 } : { x: 1, y: 0, z: 0 };
    const rx = dir.y * up.z - dir.z * up.y;
    const ry = dir.z * up.x - dir.x * up.z;
    const rz = dir.x * up.y - dir.y * up.x;
    const rlen = Math.sqrt(rx * rx + ry * ry + rz * rz) || 1;
    const right = { x: rx / rlen, y: ry / rlen, z: rz / rlen };
    const wup = {
      x: right.y * dir.z - right.z * dir.y,
      y: right.z * dir.x - right.x * dir.z,
      z: right.x * dir.y - right.y * dir.x,
    };
    const off = radius * 0.65;
    for (const [sx, sy] of [
      [off, 0],
      [-off, 0],
      [0, off],
      [0, -off],
    ] as const) {
      const wCast = calls.physics.castRay(world as unknown as W, {
        origin: {
          x: origin.x + right.x * sx + wup.x * sy,
          y: origin.y + right.y * sx + wup.y * sy,
          z: origin.z + right.z * sx + wup.z * sy,
        },
        direction: dir,
        maxDistance: clear,
        solid: true,
        filter: { mask, includeSensors: false, exclude },
      }) as Got<ShapeCastHit | null>;
      if (wCast.ok && wCast.value && wCast.value.distance < clear) {
        clear = clamp(wCast.value.distance, 0, dist);
      }
    }
  }
  // A post or a doorway's edge within `radius` of the arm touches the sweep without
  // hiding the pivot from the eye or reaching where the eye stands: the arm keeps its length.
  if (radius > 0 && clear < dist) {
    const sight = calls.physics.castRay(world as unknown as W, {
      origin,
      direction: dir,
      maxDistance: dist,
      solid: true,
      filter: { mask, includeSensors: false, exclude },
    }) as Got<ShapeCastHit | null>;
    if (sight.ok && !sight.value) {
      const around = calls.physics.overlap(world as unknown as W, {
        shape: { shape: "sphere", radius },
        position: desiredEye,
        filter: { mask, includeSensors: false, exclude },
      }) as Got<readonly Entity[]>;
      if (around.ok && around.value.length === 0) clear = dist;
    }
  }
  const want = dist - clear;
  const held = Math.max(0, prevPull);
  let pull = snap || want >= held ? want : held + (want - held) * ease(dt, recoverTime);
  pull = clamp(pull, 0, dist);
  const finalDist = dist - pull;
  return {
    eye: { x: origin.x + dir.x * finalDist, y: origin.y + dir.y * finalDist, z: origin.z + dir.z * finalDist },
    pull,
  };
}

interface OrbitValue {
  target: V3;
  lookAction: string;
  zoomAction: string;
  shoulderOffset: V2;
  distance: number;
  minDistance: number;
  maxDistance: number;
  azimuth: number;
  polar: number;
  minPolarAngle: number;
  maxPolarAngle: number;
  rotateSpeed: number;
  zoomSpeed: number;
  smoothTime: number;
  autoRotate: boolean;
  autoRotateSpeed: number;
  collide: boolean;
  radius: number;
  recoverTime: number;
  collisionMask: number;
  vcam: Entity;
  enabled: boolean;
  dragging: boolean;
  pointer: V2;
  eased: V3;
  pull: number;
  lockTarget?: Entity;
  occludeFade?: boolean;
  primed: boolean;
}

/** og.orbitCamera: third-person action/mouse-look orbit with shoulder offset, smoothing and spring-arm collision, or OrbitControls pointer drag. */
export const orbitCamera = defineSystem(
  "og.orbitCamera",
  { phase: "late", reads: [Input], writes: [Transform, OrbitCamera, Camera], access: { write: [VirtualCamera] } },
  (q: QueryLike, time: { scaledDt: number }, world: World) => {
    for (const a of q.archetypes()) {
      for (let idx = 0; idx < a.count; idx++) {
        const e = a.entity(idx) as Entity;
        const o = get<OrbitValue>(world, e, OrbitCamera);
        const tr = get<TransformValue>(world, e, Transform);
        if (!o || !tr) continue;
      const dt = time.scaledDt;
      const snap = !o.primed;
      const moving = dt > 0;
      let azimuth = o.azimuth;
      let polar = o.polar;
      let distance = o.distance;
      let dragging = o.dragging;
      let pointer = o.pointer;
      if (moving && o.enabled) {
        if (o.lookAction) {
          const look = calls.input.actionVector(world as unknown as W, o.lookAction) as V2;
          const k = LOOK_SCALE * o.rotateSpeed;
          azimuth -= look.x * k;
          polar += look.y * k;
          dragging = false;
        } else {
          const input = world.resource(Input as never);
          if (input.ok) {
            const i = input.value as unknown as InputValue;
            if (i.buttonJustPressed("left") && i.pointerInside) {
              dragging = true;
              pointer = { x: i.pointer.x, y: i.pointer.y };
            }
            if (dragging && i.buttonDown("left")) {
              const k = (TAU / CANONICAL_VIEWPORT_HEIGHT) * o.rotateSpeed;
              azimuth -= (i.pointer.x - pointer.x) * k;
              polar -= (i.pointer.y - pointer.y) * k;
              pointer = { x: i.pointer.x, y: i.pointer.y };
            }
            if (!i.buttonDown("left")) dragging = false;
          }
        }
        if (o.zoomAction) {
          const z = calls.input.actionValue(world as unknown as W, o.zoomAction);
          if (z !== 0) distance *= clamp(1 + z * o.zoomSpeed * dt, 0.5, 2);
        } else {
          const input = world.resource(Input as never);
          if (input.ok) {
            const i = input.value as unknown as InputValue;
            if (i.wheel.y !== 0) distance *= clamp(1 + 0.001 * i.wheel.y * o.zoomSpeed, 0.5, 2);
          }
        }
      } else if (!moving) {
        dragging = false;
      }
      if (moving && o.autoRotate && !dragging) azimuth += o.autoRotateSpeed * dt;
      azimuth -= Math.floor(azimuth / TAU) * TAU;
      polar = clamp(polar, o.minPolarAngle, o.maxPolarAngle);
      distance = clamp(distance, o.minDistance, Math.max(o.minDistance, o.maxDistance));
      const baseGoal = { x: tr.position.x + o.target.x, y: tr.position.y + o.target.y, z: tr.position.z + o.target.z };
      const kPos = snap ? 1 : moving ? ease(dt, o.smoothTime) : 0;
      const eased = snap
        ? baseGoal
        : {
            x: o.eased.x + (baseGoal.x - o.eased.x) * kPos,
            y: o.eased.y + (baseGoal.y - o.eased.y) * kPos,
            z: o.eased.z + (baseGoal.z - o.eased.z) * kPos,
          };
      const [sa, ca] = sincos(azimuth);
      const [sp, cp] = sincos(polar);
      const shoulder = {
        x: ca * o.shoulderOffset.x,
        y: o.shoulderOffset.y,
        z: -sa * o.shoulderOffset.x,
      };
      let lookPoint = { x: eased.x + shoulder.x, y: eased.y + shoulder.y, z: eased.z + shoulder.z };
      if (o.lockTarget) {
        const lt = get<TransformValue>(world, o.lockTarget, Transform);
        if (lt) {
          lookPoint = {
            x: lookPoint.x * 0.65 + lt.position.x * 0.35,
            y: lookPoint.y * 0.65 + lt.position.y * 0.35,
            z: lookPoint.z * 0.65 + lt.position.z * 0.35,
          };
        }
      }
      const desiredEye = {
        x: lookPoint.x + distance * sp * sa,
        y: lookPoint.y + distance * cp,
        z: lookPoint.z + distance * sp * ca,
      };
      // Sweep from the body's unshifted pivot so shoulderOffset cannot peek through walls.
      const resolved =
        moving || snap
          ? resolveSpringArm(world, eased, desiredEye, e, o.collide, o.radius, o.collisionMask, o.pull, o.recoverTime, dt, snap)
          : { eye: desiredEye, pull: o.pull };
      let eye = resolved.eye;
      if (!moving && !snap && o.collide && o.pull > 0) {
        const dx = desiredEye.x - eased.x;
        const dy = desiredEye.y - eased.y;
        const dz = desiredEye.z - eased.z;
        const dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
        if (dist > 1e-4) {
          const d = Math.max(0, dist - o.pull);
          eye = { x: eased.x + (dx / dist) * d, y: eased.y + (dy / dist) * d, z: eased.z + (dz / dist) * d };
        }
      }
      set(world, e, OrbitCamera, { azimuth, polar, distance, dragging, pointer, eased, pull: resolved.pull, primed: true }, "og.orbitCamera");
      // A compressed arm translates the free camera, not its aim. At full pull
      // the shoulder would otherwise become a sideways (or zero-length) target.
      if (resolved.pull > 0 && !o.lockTarget) {
        lookPoint = { x: eye.x - sp * sa, y: eye.y - cp, z: eye.z - sp * ca };
      }
      deliver(world, o.vcam, eye, lookPoint, "og.orbitCamera");
      }
    }
  },
);

interface FollowValue {
  offset: V3;
  lookOffset: V3;
  focusOffset: V3;
  followRotation: boolean;
  smoothTime: number;
  collide: boolean;
  radius: number;
  recoverTime: number;
  collisionMask: number;
  vcam: Entity;
  eased: V3;
  pull: number;
  lockTarget?: Entity;
  occludeFade?: boolean;
  primed: boolean;
}

/** og.followCamera: a smoothed 3D chase / isometric camera with optional spring-arm collision. */
export const followCamera = defineSystem(
  "og.followCamera",
  { phase: "late", reads: [], writes: [Transform, FollowCamera, Camera], access: { write: [VirtualCamera] } },
  (q: QueryLike, time: { scaledDt: number }, world: World) => {
    for (const a of q.archetypes()) {
      for (let idx = 0; idx < a.count; idx++) {
        const e = a.entity(idx) as Entity;
        const f = get<FollowValue>(world, e, FollowCamera);
        const tr = get<TransformValue>(world, e, Transform);
        if (!f || !tr) continue;
      const dt = time.scaledDt;
      const snap = !f.primed;
      const moving = dt > 0;
      const pos = tr.position;
      let offset = f.offset;
      // With followRotation the offset is right, up and behind the entity: an entity faces its +Z with its
      // right at -X, so the offset turns with it after a half turn about +Y.
      if (f.followRotation) offset = rotate(tr.quaternion, { x: -offset.x, y: offset.y, z: -offset.z });
      const goal = {
        x: pos.x + f.focusOffset.x + offset.x,
        y: pos.y + f.focusOffset.y + offset.y,
        z: pos.z + f.focusOffset.z + offset.z,
      };
      const k = snap ? 1 : moving ? ease(dt, f.smoothTime) : 0;
      const eased = snap
        ? goal
        : {
            x: f.eased.x + (goal.x - f.eased.x) * k,
            y: f.eased.y + (goal.y - f.eased.y) * k,
            z: f.eased.z + (goal.z - f.eased.z) * k,
          };
      let lookPoint = {
        x: pos.x + f.lookOffset.x + f.focusOffset.x,
        y: pos.y + f.lookOffset.y + f.focusOffset.y,
        z: pos.z + f.lookOffset.z + f.focusOffset.z,
      };
      if (f.lockTarget) {
        const lt = get<TransformValue>(world, f.lockTarget, Transform);
        if (lt) {
          lookPoint = {
            x: lookPoint.x * 0.65 + lt.position.x * 0.35,
            y: lookPoint.y * 0.65 + lt.position.y * 0.35,
            z: lookPoint.z * 0.65 + lt.position.z * 0.35,
          };
        }
      }
      const resolved =
        moving || snap
          ? resolveSpringArm(world, lookPoint, eased, e, f.collide, f.radius, f.collisionMask, f.pull, f.recoverTime, dt, snap)
          : { eye: eased, pull: f.pull };
      let eye = resolved.eye;
      if (!moving && !snap && f.collide && f.pull > 0) {
        const dx = eased.x - lookPoint.x;
        const dy = eased.y - lookPoint.y;
        const dz = eased.z - lookPoint.z;
        const dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
        if (dist > 1e-4) {
          const d = Math.max(0, dist - f.pull);
          eye = { x: lookPoint.x + (dx / dist) * d, y: lookPoint.y + (dy / dist) * d, z: lookPoint.z + (dz / dist) * d };
        }
      }
      set(world, e, FollowCamera, { eased, pull: resolved.pull, primed: true }, "og.followCamera");
      deliver(world, f.vcam, eye, lookPoint, "og.followCamera");
      }
    }
  },
);

interface Follow2DValue {
  offset: V2;
  focusOffset: V2;
  deadZone: V2;
  smoothTime: number;
  smoothTimeY: number;
  lookAhead: number;
  lookAheadMax: V2;
  lookAheadSmoothing: number;
  lead: V2;
  last: V2;
  clamp: boolean;
  boundsMin: V2;
  boundsMax: V2;
  primed: boolean;
}

/** og.follow2D: a dead-zone follower in the xy plane, with look-ahead, focusOffset and per-axis smoothing. */
export const follow2D = defineSystem(
  "og.follow2D",
  { phase: "late", reads: [Transform], writes: [Follow2D, Camera] },
  (q: QueryLike, time: { scaledDt: number }, world: World) => {
    for (const a of q.archetypes()) {
      for (let idx = 0; idx < a.count; idx++) {
        const e = a.entity(idx) as Entity;
        const f = get<Follow2DValue>(world, e, Follow2D);
        const tr = get<TransformValue>(world, e, Transform);
        const cam = camera(world);
        if (!f || !tr || !cam) continue;
        const dt = time.scaledDt;
        const snap = !f.primed;
        const px = tr.position.x;
        const py = tr.position.y;
        if (!snap && dt <= 0) continue;
      const c = cam.position;
      const goal = (cur: number, target: number, dead: number) => {
        const d = target - cur;
        return d > dead ? target - dead : d < -dead ? target + dead : cur;
      };
      let leadX = f.lead.x;
      let leadY = f.lead.y;
      if (f.lookAhead > 0 && dt > 0 && !snap) {
        const vx = (px - f.last.x) / dt;
        const vy = (py - f.last.y) / dt;
        const k = ease(dt, f.lookAheadSmoothing);
        leadX = leadX + (clamp(vx * f.lookAhead, -f.lookAheadMax.x, f.lookAheadMax.x) - leadX) * k;
        leadY = leadY + (clamp(vy * f.lookAhead, -f.lookAheadMax.y, f.lookAheadMax.y) - leadY) * k;
      } else if (f.lookAhead <= 0 || snap) {
        leadX = 0;
        leadY = 0;
      }
      const targetX = px + f.offset.x + f.focusOffset.x + leadX;
      const targetY = py + f.offset.y + f.focusOffset.y + leadY;
      let x: number;
      let y: number;
      if (snap) {
        x = targetX;
        y = targetY;
      } else {
        const kx = ease(dt, f.smoothTime);
        const ky = ease(dt, f.smoothTimeY >= 0 ? f.smoothTimeY : f.smoothTime);
        x = c.x + (goal(c.x, targetX, f.deadZone.x) - c.x) * kx;
        y = c.y + (goal(c.y, targetY, f.deadZone.y) - c.y) * ky;
      }
      if (f.clamp) {
        x = clamp(x, f.boundsMin.x, Math.max(f.boundsMin.x, f.boundsMax.x));
        y = clamp(y, f.boundsMin.y, Math.max(f.boundsMin.y, f.boundsMax.y));
      }
      // Orthographic CameraZone half-viewport clamping runs strictly in
      // presentation extraction (`CameraPresentation`) so host aspect ratios
      // never feed back into simulation state.
      set(world, e, Follow2D, { lead: { x: leadX, y: leadY }, last: { x: px, y: py }, primed: true }, "og.follow2D");
      if (x !== c.x || y !== c.y) cam.position = { x, y, z: c.z };
      }
    }
  },
);

interface FirstPersonValue {
  eyeOffset: V3;
  lookAction: string;
  yaw: number;
  pitch: number;
  minPitch: number;
  maxPitch: number;
  sensitivity: number;
  syncBodyYaw: boolean;
  vcam: Entity;
  enabled: boolean;
  primed: boolean;
}

/** og.firstPersonCamera: first-person eye camera with lookAction yaw/pitch and optional body yaw sync. */
export const firstPersonCamera = defineSystem(
  "og.firstPersonCamera",
  { phase: "late", reads: [Input], writes: [Transform, FirstPersonCamera, Camera], access: { write: [VirtualCamera] } },
  (q: QueryLike, time: { scaledDt: number }, world: World) => {
    for (const a of q.archetypes()) {
      for (let idx = 0; idx < a.count; idx++) {
        const e = a.entity(idx) as Entity;
        const fp = get<FirstPersonValue>(world, e, FirstPersonCamera);
        const tr = get<TransformValue>(world, e, Transform);
        if (!fp || !tr) continue;
      const dt = time.scaledDt;
      const snap = !fp.primed;
      const moving = dt > 0;
      let yaw = fp.yaw;
      let pitch = fp.pitch;
      if (moving && fp.enabled && fp.lookAction) {
        const look = calls.input.actionVector(world as unknown as W, fp.lookAction) as V2;
        yaw -= look.x * fp.sensitivity;
        pitch += look.y * fp.sensitivity;
      }
      yaw -= Math.floor(yaw / TAU) * TAU;
      pitch = clamp(pitch, fp.minPitch, Math.max(fp.minPitch, fp.maxPitch));
      const [sy, cy] = sincos(yaw);
      const [sp, cp] = sincos(pitch);
      const forward = { x: -sy * cp, y: sp, z: -cy * cp };
      const eye = {
        x: tr.position.x + fp.eyeOffset.x,
        y: tr.position.y + fp.eyeOffset.y,
        z: tr.position.z + fp.eyeOffset.z,
      };
      if (fp.syncBodyYaw && (moving || snap)) {
        const facing = calls.transform.face(tr.position, { x: tr.position.x - sy, y: tr.position.y, z: tr.position.z - cy }) as Q;
        set(world, e, Transform, { quaternion: facing }, "og.firstPersonCamera");
      }
      set(world, e, FirstPersonCamera, { yaw, pitch, primed: true }, "og.firstPersonCamera");
      deliver(world, fp.vcam, eye, { x: eye.x + forward.x, y: eye.y + forward.y, z: eye.z + forward.z }, "og.firstPersonCamera");
      }
    }
  },
);

interface PanValue {
  panAction: string;
  zoomAction: string;
  dragButton: string;
  panSpeed: number;
  zoomSpeed: number;
  smoothTime: number;
  distance: number;
  minDistance: number;
  maxDistance: number;
  pitch: number;
  yaw: number;
  minZoom: number;
  maxZoom: number;
  clamp: boolean;
  boundsMin: V2;
  boundsMax: V2;
  vcam: Entity;
  enabled: boolean;
  target: V3;
  eased: V3;
  goalZoom: number;
  goalDistance: number;
  dragging: boolean;
  pointer: V2;
  primed: boolean;
}

/** og.panCamera: tactical / strategy / map pan & zoom camera for 2D orthographic and 3D perspective views. */
export const panCamera = defineSystem(
  "og.panCamera",
  { reads: [Input], writes: [Transform, PanCamera, Camera], access: { write: [VirtualCamera] } },
  (q: QueryLike, time: { scaledDt: number }, world: World) => {
    for (const a of q.archetypes()) {
      for (let idx = 0; idx < a.count; idx++) {
        const e = a.entity(idx) as Entity;
        const p = get<PanValue>(world, e, PanCamera);
        const tr = get<TransformValue>(world, e, Transform);
        const cam = camera(world);
        if (!p || !tr || !cam) continue;
      const dt = time.scaledDt;
      const snap = !p.primed;
      const moving = dt > 0;
      const ortho = cam.orthographic;
      let target = snap ? { ...tr.position } : { ...p.target };
      let goalZoom = snap ? clamp(cam.zoom, p.minZoom, Math.max(p.minZoom, p.maxZoom)) : p.goalZoom;
      let goalDistance = snap ? clamp(p.distance, p.minDistance, Math.max(p.minDistance, p.maxDistance)) : p.goalDistance;
      let distance = p.distance;
      let dragging = p.dragging;
      let pointer = p.pointer;
      const [sy, cy] = sincos(p.yaw);
      const [sp, cp] = sincos(p.pitch);
      const right = { x: cy, z: -sy };
      const forward = { x: -sy, z: -cy };
      if (moving && p.enabled) {
        if (p.panAction) {
          const pan = calls.input.actionVector(world as unknown as W, p.panAction) as V2;
          if (ortho) {
            target.x += pan.x * p.panSpeed * dt;
            target.y += pan.y * p.panSpeed * dt;
          } else {
            target.x += (right.x * pan.x + forward.x * pan.y) * p.panSpeed * dt;
            target.z += (right.z * pan.x + forward.z * pan.y) * p.panSpeed * dt;
          }
        }
        const input = world.resource(Input as never);
        if (p.dragButton && input.ok) {
          const i = input.value as unknown as InputValue;
          if (i.buttonJustPressed(p.dragButton) && i.pointerInside) {
            dragging = true;
            pointer = { x: i.pointer.x, y: i.pointer.y };
          }
          if (dragging && i.buttonDown(p.dragButton)) {
            const height = CANONICAL_VIEWPORT_HEIGHT;
            const dx = i.pointer.x - pointer.x;
            const dy = i.pointer.y - pointer.y;
            pointer = { x: i.pointer.x, y: i.pointer.y };
            if (ortho) {
              const worldPerPx = cam.height / Math.max(0.01, cam.zoom) / height;
              target.x -= dx * worldPerPx;
              target.y += dy * worldPerPx;
            } else {
              const [sf, cf] = sincos((clamp(cam.fov, 1, 179) * DEG) / 2);
              const screenPerPx = (2 * distance * (sf / cf)) / Math.max(0.01, cam.zoom) / height;
              const rightStep = -dx * screenPerPx;
              const fwdStep = (dy * screenPerPx) / Math.max(0.1, sp);
              target.x += right.x * rightStep + forward.x * fwdStep;
              target.z += right.z * rightStep + forward.z * fwdStep;
            }
          }
          if (!i.buttonDown(p.dragButton)) dragging = false;
        } else {
          dragging = false;
        }
        let zoomDelta = 0;
        if (p.zoomAction) {
          zoomDelta = calls.input.actionValue(world as unknown as W, p.zoomAction) * p.zoomSpeed * dt;
        } else if (input.ok) {
          const i = input.value as unknown as InputValue;
          if (i.wheel.y !== 0) zoomDelta = 0.001 * i.wheel.y * p.zoomSpeed;
        }
        if (zoomDelta !== 0) {
          if (ortho) goalZoom = clamp(goalZoom * clamp(1 - zoomDelta, 0.5, 2), p.minZoom, Math.max(p.minZoom, p.maxZoom));
          else goalDistance = clamp(goalDistance * clamp(1 + zoomDelta, 0.5, 2), p.minDistance, Math.max(p.minDistance, p.maxDistance));
        }
      } else if (!moving) {
        dragging = false;
      }
      if (p.clamp) {
        if (ortho) {
          target.x = clamp(target.x, p.boundsMin.x, Math.max(p.boundsMin.x, p.boundsMax.x));
          target.y = clamp(target.y, p.boundsMin.y, Math.max(p.boundsMin.y, p.boundsMax.y));
        } else {
          target.x = clamp(target.x, p.boundsMin.x, Math.max(p.boundsMin.x, p.boundsMax.x));
          target.z = clamp(target.z, p.boundsMin.y, Math.max(p.boundsMin.y, p.boundsMax.y));
        }
      }
      const k = snap ? 1 : moving ? ease(dt, p.smoothTime) : 0;
      const eased = snap
        ? { ...target }
        : {
            x: p.eased.x + (target.x - p.eased.x) * k,
            y: p.eased.y + (target.y - p.eased.y) * k,
            z: p.eased.z + (target.z - p.eased.z) * k,
          };
      if (ortho) {
        const nextZoom = snap ? goalZoom : cam.zoom + (goalZoom - cam.zoom) * k;
        if (nextZoom !== cam.zoom) cam.zoom = nextZoom;
        if (eased.x !== cam.position.x || eased.y !== cam.position.y) {
          cam.position = { x: eased.x, y: eased.y, z: cam.position.z };
        }
      } else {
        distance = snap ? goalDistance : distance + (goalDistance - distance) * k;
        const eye = {
          x: eased.x + distance * cp * sy,
          y: eased.y + distance * sp,
          z: eased.z + distance * cp * cy,
        };
        deliver(world, p.vcam, eye, eased, "og.panCamera");
      }
      set(world, e, PanCamera, { distance, target, eased, goalZoom, goalDistance, dragging, pointer, primed: true }, "og.panCamera");
      }
    }
  },
);

interface FramingValue {
  ticks: boolean;
  time: number;
  speed: number;
}

/**
 * og.framingCamera: deterministically advances `FramingCamera.time` in
 * simulation. Aspect-dependent eye solving runs read-only during frame
 * extraction (`CameraPresentation`) so host viewports never mutate entity
 * Transforms or `world_hash()`.
 */
export const framingCamera = defineSystem(
  "og.framingCamera",
  { phase: "late", reads: [Transform], writes: [FramingCamera] },
  (q: QueryLike, time: { scaledDt: number }, world: World) => {
    for (const a of q.archetypes()) {
      for (let idx = 0; idx < a.count; idx++) {
        const e = a.entity(idx) as Entity;
        const f = get<FramingValue>(world, e, FramingCamera);
        if (!f) continue;
        if (time.scaledDt > 0) {
          set(world, e, FramingCamera, { time: f.time + f.speed * (f.ticks ? 1 : time.scaledDt) }, "og.framingCamera");
        }
      }
    }
  },
);

/** og.systems.cameras, in the IDL's order. */
export const cameras: readonly SystemToken[] = Object.freeze([
  orbitCamera,
  followCamera,
  follow2D,
  firstPersonCamera,
  panCamera,
  framingCamera,
]);
