// og.systems.exhaust (IDL `exhaust`): an og.Exhaust is the end of a tail pipe
// under an og.Vehicle. Past its `throttle` and `revs` it keeps `flame` burning
// there, its amount by how far the pedal is down; a gear changed under those
// revs, or the pedal let go after a pull, plays `backfire` once.
//
// To change a rule, copy this file into the game and list the copies in
// GameDesc.systems instead of og.systems.exhaust.

import type { Entity, World } from "@origingame/engine";
import { calls, defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const Exhaust = T.Exhaust!;
const Vehicle = T.Vehicle!;
const Transform = T.Transform!;
const Vfx = T.Vfx!;
const Parent = T.Parent!;

type W = { readonly id: number };
type Got<V> = { ok: true; value: V } | { ok: false; reason?: string };

interface ExhaustValue {
  flame: number;
  backfire: number;
  throttle: number;
  revs: number;
  onShift: boolean;
  onLift: boolean;
  rest: number;
  scale: number;
  tint: object;
  pops: number;
  burning: Entity;
  hot: boolean;
  gear: number;
  wait: number;
}

interface VehicleValue {
  throttle: number;
  speed: number;
  maxSpeed: number;
  gear: number;
  rpm: number;
  maxRpm: number;
}

function get<V>(world: World, e: Entity, token: Token): V | null {
  if (!e) return null;
  const r = (world.get as (e: Entity, t: Token) => Got<V>)(e, token);
  return r.ok ? r.value : null;
}

function set(world: World, e: Entity, token: Token, value: object): void {
  const r = (world.set as (e: Entity, t: Token, v: object) => Got<unknown>)(e, token, value);
  if (!r.ok) throw new Error(`og.exhaust: ${r.reason}`);
}

function must<V>(r: unknown): V {
  const g = r as Got<V>;
  if (!g.ok) throw new Error(`og.exhaust: ${g.reason}`);
  return g.value;
}

/** The og.Vehicle `e` hangs on: the nearest above it. */
function vehicleOf(world: World, e: Entity): VehicleValue | null {
  for (let at = get<{ entity: Entity }>(world, e, Parent)?.entity; at; at = get<{ entity: Entity }>(world, at, Parent)?.entity) {
    const vehicle = get<VehicleValue>(world, at, Vehicle);
    if (vehicle) return vehicle;
  }
  return null;
}

function step(world: World, e: Entity, dt: number): void {
  const x = get<ExhaustValue>(world, e, Exhaust);
  if (!x) return;
  const v = vehicleOf(world, e);
  const gas = v ? Math.max(0, v.throttle) : 0;
  // A drivetrain idles above 0; an arcade car has no engine speed to read.
  const revs = !v ? 0 : v.rpm > 0 ? v.rpm / v.maxRpm : v.maxSpeed > 0 ? Math.abs(v.speed) / v.maxSpeed : 0;
  const spins = revs >= x.revs;
  const lit = spins && gas > 0 && gas >= x.throttle ? 0.5 + (x.throttle < 1 ? (0.5 * (gas - x.throttle)) / (1 - x.throttle) : 0.5) : 0;
  const play = (asset: number, amount: number): Entity =>
    must<Entity>(calls.vfx.spawn(world as unknown as W, { asset, parent: e, scale: x.scale, tint: x.tint, amount }));

  let burning = get(world, x.burning, Vfx) ? x.burning : (0 as Entity);
  if (lit > 0 && !burning && x.flame) burning = play(x.flame, lit);
  else if (lit > 0 && burning) set(world, burning, Vfx, { amount: lit });
  else if (burning) {
    set(world, burning, Vfx, { stopTick: world.tick });
    burning = 0 as Entity;
  }

  const gear = v ? v.gear : 0;
  const shifted = x.onShift && gear > 0 && x.gear > 0 && gear !== x.gear && spins;
  const lifted = x.hot && gas < x.throttle * 0.5;
  let { pops, wait } = x;
  wait = Math.max(0, wait - dt);
  if ((shifted || (lifted && x.onLift)) && wait === 0) {
    if (x.backfire) play(x.backfire, 1);
    pops += 1;
    wait = x.rest;
  }
  set(world, e, Exhaust, { lit, pops, burning, hot: (x.hot || lit > 0) && !lifted, gear, wait });
}

/** og.exhaust: each tail pipe in entity order (unbounded). */
export const exhaustStep = defineSystem(
  "og.exhaust",
  { reads: [Vehicle], writes: [Exhaust, Transform, Vfx, Parent] },
  (_q: unknown, time: { scaledDt: number }, world: World) => {
    const dt = time.scaledDt;
    if (!(dt > 0)) return;
    for (const e of must<Entity[]>(calls.play.entitiesWith(world as unknown as W, "og.Exhaust"))) step(world, e, dt);
  },
);

export const exhaust: readonly SystemToken[] = Object.freeze([exhaustStep]);
