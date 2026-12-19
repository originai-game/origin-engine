// og.systems.abilities (IDL `abilities`): an og.Ability is used on a press
// of its action (og.input.consume, only when it can be used) or by
// og.abilities.use, checking optional tag gates (`requireTag`/`blockTag`),
// running optional cast/channel ticks (`castTicks`/`channelTicks`, cancelled
// when `interruptible` and `blockTag` appears), spending a charge, its lock
// and its cost from its pool (an og.Stat's base), and reporting og.AbilityUsed.
// Entities are enumerated via `og.play.entitiesWith` with no entity cap.
//
// To change a rule, copy this file into the game and list the copies in
// GameDesc.systems instead of og.systems.abilities.

import type { AbilityView, Entity, StatusView, World } from "@origingame/engine";
import { calls, defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const Ability = T.Ability!;
const AbilityUsed = T.AbilityUsed!;
const Stat = T.Stat!;
const Modifier = T.Modifier!;
const Status = T.Status!;
const StatusTicked = T.StatusTicked!;
const Parent = T.Parent!;

type W = { readonly id: number };
type Got<V> = { ok: true; value: V } | { ok: false; reason?: string };
type Done = { ok: true; value: undefined } | { ok: false; reason: string };

interface AbilityValue {
  owner: Entity;
  action: string;
  maxCharges: number;
  charges: number;
  rechargeTicks: number;
  rechargedTicks: number;
  lockTicks: number;
  lockLeftTicks: number;
  pool: Entity;
  cost: number;
  castTicks: number;
  castingTicks: number;
  channelTicks: number;
  channelingTicks: number;
  interruptible: boolean;
  requireTag: string;
  blockTag: string;
}
interface StatValue {
  base: number;
  value: number;
  computed: boolean;
}
interface ModifierValue {
  stat: Entity;
  op: "add" | "percent" | "multiply";
  amount: number;
}
interface StatusValue {
  kind: string;
  stacking: "refresh" | "stack" | "strongest";
  ticks: number;
  stacks: number;
  maxStacks: number;
  strength: number;
  periodTicks: number;
  periodElapsedTicks: number;
  applied: boolean;
}

function get<V>(world: World, e: Entity, token: Token): V | null {
  if (!e) return null;
  const r = (world.get as (e: Entity, t: Token) => Got<V>)(e, token);
  return r.ok ? r.value : null;
}

function set(world: World, e: Entity, token: Token, value: object): void {
  const r = (world.set as (e: Entity, t: Token, v: object) => Got<unknown>)(e, token, value);
  if (!r.ok) throw new Error(`og.abilities: ${r.reason}`);
}

function listEntities(world: World, component: string): readonly Entity[] {
  const r = calls.play.entitiesWith(world as unknown as W, component) as Got<Entity[]>;
  if (!r.ok) throw new Error(`og.abilities: ${r.reason}`);
  return r.value;
}

function ownerOf(world: World, ability: Entity, a: AbilityValue): Entity {
  return a.owner || get<{ entity: Entity }>(world, ability, Parent)?.entity || ability;
}

/** Why an ability cannot be used now, or null when it can. */
function blocked(world: World, ability: Entity, a: AbilityValue): string | null {
  if (a.maxCharges <= 0) return "it has no charges (maxCharges is 0)";
  if (a.charges === 0) return "it has no charge";
  if (a.lockLeftTicks > 0) return `it is locked for ${a.lockLeftTicks} more ticks`;
  if (a.castingTicks > 0) return `it is casting (${a.castingTicks} ticks remaining)`;
  if (a.channelingTicks > 0) return `it is channeling (${a.channelingTicks} ticks remaining)`;
  if (a.pool && a.cost > 0) {
    const pool = get<StatValue>(world, a.pool, Stat);
    if (!pool) return `its pool ${a.pool} has no og.Stat`;
    if (pool.value < a.cost) return `its pool holds ${pool.value}, under its cost of ${a.cost}`;
  }
  const owner = ownerOf(world, ability, a);
  if (a.requireTag && !calls.play.tagHas(world as unknown as W, owner, a.requireTag)) {
    return `its owner lacks required tag "${a.requireTag}"`;
  }
  if (a.blockTag && calls.play.tagHas(world as unknown as W, owner, a.blockTag)) {
    return `its owner carries blocking tag "${a.blockTag}"`;
  }
  // One body casts one thing: an ability with a cast time waits while its owner casts or channels another.
  if (a.castTicks > 0) {
    for (const other of listEntities(world, "og.Ability")) {
      if (other === ability) continue;
      const o = get<AbilityValue>(world, other, Ability);
      if (o && (o.castingTicks > 0 || o.channelingTicks > 0) && ownerOf(world, other, o) === owner) {
        return `its owner is casting the ability ${other}`;
      }
    }
  }
  return null;
}

function commitAbility(world: World, ability: Entity, a: AbilityValue): Done {
  if (a.pool && a.cost > 0) {
    const pool = get<StatValue>(world, a.pool, Stat);
    if (!pool || pool.value < a.cost) {
      return { ok: false, reason: `og.abilities: the ability ${ability} cannot commit: insufficient pool` };
    }
    set(world, a.pool, Stat, { base: pool.base - a.cost, value: pool.value - a.cost });
  }
  const nextCharges = a.charges > 0 ? a.charges - 1 : 0;
  set(world, ability, Ability, {
    charges: nextCharges,
    lockLeftTicks: a.lockTicks,
    castingTicks: 0,
    channelingTicks: a.channelTicks,
  });
  const owner = ownerOf(world, ability, a);
  (world.emit as (t: Token, v: object) => Got<unknown>)(AbilityUsed, { ability, owner });
  return { ok: true, value: undefined };
}

export function ready(world: World, ability: Entity): boolean {
  const a = get<AbilityValue>(world, ability, Ability);
  return a !== null && blocked(world, ability, a) === null;
}

export function use(world: World, ability: Entity): Done {
  const a = get<AbilityValue>(world, ability, Ability);
  if (!a) return { ok: false, reason: `og.abilities: entity ${ability} has no og.Ability` };
  const why = blocked(world, ability, a);
  if (why) return { ok: false, reason: `og.abilities: the ability ${ability} cannot be used: ${why}` };
  if (a.castTicks > 0) {
    set(world, ability, Ability, { castingTicks: a.castTicks });
    return { ok: true, value: undefined };
  }
  return commitAbility(world, ability, a);
}

/** One ability's tick: interrupts, lock/recharge, cast/channel, then input press. */
function stepAbility(world: World, e: Entity, moving: boolean): void {
  const a = get<AbilityValue>(world, e, Ability);
  if (!a) return;
  let { charges, rechargedTicks: recharge, lockLeftTicks: lock, castingTicks: casting, channelingTicks: channeling } = a;
  const owner = ownerOf(world, e, a);
  if ((casting > 0 || channeling > 0) && a.interruptible && a.blockTag && calls.play.tagHas(world as unknown as W, owner, a.blockTag)) {
    casting = 0;
    channeling = 0;
  }
  let finishedCast = false;
  if (moving) {
    if (lock > 0) lock -= 1;
    if (charges < a.maxCharges && a.rechargeTicks > 0) {
      recharge += 1;
      if (recharge >= a.rechargeTicks) {
        charges += 1;
        recharge = 0;
      }
    }
    if (casting > 0) {
      casting -= 1;
      if (casting === 0) finishedCast = true;
    } else if (channeling > 0) {
      channeling -= 1;
    }
  }
  if (charges >= a.maxCharges) recharge = 0;
  if (
    charges !== a.charges ||
    recharge !== a.rechargedTicks ||
    lock !== a.lockLeftTicks ||
    casting !== a.castingTicks ||
    channeling !== a.channelingTicks
  ) {
    set(world, e, Ability, {
      charges,
      rechargedTicks: recharge,
      lockLeftTicks: lock,
      castingTicks: casting,
      channelingTicks: channeling,
    });
  }
  if (finishedCast) {
    const fresh = get<AbilityValue>(world, e, Ability);
    if (fresh && fresh.charges > 0 && (!fresh.blockTag || !calls.play.tagHas(world as unknown as W, owner, fresh.blockTag))) {
      commitAbility(world, e, fresh);
    }
    return;
  }
  const latest: AbilityValue = {
    ...a,
    charges,
    rechargedTicks: recharge,
    lockLeftTicks: lock,
    castingTicks: casting,
    channelingTicks: channeling,
  };
  if (a.action && a.maxCharges > 0 && blocked(world, e, latest) === null && calls.input.consume(world as unknown as W, a.action)) {
    const r = use(world, e);
    if (!r.ok) throw new Error(r.reason);
  }
}

/** Merges each target's statuses of one kind, fires periodic ticks, then counts them down: the statuses it despawned. */
function stepStatuses(world: World, list: readonly Entity[], moving: boolean): Set<Entity> {
  const gone = new Set<Entity>();
  const drop = (e: Entity) => {
    gone.add(e);
    const d = world.despawn(e);
    if (!d.ok) throw new Error(`og.abilities: ${d.reason}`);
  };
  const values = new Map<Entity, StatusValue>();
  for (const e of list) {
    const s = get<StatusValue>(world, e, Status);
    if (s) values.set(e, s);
  }
  const key = (e: Entity, s: StatusValue) => (s.kind ? `${get<{ entity: Entity }>(world, e, Parent)?.entity ?? 0}:${s.kind}` : "");
  const kept = new Map<string, Entity>();
  for (const [e, s] of values) if (s.applied && key(e, s) && !kept.has(key(e, s))) kept.set(key(e, s), e);
  for (const [e, s] of values) {
    if (s.applied) continue;
    const k = key(e, s);
    const firstOf = k ? kept.get(k) : undefined;
    if (firstOf === undefined) {
      s.applied = true;
      if (k) kept.set(k, e);
      set(world, e, Status, { applied: true });
      continue;
    }
    const old = values.get(firstOf)!;
    if (old.stacking === "strongest" && s.strength > old.strength) {
      drop(firstOf);
      s.applied = true;
      kept.set(k, e);
      set(world, e, Status, { applied: true });
      continue;
    }
    if (old.stacking === "stack") old.stacks = old.maxStacks > 0 ? Math.max(old.stacks, Math.min(old.stacks + s.stacks, old.maxStacks)) : old.stacks;
    if (old.stacking !== "strongest" || s.strength === old.strength) old.ticks = s.ticks;
    set(world, firstOf, Status, { stacks: old.stacks, ticks: old.ticks });
    drop(e);
  }
  if (!moving) return gone;
  for (const [e, s] of values) {
    if (gone.has(e)) continue;
    let elapsed = s.periodElapsedTicks;
    let periodChanged = false;
    if (s.periodTicks > 0) {
      elapsed += 1;
      if (elapsed >= s.periodTicks) {
        elapsed = 0;
        const target = get<{ entity: Entity }>(world, e, Parent)?.entity ?? (0 as Entity);
        const er = (world.emit as (t: Token, v: object) => Got<unknown>)(StatusTicked, {
          status: e,
          target,
          kind: s.kind,
          stacks: s.stacks,
          strength: s.strength,
        });
        if (!er.ok) throw new Error(`og.abilities: ${er.reason}`);
      }
      periodChanged = elapsed !== s.periodElapsedTicks;
    }
    if (s.ticks === 1) {
      drop(e);
    } else if (s.ticks > 1 || periodChanged) {
      const patch: Partial<StatusValue> = {};
      if (s.ticks > 1) patch.ticks = s.ticks - 1;
      if (periodChanged) patch.periodElapsedTicks = elapsed;
      set(world, e, Status, patch);
    }
  }
  return gone;
}

/** Each stat's value: its base, plus its adds, times 1 + its percents' sum, times 1 + each multiply. */
function stepStats(world: World, stats: readonly Entity[], modifiers: readonly Entity[], gone: ReadonlySet<Entity>): void {
  const by = new Map<Entity, { add: number[]; percent: number[]; multiply: number[] }>();
  for (const e of modifiers) {
    const m = get<ModifierValue>(world, e, Modifier);
    if (!m || !m.stat || m.amount === 0) continue;
    let times = 1;
    const parent = get<{ entity: Entity }>(world, e, Parent)?.entity ?? (0 as Entity);
    const status = get<StatusValue>(world, parent, Status);
    if (status) {
      if (gone.has(parent)) continue;
      times = status.stacks;
    }
    if (times === 0) continue;
    let list = by.get(m.stat);
    if (!list) by.set(m.stat, (list = { add: [], percent: [], multiply: [] }));
    list[m.op].push(m.amount * times);
  }
  const up = (a: number, b: number) => a - b;
  for (const e of stats) {
    const s = get<StatValue>(world, e, Stat);
    if (!s) continue;
    const m = by.get(e);
    let v = s.base;
    if (m) {
      for (const x of m.add.sort(up)) v += x;
      let percent = 0;
      for (const x of m.percent.sort(up)) percent += x;
      v *= 1 + percent;
      for (const x of m.multiply.sort(up)) v *= 1 + x;
    }
    if (!s.computed || Math.fround(v) !== s.value) set(world, e, Stat, { value: v, computed: true });
  }
}

/** og.abilities: each ability in entity order, then statuses, then stats (unbounded). */
export const abilitiesStep = defineSystem(
  "og.abilities",
  { reads: [Modifier, Parent], writes: [Ability, Stat, Status, AbilityUsed, StatusTicked] },
  (_q: unknown, time: { scaledDt: number }, world: World) => {
    const moving = time.scaledDt > 0;
    for (const e of listEntities(world, "og.Ability")) stepAbility(world, e, moving);
    const gone = stepStatuses(world, listEntities(world, "og.Status"), moving);
    stepStats(world, listEntities(world, "og.Stat"), listEntities(world, "og.Modifier"), gone);
  },
);

export const abilities: readonly SystemToken[] = Object.freeze([abilitiesStep]);

/** A stat's value, its base before og.systems.abilities computed it, or `fallback` without one. */
export function statValue(world: World, stat: Entity | null, fallback: number): number {
  const s = stat === null ? null : get<StatValue>(world, stat, Stat);
  if (!s) return fallback;
  return s.computed ? s.value : s.base;
}

/** The world's tick rate (og.Time.rate). */
function rate(world: World): number {
  const time = (world.resource as (t: Token) => Got<{ rate: number }>)(T.Time!);
  return time.ok && time.value.rate > 0 ? time.value.rate : 60;
}

/** og.abilities.view: an ability as a slot shows it. */
export function view(world: World, ability: Entity): AbilityView | null {
  const a = get<AbilityValue>(world, ability, Ability);
  if (!a) return null;
  const hz = rate(world);
  let left = 0;
  let whole = 0;
  if (a.charges === 0 && a.rechargeTicks > 0) {
    left = Math.max(0, a.rechargeTicks - a.rechargedTicks);
    whole = a.rechargeTicks;
  } else if (a.lockLeftTicks > 0) {
    left = a.lockLeftTicks;
    whole = Math.max(a.lockTicks, a.lockLeftTicks);
  }
  const pool = a.pool && a.cost > 0 ? get<StatValue>(world, a.pool, Stat) : null;
  return {
    action: a.action,
    cooldown: left / hz,
    cooldownMax: whole / hz,
    charges: a.charges,
    maxCharges: a.maxCharges,
    cost: a.cost,
    unaffordable: pool !== null && pool.value < a.cost,
    ready: blocked(world, ability, a) === null,
  };
}

/** og.abilities.statuses: the applied statuses on a target. */
export function statuses(world: World, target: Entity): StatusView[] {
  const hz = rate(world);
  const out: StatusView[] = [];
  for (const e of [...world.children(target)].sort((a, b) => (a as number) - (b as number))) {
    const s = get<StatusValue>(world, e, Status);
    if (!s || !s.applied) continue;
    out.push({ id: String(e), status: e, kind: s.kind, stacks: s.stacks, remaining: s.ticks / hz, strength: s.strength });
  }
  return out;
}

/** og.abilities' functions (IDL `host false`). */
export const abilitiesModule = Object.freeze({ ready, use, view, statuses, statValue });
