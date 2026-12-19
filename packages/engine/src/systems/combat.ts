// og.systems.combat (IDL `combat`): an og.Attack plays og.AttackMove entities
// tick by tick, takes og.AttackLink entities on buffered presses
// (og.input.consume) inside their windows, and drives its og.HitVolume
// entities; last tick's og.HitEvent scales damage by its hit-zone `multiplier`,
// checks og.Guard parry/block/poise (a guarded strike is reported where it
// meets og.Guard.volume), subtracts from og.Health, applies
// og.Hurt knockback onto CharacterController / PlatformerController / Velocity,
// and emits og.Damaged, og.Died, og.Parried, and og.PoiseBroken.
// Attackers and guards are enumerated via `og.play.entitiesWith` (no 1024 cap).
//
// To change a rule, copy this file into the game and list the copies in
// GameDesc.systems instead of og.systems.combat.

import type { Entity, World } from "@origingame/engine";
import { calls, defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const Attack = T.Attack!;
const AttackMove = T.AttackMove!;
const AttackLink = T.AttackLink!;
const Health = T.Health!;
const Hurt = T.Hurt!;
const Guard = T.Guard!;
const HitVolume = T.HitVolume!;
const HurtVolume = T.HurtVolume!;
const HitEvent = T.HitEvent!;
const Damaged = T.Damaged!;
const Died = T.Died!;
const Parried = T.Parried!;
const PoiseBroken = T.PoiseBroken!;
const Projectile = T.Projectile!;
const Transform = T.Transform!;
const CharacterController = T.CharacterController!;
const PlatformerController = T.PlatformerController!;
const Velocity = T.Velocity!;
const NavAgent = T.NavAgent!;
const Time = T.Time!;

type W = { readonly id: number };
type V2 = { x: number; y: number };
type V3 = { x: number; y: number; z: number };
type Phase = "idle" | "startup" | "active" | "recovery";
type Got<V> = { ok: true; value: V } | { ok: false; reason?: string };
type Done<V> = { ok: true; value: V } | { ok: false; reason: string };

interface AttackValue {
  move: Entity;
  next: Entity;
  tick: number;
  phase: Phase;
  swing: number;
  swingMove: Entity;
  cancelable: boolean;
  starters: readonly Entity[];
  volumes: readonly Entity[];
}
interface MoveValue {
  startup: number;
  active: number;
  recovery: number;
  damage: number;
  volumes: number;
  cancelOpen: number;
  cancelClose: number;
  links: readonly Entity[];
}
interface LinkValue {
  action: string;
  to: Entity;
  open: number;
  close: number;
}
interface HealthValue {
  value: number;
  max: number;
  dead: boolean;
}
interface HurtValue {
  invulnerableTicks: number;
  invulnerableUntil: number;
  staggerTicks: number;
  staggeredUntil: number;
  knockback: number;
  applyKnockback: boolean;
}
interface GuardValue {
  blocking: boolean;
  parryTicks: number;
  parryLeftTicks: number;
  wasBlocking: boolean;
  damageScale: number;
  poise: number;
  maxPoise: number;
  poiseRegen: number;
  poiseBreakTicks: number;
  volume: Entity;
}
interface ShapeValue {
  shape: string;
  radius: number;
  height: number;
  offset: V3;
  quaternion: V3 & { w: number };
}
interface HitValue {
  volume: Entity;
  owner: Entity;
  swing: number;
  target: Entity;
  hurt: Entity;
  zone: number;
  multiplier: number;
  surfaceTag: number;
  point: V3;
  normal: V3;
}
interface ProjectileValue {
  damage: number;
  shooter: Entity;
  pierce: number;
  struck: number;
  velocity: V3;
  gravity: number;
  lifetimeTicks: number;
  stopOnCollider: boolean;
  ageTicks: number;
}
interface VolumeValue {
  active: boolean;
  owner: Entity;
  swing: number;
}
interface DamageInput {
  readonly target?: Entity;
  readonly amount?: number;
  readonly source?: Entity;
  readonly move?: Entity;
  readonly swing?: number;
  readonly point?: V3;
  readonly normal?: V3;
  readonly zone?: number;
  readonly bypassInvulnerability?: boolean;
  readonly overTime?: boolean;
}
interface HealInput {
  readonly target?: Entity;
  readonly amount?: number;
  readonly revive?: boolean;
}

const ZERO3: V3 = Object.freeze({ x: 0, y: 0, z: 0 });

function get<V>(world: World, e: Entity, token: Token): V | null {
  if (!e) return null;
  const r = (world.get as (e: Entity, t: Token) => Got<V>)(e, token);
  return r.ok ? r.value : null;
}

function trySet(world: World, e: Entity, token: Token, value: object): Done<void> {
  const r = (world.set as (e: Entity, t: Token, v: object) => Got<unknown>)(e, token, value);
  return r.ok ? { ok: true, value: undefined } : { ok: false, reason: `og.combat: ${r.reason}` };
}

function set(world: World, e: Entity, token: Token, value: object): void {
  const r = trySet(world, e, token, value);
  if (!r.ok) throw new Error(r.reason);
}

function tryEmit(world: World, token: Token, value: object): Done<void> {
  const r = (world.emit as (t: Token, v: object) => Got<unknown>)(token, value);
  return r.ok ? { ok: true, value: undefined } : { ok: false, reason: `og.combat: ${r.reason}` };
}

function listEntities(world: World, component: string): readonly Entity[] {
  const r = calls.play.entitiesWith(world as unknown as W, component) as Got<Entity[]>;
  if (!r.ok) throw new Error(`og.combat: ${r.reason}`);
  return r.value;
}

const total = (m: MoveValue) => m.startup + m.active + m.recovery;

function phaseOf(m: MoveValue | null, t: number): Phase {
  if (!m || t >= total(m)) return "idle";
  if (t < m.startup) return "startup";
  return t < m.startup + m.active ? "active" : "recovery";
}

/** The knockback of the hits og.Damaged reported last tick, onto each target whose og.Hurt applies it: its controller's addVelocity, else the pushVelocity of the og.NavAgent og.nav drives, else its og.Velocity. */
function pushKnockedBack(world: World): void {
  for (const hit of world.events(Damaged as never) as unknown as readonly { target: Entity; knockback: V3 }[]) {
    const kb = hit.knockback;
    if (kb.x === 0 && kb.y === 0 && kb.z === 0) continue;
    if (get<HurtValue>(world, hit.target, Hurt)?.applyKnockback === false) continue;
    applyKnockbackVelocity(world, hit.target, kb);
  }
}

function applyKnockbackVelocity(world: World, target: Entity, kb: V3): void {
  if (kb.x === 0 && kb.y === 0 && kb.z === 0) return;
  const cc = get<{ addVelocity: V3 }>(world, target, CharacterController);
  if (cc) {
    trySet(world, target, CharacterController, {
      addVelocity: { x: cc.addVelocity.x + kb.x, y: cc.addVelocity.y + kb.y, z: cc.addVelocity.z + kb.z },
    });
    return;
  }
  const pc = get<{ addVelocity: V2 }>(world, target, PlatformerController);
  if (pc) {
    trySet(world, target, PlatformerController, {
      addVelocity: { x: pc.addVelocity.x + kb.x, y: pc.addVelocity.y + kb.y },
    });
    return;
  }
  const agent = get<{ drive: boolean; pushVelocity: V3 }>(world, target, NavAgent);
  if (agent?.drive) {
    trySet(world, target, NavAgent, {
      pushVelocity: { x: agent.pushVelocity.x + kb.x, y: agent.pushVelocity.y + kb.y, z: agent.pushVelocity.z + kb.z },
    });
    return;
  }
  const vel = get<{ linear: V3 }>(world, target, Velocity);
  if (vel) {
    trySet(world, target, Velocity, {
      linear: { x: vel.linear.x + kb.x, y: vel.linear.y + kb.y, z: vel.linear.z + kb.z },
    });
  }
}

/** A staggered entity's og.NavAgent steers nothing until its stagger ends, whoever staggered it: a hit, a parry, or a game's write of og.Hurt.staggeredUntil. */
function holdStaggered(world: World, tick: number): void {
  for (const e of listEntities(world, "og.Hurt")) {
    const until = get<HurtValue>(world, e, Hurt)?.staggeredUntil ?? 0;
    if (until <= tick) continue;
    const agent = get<{ heldUntil: number }>(world, e, NavAgent);
    if (agent && agent.heldUntil < until) trySet(world, e, NavAgent, { heldUntil: until });
  }
}

/** A volume's shape in the world: a capsule's axis (any other shape's centre) from `a` to `b`, and its radius (a box's is 0). */
function axis(world: World, e: Entity): { a: V3; b: V3; r: number } | null {
  const m = calls.transform.matrixWorld(world as unknown as W, e) as Got<{ elements: readonly number[] }>;
  if (!m.ok) return null;
  const el = m.value.elements;
  const at = (x: number, y: number, z: number): V3 => ({
    x: el[0]! * x + el[4]! * y + el[8]! * z + el[12]!,
    y: el[1]! * x + el[5]! * y + el[9]! * z + el[13]!,
    z: el[2]! * x + el[6]! * y + el[10]! * z + el[14]!,
  });
  const v = get<ShapeValue>(world, e, HitVolume) ?? get<ShapeValue>(world, e, HurtVolume);
  if (!v) return { a: at(0, 0, 0), b: at(0, 0, 0), r: 0 };
  const { offset: o, quaternion: q } = v;
  const half = v.shape === "capsule" ? v.height / 2 : 0;
  // The shape's +Y; a zero quaternion is no rotation.
  const unset = q.x === 0 && q.y === 0 && q.z === 0 && q.w === 0;
  const dx = unset ? 0 : 2 * (q.x * q.y - q.w * q.z) * half;
  const dy = unset ? half : (1 - 2 * (q.x * q.x + q.z * q.z)) * half;
  const dz = unset ? 0 : 2 * (q.y * q.z + q.w * q.x) * half;
  const scale = Math.sqrt(el[0]! * el[0]! + el[1]! * el[1]! + el[2]! * el[2]!);
  return { a: at(o.x + dx, o.y + dy, o.z + dz), b: at(o.x - dx, o.y - dy, o.z - dz), r: v.shape === "box" ? 0 : v.radius * scale };
}

/** Where a guard volume meets a striking one: the point of the guard's shape nearest the striker's axis; null when either is gone. */
function meeting(world: World, guard: Entity, striker: Entity): V3 | null {
  const g = axis(world, guard);
  const k = axis(world, striker);
  if (!g || !k) return null;
  const sub = (p: V3, q: V3): V3 => ({ x: p.x - q.x, y: p.y - q.y, z: p.z - q.z });
  const dot = (p: V3, q: V3) => p.x * q.x + p.y * q.y + p.z * q.z;
  const unit = (t: number) => Math.max(0, Math.min(1, t));
  // The nearest points of two segments: s along the guard's, t along the striker's.
  const d1 = sub(g.b, g.a);
  const d2 = sub(k.b, k.a);
  const r = sub(g.a, k.a);
  const a = dot(d1, d1);
  const e = dot(d2, d2);
  const c = dot(d1, r);
  const f = dot(d2, r);
  let s = 0;
  let t = 0;
  if (a > 0 && e > 0) {
    const b = dot(d1, d2);
    const den = a * e - b * b;
    s = den > 0 ? unit((b * f - c * e) / den) : 0;
    t = (b * s + f) / e;
    if (t < 0 || t > 1) {
      t = unit(t);
      s = unit((b * t - c) / a);
    }
  } else if (a > 0) s = unit(-c / a);
  else if (e > 0) t = unit(f / e);
  const on = { x: g.a.x + d1.x * s, y: g.a.y + d1.y * s, z: g.a.z + d1.z * s };
  const to = sub({ x: k.a.x + d2.x * t, y: k.a.y + d2.y * t, z: k.a.z + d2.z * t }, on);
  const far = Math.sqrt(dot(to, to));
  if (far === 0) return on;
  const out = Math.min(g.r, far) / far;
  return { x: on.x + to.x * out, y: on.y + to.y * out, z: on.z + to.z * out };
}

/** Shared damage resolution under og.Health, og.Hurt and og.Guard; `striker` is the hit volume that struck (0 for scripted damage). */
function applyDamage(
  world: World,
  tick: number,
  target: Entity,
  amount: number,
  source: Entity,
  move: Entity,
  swing: number,
  met: V3,
  normal: V3,
  zone: number,
  bypassInvulnerability: boolean,
  striker: Entity,
  overTime = false,
): Done<boolean> {
  if (!Number.isFinite(amount) || amount < 0) {
    return { ok: false, reason: `og.combat: damage amount must be finite and >= 0, got ${amount}` };
  }
  if (!target || amount === 0) return { ok: true, value: false };
  const health = get<HealthValue>(world, target, Health);
  if (!health || health.dead) return { ok: true, value: false };
  // Damage over time is no blow: nothing guards against it, and it leaves no i-frames, stagger or knockback.
  if (overTime) bypassInvulnerability = true;
  const hurt = overTime ? null : get<HurtValue>(world, target, Hurt);
  if (hurt && !bypassInvulnerability && tick < hurt.invulnerableUntil) return { ok: true, value: false };

  let effectiveAmount = amount;
  let poiseBroken = false;
  let poiseBreakTicks = 0;
  let point = met;
  const guard = get<GuardValue>(world, target, Guard);
  if (guard && guard.blocking && !bypassInvulnerability) {
    if (guard.volume && striker) point = meeting(world, guard.volume, striker) ?? met;
    if (guard.parryLeftTicks > 0) {
      const ep = tryEmit(world, Parried, { target, attacker: source, point });
      if (!ep.ok) return ep;
      if (source) {
        const srcHurt = get<HurtValue>(world, source, Hurt);
        if (srcHurt) {
          const stun = Math.max(srcHurt.staggerTicks, guard.poiseBreakTicks);
          if (stun > 0) trySet(world, source, Hurt, { staggeredUntil: tick + stun });
        }
      }
      return { ok: true, value: false };
    }
    effectiveAmount = amount * Math.max(0, Math.min(1, guard.damageScale));
    if (guard.maxPoise > 0) {
      const nextPoise = Math.max(0, guard.poise - amount);
      const broke = nextPoise <= 0 && guard.poise > 0;
      const gs = trySet(world, target, Guard, broke ? { poise: 0, blocking: false, parryLeftTicks: 0 } : { poise: nextPoise });
      if (!gs.ok) return gs;
      if (broke) {
        poiseBroken = true;
        poiseBreakTicks = guard.poiseBreakTicks;
      }
    }
  } else if (guard && guard.maxPoise > 0 && !bypassInvulnerability) {
    const nextPoise = Math.max(0, guard.poise - amount);
    const broke = nextPoise <= 0 && guard.poise > 0;
    const gs = trySet(world, target, Guard, { poise: nextPoise });
    if (!gs.ok) return gs;
    if (broke) {
      poiseBroken = true;
      poiseBreakTicks = guard.poiseBreakTicks;
    }
  }

  const left = Math.max(0, health.value - effectiveAmount);
  const dead = left <= 0;
  const hs = trySet(world, target, Health, { value: left, dead });
  if (!hs.ok) return hs;
  let knockback: V3 = ZERO3;
  if (hurt) {
    const changes: Partial<HurtValue> = {};
    if (hurt.invulnerableTicks > 0) changes.invulnerableUntil = tick + hurt.invulnerableTicks;
    const stagger = poiseBroken ? Math.max(hurt.staggerTicks, poiseBreakTicks) : hurt.staggerTicks;
    if (stagger > 0) changes.staggeredUntil = Math.max(hurt.staggeredUntil, tick + stagger);
    if (changes.invulnerableUntil !== undefined || changes.staggeredUntil !== undefined) {
      const us = trySet(world, target, Hurt, changes);
      if (!us.ok) return us;
    }
    if (hurt.knockback > 0) {
      // og.combat pushes the target with it the tick after (pushKnockedBack): the caller declares no mover.
      knockback = { x: -normal.x * hurt.knockback, y: -normal.y * hurt.knockback, z: -normal.z * hurt.knockback };
    }
  }
  const ed = tryEmit(world, Damaged, { target, source, move, swing, amount: effectiveAmount, health: left, point, knockback, zone, overTime });
  if (!ed.ok) return ed;
  if (poiseBroken) {
    const eb = tryEmit(world, PoiseBroken, { entity: target, source });
    if (!eb.ok) return eb;
  }
  if (dead) {
    const ek = tryEmit(world, Died, { entity: target, source });
    if (!ek.ok) return ek;
  }
  return { ok: true, value: true };
}

/** og.combat.damage (IDL `host false`): hitscan, hazard, DoT and scripted damage under the same Health/Hurt/Guard rules. */
export function damage(world: World, desc?: DamageInput): Done<boolean> {
  const t = (world.resource as (token: Token) => Got<{ tick: number }>)(Time);
  const tick = t.ok ? t.value.tick : 0;
  return applyDamage(
    world,
    tick,
    desc?.target ?? (0 as Entity),
    desc?.amount ?? 0,
    desc?.source ?? (0 as Entity),
    desc?.move ?? (0 as Entity),
    desc?.swing ?? 0,
    desc?.point ?? ZERO3,
    desc?.normal ?? ZERO3,
    desc?.zone ?? 0,
    desc?.bypassInvulnerability === true,
    0 as Entity,
    desc?.overTime === true,
  );
}

/** og.combat.heal (IDL `host false`): restore health up to og.Health.max (when max > 0), optionally reviving. */
export function heal(world: World, desc?: HealInput): Done<number> {
  const amount = desc?.amount ?? 0;
  if (!Number.isFinite(amount) || amount < 0) {
    return { ok: false, reason: `og.combat: heal amount must be finite and >= 0, got ${amount}` };
  }
  const target = desc?.target ?? (0 as Entity);
  if (!target || amount === 0) return { ok: true, value: 0 };
  const health = get<HealthValue>(world, target, Health);
  if (!health) return { ok: true, value: 0 };
  if (health.dead && !desc?.revive) return { ok: true, value: 0 };
  const raw = health.value + amount;
  const next = health.max > 0 ? Math.min(health.max, raw) : raw;
  const restored = Math.max(0, next - health.value);
  if (restored > 0 || (health.dead && desc?.revive)) {
    const hs = trySet(world, target, Health, { value: next, dead: next <= 0 });
    if (!hs.ok) return hs;
  }
  return { ok: true, value: restored };
}

/** A hit's damage taken from its target, scaled by hit-zone multiplier. */
function strike(world: World, tick: number, hit: HitValue, baseAmount: number, source: Entity, move: Entity): boolean {
  const mult = Number.isFinite(hit.multiplier) && hit.multiplier > 0 ? hit.multiplier : 1;
  const r = applyDamage(world, tick, hit.target, baseAmount * mult, source, move, hit.swing, hit.point, hit.normal, hit.zone ?? 0, false, hit.volume);
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** Step each Guard component: rising edge opens parry window; ticks down parryLeftTicks and regens poise. */
function stepGuards(world: World, dt: number): void {
  const moving = dt > 0;
  for (const e of listEntities(world, "og.Guard")) {
    const g = get<GuardValue>(world, e, Guard);
    if (!g) continue;
    let parryLeft = g.parryLeftTicks;
    let poise = g.poise;
    if (g.blocking && !g.wasBlocking) {
      parryLeft = g.parryTicks;
    } else if (!g.blocking) {
      parryLeft = 0;
    } else if (moving && parryLeft > 0) {
      parryLeft -= 1;
    }
    if (moving && g.maxPoise > 0 && g.poiseRegen > 0 && poise < g.maxPoise) {
      poise = Math.min(g.maxPoise, poise + g.poiseRegen * dt);
    }
    if (parryLeft !== g.parryLeftTicks || g.blocking !== g.wasBlocking || poise !== g.poise) {
      set(world, e, Guard, { parryLeftTicks: parryLeft, wasBlocking: g.blocking, poise });
    }
  }
}

/**
 * Last tick's hits, in event order: a projectile's takes its damage, stops on
 * solid colliders when `stopOnCollider` is set, and counts towards its pierce
 * when it took damage; any other takes the damage of its owner's swing.
 */
function resolveHits(world: World, tick: number): void {
  const shots = new Map<Entity, { p: ProjectileValue; struck: number; spent: boolean }>();
  for (const hit of world.events(HitEvent as never) as unknown as readonly HitValue[]) {
    let shot = shots.get(hit.volume);
    if (!shot) {
      const p = get<ProjectileValue>(world, hit.volume, Projectile);
      if (p) shots.set(hit.volume, (shot = { p, struck: p.struck, spent: false }));
    }
    if (shot) {
      const { p } = shot;
      if (hit.target === p.shooter || shot.spent || (p.pierce > 0 && shot.struck >= p.pierce)) continue;
      if (p.stopOnCollider && !hit.hurt) {
        shot.spent = true;
        continue;
      }
      if (strike(world, tick, hit, p.damage, p.shooter || hit.owner, 0 as Entity)) shot.struck += 1;
      continue;
    }
    const attack = get<AttackValue>(world, hit.owner, Attack);
    if (!attack || attack.swing !== hit.swing) continue;
    const move = get<MoveValue>(world, attack.swingMove, AttackMove);
    if (move) strike(world, tick, hit, move.damage, hit.owner, attack.swingMove);
  }
  for (const [e, { p, struck, spent }] of shots) {
    if (spent || (p.pierce > 0 && struck >= p.pierce)) {
      const d = world.despawn(e);
      if (!d.ok) throw new Error(`og.combat: ${d.reason}`);
    } else if (struck !== p.struck) set(world, e, Projectile, { struck });
  }
}

/** One attacker's tick: its move advanced, a link taken, its volumes set. */
function play(world: World, e: Entity, tick: number, moving: boolean): void {
  const a = get<AttackValue>(world, e, Attack);
  if (!a) return;
  let move = a.move;
  let t = a.tick;
  let swing = a.swing;
  let next = a.next;
  let swingMove = a.swingMove;
  let m = get<MoveValue>(world, move, AttackMove);
  if (m && moving) {
    t += 1;
    if (t >= total(m)) {
      move = 0 as Entity;
      t = 0;
      m = null;
    }
  }
  if (!m) {
    move = 0 as Entity;
    t = 0;
  }
  const startable = (to: Entity) => {
    const n = get<MoveValue>(world, to, AttackMove);
    return n && total(n) > 0 ? n : null;
  };
  const start = (to: Entity, n: MoveValue) => {
    move = to;
    m = n;
    t = 0;
    swing += 1;
    swingMove = to;
  };
  const hurt = get<HurtValue>(world, e, Hurt);
  if (hurt && tick < hurt.staggeredUntil) {
    move = 0 as Entity;
    m = null;
    t = 0;
    next = 0 as Entity;
  } else if (next) {
    const n = startable(next);
    if (n) start(next, n);
    next = 0 as Entity;
  } else if (moving) {
    const links = m ? m.links : a.starters;
    for (const l of links) {
      const link = get<LinkValue>(world, l, AttackLink);
      if (!link || !link.action) continue;
      if (m && !(t >= link.open && t < link.close)) continue;
      const n = startable(link.to);
      if (!n) continue;
      if (calls.input.consume(world as unknown as W, link.action)) {
        start(link.to, n);
        break;
      }
    }
  }
  const phase = phaseOf(m, t);
  const cancelable = !m || (t >= m.cancelOpen && t < m.cancelClose);
  if (move !== a.move || next !== a.next || t !== a.tick || swing !== a.swing || phase !== a.phase || cancelable !== a.cancelable || swingMove !== a.swingMove) {
    set(world, e, Attack, { move, next, tick: t, swing, swingMove, phase, cancelable });
  }
  a.volumes.forEach((v, i) => {
    const hv = get<VolumeValue>(world, v, HitVolume);
    if (!hv) return;
    const active = phase === "active" && i < 32 && ((m!.volumes >>> i) & 1) === 1;
    if (hv.active !== active || hv.owner !== e || hv.swing !== swing) set(world, v, HitVolume, { active, owner: e, swing });
  });
}

/** og.combat: step guards, resolve last tick's hits, then step each attacker in entity order (unbounded). */
export const combatStep = defineSystem(
  "og.combat",
  {
    reads: [AttackMove, AttackLink, HitEvent, Transform, HurtVolume],
    writes: [
      Attack,
      Health,
      Hurt,
      Guard,
      HitVolume,
      Projectile,
      CharacterController,
      PlatformerController,
      Velocity,
      NavAgent,
      Damaged,
      Died,
      Parried,
      PoiseBroken,
    ],
  },
  (_q: unknown, time: { tick: number; scaledDt: number }, world: World) => {
    pushKnockedBack(world);
    holdStaggered(world, time.tick);
    stepGuards(world, time.scaledDt);
    resolveHits(world, time.tick);
    const moving = time.scaledDt > 0;
    for (const e of listEntities(world, "og.Attack")) play(world, e, time.tick, moving);
  },
);

/** og.projectiles: integrates Projectile velocity, gravity and lifetimeTicks while time moves. */
export const projectilesStep = defineSystem(
  "og.projectiles",
  { reads: [], writes: [Transform, Projectile], after: ["og.combat"] },
  (
    q: {
      archetypes(): readonly {
        count: number;
        entities: Uint32Array;
        column(t: Token): Record<string, Float32Array | Uint32Array>;
      }[];
    },
    time: { scaledDt: number },
    world: World,
  ) => {
    const dt = time.scaledDt;
    if (!(dt > 0)) return;
    const remove: Entity[] = [];
    for (const a of q.archetypes()) {
      const n = a.count;
      if (n === 0) continue;
      const ents = a.entities;
      const pos = a.column(Transform).position as Float32Array;
      const proj = a.column(Projectile);
      const vel = proj.velocity as Float32Array;
      const grav = proj.gravity as Float32Array;
      const life = proj.lifetimeTicks as Uint32Array;
      const age = proj.ageTicks as Uint32Array;
      for (let i = 0; i < n; i++) {
        const i3 = i * 3;
        const vx = vel[i3]!;
        const vy0 = vel[i3 + 1]!;
        const vz = vel[i3 + 2]!;
        const g = grav[i]!;
        const lt = life[i]!;
        const hasVel = vx !== 0 || vy0 !== 0 || vz !== 0;
        const hasGrav = g !== 0;
        const hasLife = lt > 0;
        if (!hasVel && !hasGrav && !hasLife) continue;
        if (hasLife && age[i]! + 1 >= lt) {
          remove.push((ents[i * 2]! + ents[i * 2 + 1]! * 4294967296) as Entity);
          continue;
        }
        const vy = hasGrav ? vy0 - g * dt : vy0;
        if (hasVel || hasGrav) {
          pos[i3] = pos[i3]! + vx * dt;
          pos[i3 + 1] = pos[i3 + 1]! + vy * dt;
          pos[i3 + 2] = pos[i3 + 2]! + vz * dt;
        }
        if (hasGrav) vel[i3 + 1] = vy;
        if (hasLife) age[i] = age[i]! + 1;
      }
    }
    remove.sort((x, y) => (x as number) - (y as number));
    for (const e of remove) {
      const d = world.despawn(e);
      if (!d.ok) throw new Error(`og.projectiles: ${d.reason}`);
    }
  },
);

export const combat: readonly SystemToken[] = Object.freeze([combatStep, projectilesStep]);

/** og.combat's functions (IDL `host false`). */
export const combatModule = Object.freeze({ damage, heal });
