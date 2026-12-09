// og.systems.cast (IDL `cast`): an og.Cast is one cast as three composed
// effects in a chain. `cast` plays where the entity stands on the tick it is
// first seen; after `delay` seconds `travel` leaves from there towards its
// target (or `to`) at `speed`, lifted by `arc`; where it arrives `impact`
// plays, og.CastHit is sent, `travel` stops (its particles live out) and the
// cast's entity despawns. Casts are enumerated via `og.play.entitiesWith`
// with no 1024 cap.
//
// To change a rule, copy this file into the game and list the copies in
// GameDesc.systems instead of og.systems.cast.

import type { Entity, World } from "@origingame/engine";
import { calls, defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const Cast = T.Cast!;
const CastHit = T.CastHit!;
const Transform = T.Transform!;
const Vfx = T.Vfx!;
const Parent = T.Parent!;

type V3 = { x: number; y: number; z: number };
type Q = { x: number; y: number; z: number; w: number };
type W = { readonly id: number };
type Got<V> = { ok: true; value: V } | { ok: false; reason?: string };

interface CastValue {
  cast: number;
  travel: number;
  impact: number;
  target: Entity;
  to: V3;
  aim: V3;
  speed: number;
  arc: number;
  delay: number;
  scale: number;
  begun: boolean;
  elapsed: number;
  from: V3;
  at: V3;
  flying: Entity;
}

function get<V>(world: World, e: Entity, token: Token): V | null {
  if (!e) return null;
  const r = (world.get as (e: Entity, t: Token) => Got<V>)(e, token);
  return r.ok ? r.value : null;
}

function set(world: World, e: Entity, token: Token, value: object): void {
  const r = (world.set as (e: Entity, t: Token, v: object) => Got<unknown>)(e, token, value);
  if (!r.ok) throw new Error(`og.cast: ${r.reason}`);
}

function must<V>(r: unknown): V {
  const g = r as Got<V>;
  if (!g.ok) throw new Error(`og.cast: ${g.reason}`);
  return g.value;
}

const sub = (a: V3, b: V3): V3 => ({ x: a.x - b.x, y: a.y - b.y, z: a.z - b.z });
const add = (a: V3, b: V3): V3 => ({ x: a.x + b.x, y: a.y + b.y, z: a.z + b.z });
const len = (a: V3): number => Math.sqrt(a.x * a.x + a.y * a.y + a.z * a.z);
const FORWARD: V3 = { x: 0, y: 0, z: 1 };

/** The turn that takes +Z onto the unit vector `d` by the shortest arc. */
function facing(d: V3): Q {
  const w = 1 + d.z;
  if (w < 1e-6) return { x: 0, y: 1, z: 0, w: 0 };
  const x = -d.y;
  const y = d.x;
  const n = Math.sqrt(x * x + y * y + w * w);
  return { x: x / n, y: y / n, z: 0, w: w / n };
}

/** Plays `asset` at `position`, turned by `quaternion`; 0 without one. */
function play(world: World, asset: number, position: V3, quaternion: Q, scale: number): Entity {
  if (!asset) return 0 as Entity;
  return must<Entity>(calls.vfx.spawn(world as unknown as W, { asset, position, quaternion, scale }));
}

/** One cast's tick. Returns whether it landed (its entity is then despawned by the caller). */
function step(world: World, e: Entity, dt: number): boolean {
  const c = get<CastValue>(world, e, Cast);
  const pose = get<{ position: V3 }>(world, e, Transform);
  if (!c || !pose) return false;
  let { elapsed, at, flying } = c;
  let from = c.from;
  if (!c.begun) {
    from = pose.position;
    at = from;
    elapsed = 0;
  } else {
    elapsed += dt;
  }
  const there = get<{ position: V3 }>(world, c.target, Transform);
  const goal = there ? add(there.position, c.aim) : c.to;
  const whole = sub(goal, from);
  const way = len(whole);
  const along = way > 0 ? { x: whole.x / way, y: whole.y / way, z: whole.z / way } : FORWARD;
  if (!c.begun) play(world, c.cast, from, facing(along), c.scale);
  let landed = false;
  let drawn = at;
  let turn = facing(along);
  if (elapsed >= c.delay) {
    const left = sub(goal, at);
    const far = len(left);
    const reach = c.begun && elapsed - dt >= c.delay ? c.speed * dt : 0;
    if (far <= reach || far === 0) {
      at = goal;
      landed = true;
    } else if (reach > 0) {
      at = { x: at.x + (left.x / far) * reach, y: at.y + (left.y / far) * reach, z: at.z + (left.z / far) * reach };
    }
    const p = way > 0 ? Math.min(1, len(sub(at, from)) / way) : 1;
    const lift = c.arc * 4 * p * (1 - p);
    const next = { x: at.x, y: at.y + lift, z: at.z };
    const moved = sub(next, pose.position);
    const stride = len(moved);
    if (stride > 1e-6) turn = facing({ x: moved.x / stride, y: moved.y / stride, z: moved.z / stride });
    else if (far > 0) turn = facing({ x: left.x / far, y: left.y / far, z: left.z / far });
    drawn = next;
    if (!flying && !landed) flying = play(world, c.travel, drawn, turn, c.scale);
  }
  if (landed) {
    const forward = len(sub(drawn, pose.position)) > 1e-6 ? sub(drawn, pose.position) : whole;
    const f = len(forward);
    const direction = f > 0 ? { x: forward.x / f, y: forward.y / f, z: forward.z / f } : FORWARD;
    const impact = play(world, c.impact, goal, facing(direction), c.scale);
    if (flying && get(world, flying, Vfx)) {
      set(world, flying, Transform, { position: goal });
      set(world, flying, Vfx, { stopTick: world.tick });
    }
    const sent = (world.emit as (t: Token, v: object) => Got<unknown>)(CastHit, {
      cast: e,
      target: there ? c.target : (0 as Entity),
      point: goal,
      direction,
      impact,
    });
    if (!sent.ok) throw new Error(`og.cast: ${sent.reason}`);
    return true;
  }
  set(world, e, Transform, { position: drawn, quaternion: turn });
  if (flying && get(world, flying, Vfx)) set(world, flying, Transform, { position: drawn, quaternion: turn });
  set(world, e, Cast, { begun: true, elapsed, from, at, flying, to: goal });
  return false;
}

/** og.cast: each cast in entity order: its start, its flight, its landing (unbounded). */
export const castStep = defineSystem(
  "og.cast",
  { reads: [], writes: [Cast, Transform, Vfx, Parent, CastHit] },
  (_q: unknown, time: { scaledDt: number }, world: World) => {
    const dt = time.scaledDt;
    if (!(dt > 0)) return;
    for (const e of must<Entity[]>(calls.play.entitiesWith(world as unknown as W, "og.Cast"))) {
      if (!step(world, e, dt)) continue;
      const d = world.despawn(e);
      if (!d.ok) throw new Error(`og.cast: ${d.reason}`);
    }
  },
);

export const cast: readonly SystemToken[] = Object.freeze([castStep]);
