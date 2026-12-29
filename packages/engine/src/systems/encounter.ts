// og.systems.encounter (IDL `encounter`). og.respawn brings each og.Respawn
// back at its own last og.RespawnPoint. og.encounter counts who lives, reads
// how the players fare, spends each running encounter's wave at places that
// pass every check, steps the goals, and ends the encounter.
//
// Everything it decides follows from world state: the places are drawn on
// forks of og.Rng labelled by the encounter and its count of draws, and what
// a player sees is asked of the colliders, never of a camera.
//
// To change a rule, copy this file into the game and list the copies in
// GameDesc.systems instead of og.systems.encounter.

import type { EncounterView, Entity, GoalView, RngStream, World } from "@origingame/engine";
import { calls, defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";
import { math } from "../math.ts";
import { rotate } from "./cameras.ts";
import { heal } from "./combat.ts";
import { count as itemCount } from "./inventory.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const Encounter = T.Encounter!;
const EncounterWave = T.EncounterWave!;
const EncounterKind = T.EncounterKind!;
const EncounterSpawns = T.EncounterSpawns!;
const EncounterPacing = T.EncounterPacing!;
const EncounterMember = T.EncounterMember!;
const EncounterPlayer = T.EncounterPlayer!;
const Goal = T.Goal!;
const Respawn = T.Respawn!;
const RespawnPoint = T.RespawnPoint!;
const EncounterEnded = T.EncounterEnded!;
const EncounterWaveStarted = T.EncounterWaveStarted!;
const GoalChanged = T.GoalChanged!;
const Respawned = T.Respawned!;
const Spot = T.Spot!;
const Transform = T.Transform!;
const Health = T.Health!;
const Hurt = T.Hurt!;
const NavAgent = T.NavAgent!;
const NavFilter = T.NavFilter!;
const Door = T.Door!;
const Velocity = T.Velocity!;
const Collector = T.Collector!;
const Container = T.Container!;
const ItemStack = T.ItemStack!;
const Rng = T.Rng!;

type W = { readonly id: number };
type V3 = { x: number; y: number; z: number };
type Q = { x: number; y: number; z: number; w: number };
type Got<V> = { ok: true; value: V } | { ok: false; reason?: string };

/** SpawnRefusal, in the order the checks run. */
const REFUSALS = ["none", "noPlace", "near", "far", "full", "unwalkable", "blocked", "seen", "unreachable"] as const;
type Refusal = (typeof REFUSALS)[number];
/** How EncounterView.held says each. */
const WORDS: Record<Refusal, string> = {
  none: "",
  noPlace: "no place to try: no og.Spot row of that kind, or neither a table nor a nav with a maxDistance",
  near: "nearer to a player than minDistance",
  far: "further from every player than maxDistance",
  full: "taken by others",
  unwalkable: "not on the nav",
  blocked: "a collider in the way",
  seen: "in a player's sight",
  unreachable: "without a path to a player",
};
/** Ticks until a group no place was found for tries again. */
const RETRY = 10;
/** As far from where it last moved as this, squared, an enemy is not stranded. */
const MOVED = 0.25;
/** A body is tested this far off the ground, so the floor it stands on is not in its way. */
const LIFT = 0.1;
/** Metres off the nav a player may be and still be walked to: sat on a chair, or close to a wall. */
const BESIDE = 1;
/** Metres each body of a group has, over its diameter. */
const ELBOW = 1.1;
const NAV_ARRIVED = 2;
const NAV_ON_LINK = 5;
const NAV_AT_DOOR = 6;
const QUERY_FIXED = 2;

interface EncounterValue {
  waves: Entity[];
  active: boolean;
  endless: boolean;
  growth: number;
  maxAlive: number;
  perPlayer: number;
  strandedTicks: number;
  state: "waiting" | "running" | "won" | "lost";
  wave: number;
  waveTicks: number;
  purse: number;
  wait: number;
  spent: boolean;
  alive: number;
  spawned: number;
  moved: number;
  refusal: Refusal;
  refusedTicks: number;
  refused: number[];
  draws: number;
}
interface WaveValue {
  kinds: Entity[];
  budget: number;
  income: number;
  incomeTicks: number;
  restTicks: number;
  group: number;
  everyTicks: number;
  nextAtAlive: number;
  nextAfterTicks: number;
  spawns: Entity;
}
interface KindValue {
  cost: number;
  weight: number;
  fromWave: number;
  maxAlive: number;
  radius: number;
  height: number;
  opensDoors: boolean;
  alive: number;
  spawned: number;
}
interface SpawnsValue {
  table: string;
  place: string;
  origin: V3;
  nav: number;
  minDistance: number;
  maxDistance: number;
  sight: number;
  sightCone: number;
  mask: number;
  tries: number;
}
interface PacingValue {
  missingHealth: number;
  recentHurt: number;
  killRate: number;
  fade: number;
  eager: number;
  calm: number;
  restAt: number;
  resumeAt: number;
  stress: number;
  pace: number;
  resting: boolean;
  restedTicks: number;
  maxRestTicks: number;
  kills: number;
}
interface GoalValue {
  kind: GoalView["kind"];
  encounter: Entity;
  after: Entity;
  optional: boolean;
  target: number;
  ticks: number;
  of: Entity;
  item: number;
  subject: Entity;
  size: V3;
  spot: number;
  everyone: boolean;
  contested: boolean;
  decay: number;
  limitTicks: number;
  quest: string;
  step: string;
  state: GoalView["state"];
  count: number;
  elapsedTicks: number;
  base: number;
  told: number;
}
interface RespawnValue {
  lives: number;
  waitTicks: number;
  safeTicks: number;
  health: number;
  radius: number;
  height: number;
  position: V3;
  yaw: number;
  point: Entity;
  placed: boolean;
  downTicks: number;
  out: boolean;
}
interface PointValue {
  size: V3;
  spot: number;
  order: number;
  save: string;
  taken: boolean;
}
interface SpotValue {
  kind: string;
  position: V3;
  yaw: number;
  size: V3;
  capacity: number;
}
interface PoseValue {
  position: V3;
  quaternion: Q;
}
interface HealthValue {
  value: number;
  max: number;
  dead: boolean;
}

/** A box standing on `at` turned about +Y, or a disc of `disc` metres: where one may stand, or be looked for. */
interface Area {
  at: V3;
  yaw: number;
  size: V3;
  disc: number;
  capacity: number;
}
/** An enemy that lives. */
interface Living {
  entity: Entity;
  encounter: Entity;
  kind: Entity;
  at: V3;
  radius: number;
  stranded: number;
  /** The shut door it waits at: its agent's navmesh and the link there. */
  door: { nav: number; link: number } | null;
}
/** A player. */
interface Someone {
  entity: Entity;
  at: V3;
  eye: V3;
  forward: V3;
  dead: boolean;
  out: boolean;
  missing: number;
  hurt: number;
}
interface View {
  count: number;
  entities: Uint32Array;
  has(t: Token): boolean;
  column(t: Token): Record<string, Float32Array | Uint32Array | Uint8Array>;
  release(): void;
}

function get<V>(world: World, e: Entity, token: Token): V | null {
  if (!e) return null;
  const r = (world.get as (e: Entity, t: Token) => Got<V>)(e, token);
  return r.ok ? r.value : null;
}

function must<V>(r: unknown): V {
  const g = r as Got<V>;
  if (!g.ok) throw new Error(`og.encounter: ${g.reason}`);
  return g.value;
}

function set(world: World, e: Entity, token: Token, value: object): void {
  must((world.set as (e: Entity, t: Token, v: object) => unknown)(e, token, value));
}

function emit(world: World, event: Token, value: object): void {
  must((world.emit as (t: Token, v: object) => unknown)(event, value));
}

function listEntities(world: World, component: string): readonly Entity[] {
  return must<Entity[]>(calls.play.entitiesWith(world as unknown as W, component));
}

/** How far off an area's floor and ceiling feet still count as in it, metres: ground is not level, nor a controller's skin. */
const SLACK = 0.25;
/** The entity a column's row holds: two u32 words, index then generation. */
const handle = (words: ArrayLike<number>, row: number): Entity => (words[row * 2]! + words[row * 2 + 1]! * 4294967296) as Entity;
const clamp01 = (x: number): number => Math.min(1, Math.max(0, x));
const yawOf = (q: Q): number => {
  const f = rotate(q, { x: 0, y: 0, z: 1 });
  return math.atan2(f.x, f.z);
};
const turned = (yaw: number): Q => ({ x: 0, y: math.sin(yaw / 2), z: 0, w: math.cos(yaw / 2) });
const distance = (a: V3, b: V3): number => Math.sqrt((a.x - b.x) ** 2 + (a.y - b.y) ** 2 + (a.z - b.z) ** 2);

function within(area: Area, p: V3): boolean {
  const dx = p.x - area.at.x;
  const dz = p.z - area.at.z;
  if (area.disc > 0) return dx * dx + dz * dz <= area.disc * area.disc;
  const s = math.sin(area.yaw);
  const c = math.cos(area.yaw);
  const up = p.y - area.at.y;
  return 2 * Math.abs(dx * c - dz * s) <= area.size.x && 2 * Math.abs(dx * s + dz * c) <= area.size.z && up >= -SLACK && up <= area.size.y + SLACK;
}

const spotOf = (world: World, row: number): SpotValue => must((calls.table.get as (w: W, row: number, t: Token) => unknown)(world as unknown as W, row, Spot));

/** The area of a goal or a respawn point: its own box, or the og.Spot it names, in the frame of its og.Transform. */
function areaOf(world: World, e: Entity, { size, spot }: { size: V3; spot: number }): Area | null {
  const pose = get<PoseValue>(world, e, Transform);
  if (!pose) return null;
  const area = { at: pose.position, yaw: yawOf(pose.quaternion), size, disc: 0, capacity: Infinity };
  if (!spot) return area;
  const s = spotOf(world, spot);
  const off = rotate(pose.quaternion, s.position);
  const at = { x: area.at.x + off.x, y: area.at.y + off.y, z: area.at.z + off.z };
  return { ...area, at, yaw: area.yaw + s.yaw, size: s.size.x === 0 && s.size.z === 0 ? size : s.size };
}

// ── places ───────────────────────────────────────────────────────────────

/** Looks for places for one encounter in one tick, and counts what refused them. */
class Search {
  readonly refused: number[] = REFUSALS.map(() => 0);
  /** Where the last one was placed: the rest of its group tries there first. */
  #near: Area | null = null;
  #spots: SpotValue[] | null = null;

  private readonly world: World;
  private readonly rule: SpawnsValue | null;
  private readonly rng: RngStream;
  private readonly players: readonly Someone[];
  private readonly living: Living[];
  private readonly encounter: Entity;
  private readonly group: number;

  constructor(world: World, rule: SpawnsValue | null, rng: RngStream, players: readonly Someone[], living: Living[], encounter: Entity, group: number) {
    this.world = world;
    this.rule = rule;
    this.rng = rng;
    this.players = players;
    this.living = living;
    this.encounter = encounter;
    this.group = group;
  }

  /** A place for one of `kind`, or null once it has tried enough of them. */
  find(kind: KindValue): { at: V3; yaw: number } | null {
    const rule = this.rule;
    if (!rule) return this.#refuse("noPlace");
    const areas = rule.table ? this.#table(rule, kind) : null;
    const order = areas && this.rng.permutation(areas.length);
    if (areas ? areas.length === 0 : !(rule.nav && rule.maxDistance > 0 && this.players.length > 0)) return this.#refuse("noPlace");
    let next = 0;
    for (let i = 0; i < rule.tries; i++) {
      let area = this.#near;
      if (!area || i >= rule.tries / 2) {
        area = areas ? areas[order![next % areas.length]!]! : this.#round(rule, kind);
        next += 1;
      }
      const at = this.#sample(area, kind);
      const why = this.#check(rule, kind, area, at);
      if (why === "none") {
        this.#near = area;
        return { at, yaw: area.yaw };
      }
      this.refused[REFUSALS.indexOf(why)]! += 1;
    }
    return null;
  }

  #refuse(why: Refusal): null {
    this.refused[REFUSALS.indexOf(why)]! += 1;
    return null;
  }

  /** The table's places of the kind asked for; one without a size is a disc that holds its capacity of bodies. */
  #table(rule: SpawnsValue, kind: KindValue): Area[] {
    const w = this.world as unknown as W;
    this.#spots ??= must<number[]>(calls.table.rows(w, rule.table))
      .map((row) => spotOf(this.world, row))
      .filter((s) => s.kind === rule.place);
    return this.#spots.map((s) => ({
      at: { x: rule.origin.x + s.position.x, y: rule.origin.y + s.position.y, z: rule.origin.z + s.position.z },
      yaw: s.yaw,
      size: s.size,
      disc: s.size.x === 0 && s.size.z === 0 ? kind.radius * 2 * ELBOW * Math.sqrt(s.capacity) : 0,
      capacity: s.capacity,
    }));
  }

  /** A disc with room for a group, somewhere round a player. */
  #round(rule: SpawnsValue, kind: KindValue): Area {
    const about = this.players[this.rng.integer(0, this.players.length - 1)]!.at;
    const a = this.rng.range(-Math.PI, Math.PI);
    const least = rule.minDistance * rule.minDistance;
    const r = Math.sqrt(least + (rule.maxDistance * rule.maxDistance - least) * this.rng.next());
    const at = { x: about.x + math.sin(a) * r, y: about.y, z: about.z + math.cos(a) * r };
    return { at, yaw: math.atan2(about.x - at.x, about.z - at.z), size: { x: 0, y: 0, z: 0 }, disc: kind.radius * 2 * ELBOW * Math.sqrt(this.group), capacity: Infinity };
  }

  #sample(area: Area, kind: KindValue): V3 {
    if (area.disc > 0) {
      if (area.capacity <= 1) return { ...area.at };
      const a = this.rng.range(-Math.PI, Math.PI);
      const r = area.disc * Math.sqrt(this.rng.next());
      return { x: area.at.x + math.sin(a) * r, y: area.at.y, z: area.at.z + math.cos(a) * r };
    }
    // Whole bodies inside the box, where it is wide enough for one.
    const lx = Math.max(0, area.size.x / 2 - kind.radius) * this.rng.range(-1, 1);
    const lz = Math.max(0, area.size.z / 2 - kind.radius) * this.rng.range(-1, 1);
    const s = math.sin(area.yaw);
    const c = math.cos(area.yaw);
    return { x: area.at.x + lx * c + lz * s, y: area.at.y, z: area.at.z - lx * s + lz * c };
  }

  /** The first check `at` fails; `at` is put on the nav's surface on the way. */
  #check(rule: SpawnsValue, kind: KindValue, area: Area, at: V3): Refusal {
    const w = this.world as unknown as W;
    let nearest: Someone | null = null;
    let least = Infinity;
    for (const p of this.players) {
      const d = distance(p.at, at);
      if (d < least) [nearest, least] = [p, d];
    }
    if (least < rule.minDistance) return "near";
    if (nearest && rule.maxDistance > 0 && least > rule.maxDistance) return "far";
    let there = 0;
    for (const l of this.living) {
      const dx = l.at.x - at.x;
      const dz = l.at.z - at.z;
      const apart = l.radius + kind.radius;
      if (dx * dx + dz * dz < apart * apart && Math.abs(l.at.y - at.y) < kind.height) return "full";
      if (area.capacity !== Infinity && l.encounter === this.encounter && within(area, l.at)) there += 1;
    }
    if (there >= area.capacity) return "full";
    if (rule.nav) {
      const on = footing(w, rule.nav, at, kind.radius);
      if (!on) return "unwalkable";
      Object.assign(at, on);
    }
    if (!clear(w, at, kind.radius, kind.height, rule.mask, null)) return "blocked";
    if (seen(w, rule, this.players, at, kind.height)) return "seen";
    if (rule.nav && nearest) {
      const way = calls.nav.findPath(w, { nav: rule.nav, from: at, to: nearest.at, opensDoors: kind.opensDoors }) as Got<{ complete: boolean }>;
      // A player further off the nav than that, on a roof, says nothing of the place.
      if ((!way.ok || !way.value.complete) && footing(w, rule.nav, nearest.at, BESIDE)) return "unreachable";
    }
    return "none";
  }
}

/** The nav's surface within `radius` of a point, or null where nobody can stand. */
function footing(w: W, nav: number, at: V3, radius: number): V3 | null {
  const r = calls.nav.findPath(w, { nav, from: at, to: at }) as Got<{ points: V3[] }>;
  const p = r.ok ? r.value.points[0] : undefined;
  return p && (p.x - at.x) ** 2 + (p.z - at.z) ** 2 <= radius * radius ? p : null;
}

/** Whether a body fits at a point with no collider in it. */
function clear(w: W, at: V3, radius: number, height: number, mask: number, exclude: Entity | null): boolean {
  const r = calls.physics.overlap(w, {
    shape: { shape: "capsule", radius, height: Math.max(0, height - 2 * radius) },
    position: { x: at.x, y: at.y + LIFT + Math.max(height / 2, radius), z: at.z },
    filter: { mask, exclude },
  }) as Got<Entity[]>;
  return must<Entity[]>(r).length === 0;
}

/** Whether a player sees a body standing at a point: its head or its middle, past the fixed colliders. */
function seen(w: W, rule: SpawnsValue, players: readonly Someone[], at: V3, height: number): boolean {
  if (rule.sight === 0) return false;
  const rays: object[] = [];
  const cone = math.cos((rule.sightCone * Math.PI) / 360);
  for (const p of players) {
    for (const up of [height, height / 2]) {
      const to = { x: at.x - p.eye.x, y: at.y + up - p.eye.y, z: at.z - p.eye.z };
      const far = Math.sqrt(to.x * to.x + to.y * to.y + to.z * to.z);
      if (far === 0) return true;
      if (far > rule.sight) continue;
      if (rule.sightCone < 360 && (to.x * p.forward.x + to.y * p.forward.y + to.z * p.forward.z) / far < cone) continue;
      rays.push({ origin: p.eye, direction: to, maxDistance: far, filter: { mask: rule.mask, kindFlags: QUERY_FIXED, exclude: p.entity } });
    }
  }
  return rays.length > 0 && must<(object | null)[]>(calls.physics.castRays(w, rays as Parameters<typeof calls.physics.castRays>[1])).includes(null);
}

// ── the tick ─────────────────────────────────────────────────────────────

/** Every enemy that lives, counted into its encounter and kind. */
function census(world: World, views: readonly View[], tick: number, tally: Tally): Living[] {
  const living: Living[] = [];
  for (const a of views) {
    const m = a.column(EncounterMember);
    const t = a.column(Transform).position!;
    const dead = a.has(Health) ? a.column(Health).dead! : null;
    const n = a.has(NavAgent) ? a.column(NavAgent) : null;
    for (let i = 0; i < a.count; i++) {
      const encounter = handle(m.encounter!, i);
      const kind = handle(m.kind!, i);
      if (!m.counted![i]) {
        m.counted![i] = 1;
        tally.of(encounter).came += 1;
        tally.of(kind).came += 1;
      }
      if (dead?.[i]) continue;
      tally.of(encounter).alive += 1;
      tally.of(kind).alive += 1;
      const at = { x: t[3 * i]!, y: t[3 * i + 1]!, z: t[3 * i + 2]! };
      const from = m.from!;
      const still = m.stillTicks!;
      const status = n?.status![i];
      const strives = n && n.seeking![i] && n.drive![i] && status !== NAV_ARRIVED && status !== NAV_ON_LINK && n.heldUntil![i]! <= tick;
      if (!strives || (at.x - from[3 * i]!) ** 2 + (at.y - from[3 * i + 1]!) ** 2 + (at.z - from[3 * i + 2]!) ** 2 > MOVED) {
        from[3 * i] = at.x;
        from[3 * i + 1] = at.y;
        from[3 * i + 2] = at.z;
        still[i] = 0;
      } else still[i]! += 1;
      living.push({ entity: handle(a.entities, i), encounter, kind, at, radius: tally.radius(world, kind), stranded: still[i]!, door: n && status === NAV_AT_DOOR ? { nav: handle(n.nav!, i) as number, link: n.activeLink![i]! } : null });
    }
    a.release();
  }
  // Archetype order follows what the game inserted: entity order does not.
  return living.sort((x, y) => (x.entity as number) - (y.entity as number));
}

/** Who came and who lives, by encounter and by kind. */
class Tally {
  readonly #by = new Map<Entity, { came: number; alive: number }>();
  readonly #radii = new Map<Entity, number>();
  of(e: Entity): { came: number; alive: number } {
    let n = this.#by.get(e);
    if (!n) this.#by.set(e, (n = { came: 0, alive: 0 }));
    return n;
  }
  radius(world: World, kind: Entity): number {
    let r = this.#radii.get(kind);
    if (r === undefined) this.#radii.set(kind, (r = get<KindValue>(world, kind, EncounterKind)?.radius ?? 0.4));
    return r;
  }
}

/** The players, each with its health lost lately brought up to this tick. */
function readPlayers(world: World, dt: number): Someone[] {
  const out: Someone[] = [];
  for (const e of listEntities(world, "og.EncounterPlayer")) {
    const p = get<{ eyeHeight: number; fade: number; hurt: number; health: number }>(world, e, EncounterPlayer)!;
    const pose = get<PoseValue>(world, e, Transform);
    if (!pose) continue;
    const h = get<HealthValue>(world, e, Health);
    const lost = h && h.max > 0 ? Math.max(0, p.health - h.value) / h.max : 0;
    const hurt = Math.min(1, p.hurt * Math.max(0, 1 - dt / p.fade) + lost);
    if (hurt !== p.hurt || (h && h.value !== p.health)) set(world, e, EncounterPlayer, { hurt, health: h?.value ?? 0 });
    const dead = h?.dead ?? false;
    const back = get<RespawnValue>(world, e, Respawn);
    out.push({
      entity: e,
      at: pose.position,
      eye: { x: pose.position.x, y: pose.position.y + p.eyeHeight, z: pose.position.z },
      forward: rotate(pose.quaternion, { x: 0, y: 0, z: 1 }),
      dead,
      out: dead && (!back || back.lives === 0),
      missing: h && h.max > 0 ? 1 - clamp01(h.value / h.max) : 0,
      hurt,
    });
  }
  return out;
}

/** The pace of an encounter this tick: 1 without og.EncounterPacing. */
function stepPace(world: World, e: Entity, players: readonly Someone[], fell: number, dt: number): number {
  const p = get<PacingValue>(world, e, EncounterPacing);
  if (!p) return 1;
  const kills = p.kills * Math.max(0, 1 - dt / p.fade) + fell / p.fade;
  let most = players.length === 0 ? 0 : -Infinity;
  for (const s of players) most = Math.max(most, p.missingHealth * s.missing + p.recentHurt * s.hurt);
  const stress = clamp01(most + p.killRate * kills);
  // A rest that ran out does not start again until the stress has been below restAt: a player who cannot heal is not left waiting for good.
  let { resting, restedTicks } = p;
  if (stress < p.restAt && !resting) restedTicks = 0;
  if (resting) {
    restedTicks += 1;
    resting = stress > p.resumeAt && !(p.maxRestTicks > 0 && restedTicks >= p.maxRestTicks);
  } else resting = p.restAt > 0 && stress >= p.restAt && restedTicks === 0;
  const pace = resting ? 0 : p.eager + (p.calm - p.eager) * stress;
  set(world, e, EncounterPacing, { kills, stress, resting, restedTicks, pace });
  return pace;
}

/** What a wave is worth: more for more players, and for each time an endless one has come again. */
function worth(enc: EncounterValue, players: number): number {
  let w = 1 + enc.perPlayer * Math.max(0, players - 1);
  for (let i = enc.waves.length; i <= enc.wave; i++) w *= enc.growth;
  return w;
}

/** One running encounter's wave: its purse, its groups, and whether the next begins. `alive` counts those it adds. */
function stepWave(world: World, e: Entity, enc: EncounterValue, players: readonly Someone[], around: readonly Someone[], living: Living[], tally: Tally, pace: number, dt: number): void {
  const last = enc.waves.length - 1;
  const wave = get<WaveValue>(world, enc.waves[Math.min(enc.wave, last)] ?? (0 as Entity), EncounterWave);
  if (!wave) {
    enc.spent = true;
    return;
  }
  const size = worth(enc, players.filter((p) => !p.out).length);
  if (enc.waveTicks === 0) {
    enc.purse = wave.budget * size;
    enc.wait = wave.restTicks;
    emit(world, EncounterWaveStarted, { encounter: e, wave: enc.wave });
  }
  const since = enc.waveTicks - wave.restTicks;
  enc.waveTicks += 1;
  const earns = wave.income > 0 && since < wave.incomeTicks;
  if (earns && since >= 0) enc.purse += wave.income * size * pace * dt;
  // The rest before the first group is time, not pace.
  enc.wait -= since < 0 ? 1 : pace;

  const kinds = wave.kinds
    .map((kind) => ({ kind, k: get<KindValue>(world, kind, EncounterKind) }))
    .filter((c): c is { kind: Entity; k: KindValue } => c.k !== null && c.k.cost > 0 && c.k.weight > 0 && c.k.fromWave <= enc.wave);
  // f32 purses: a budget of ten 0.1 kinds is spent to the last one.
  const affords = (k: KindValue) => k.cost <= enc.purse + 1e-4;
  const over = wave.nextAfterTicks > 0 && enc.waveTicks >= wave.nextAfterTicks;
  const room = () => enc.maxAlive === 0 || tally.of(e).alive < enc.maxAlive;
  const fits = (c: { kind: Entity; k: KindValue }) => affords(c.k) && (c.k.maxAlive === 0 || tally.of(c.kind).alive < c.k.maxAlive);
  // At a cap the group waits, and comes as soon as one falls.
  if (!over && enc.wait <= 0 && pace > 0 && room() && kinds.some(fits)) {
    enc.wait = wave.everyTicks;
    const rng = must<{ fork(label: string): RngStream }>((world.resource as (t: Token) => unknown)(Rng)).fork(`encounter/${e}/${enc.draws}`);
    enc.draws += 1;
    const from = get<SpawnsValue>(world, wave.spawns || e, EncounterSpawns);
    const search = new Search(world, from, rng, around, living, e, wave.group);
    let refused = false;
    for (let i = 0; i < wave.group && !refused && room(); i++) {
      const can = kinds.filter(fits);
      const pick = can[rng.weighted(can.map((c) => c.k.weight))];
      if (!pick) break;
      const place = search.find(pick.k);
      if (!place) {
        refused = true;
        break;
      }
      const born = must<Entity>((world.spawn as (d: object) => unknown)({ position: place.at, quaternion: turned(place.yaw) }));
      // Before the member, whose hook may put its own in its place.
      if (pick.k.opensDoors) must((world.insert as (e: Entity, t: Token, v: object) => unknown)(born, NavFilter, { opensDoors: true }));
      must((world.insert as (e: Entity, t: Token, v: object) => unknown)(born, EncounterMember, { encounter: e, kind: pick.kind, wave: enc.wave, counted: true, from: place.at }));
      living.push({ entity: born, encounter: e, kind: pick.kind, at: place.at, radius: pick.k.radius, stranded: 0, door: null });
      for (const who of [e, pick.kind]) {
        tally.of(who).came += 1;
        tally.of(who).alive += 1;
      }
      enc.purse = Math.max(0, enc.purse - pick.k.cost);
    }
    if (refused) enc.wait = RETRY;
    else enc.refusedTicks = 0;
    enc.refused = refused ? search.refused : [];
    enc.refusal = refused ? REFUSALS[search.refused.indexOf(Math.max(...search.refused))]! : "none";
  }
  if (enc.refusal !== "none") enc.refusedTicks += 1;

  const done = over || (!earns && !kinds.some((c) => affords(c.k)));
  if (!done) return;
  if (enc.wave >= last && !enc.endless) {
    enc.spent = true;
    enc.purse = 0;
    enc.refusal = "none";
  } else if (over || tally.of(e).alive <= wave.nextAtAlive) {
    enc.wave += 1;
    enc.waveTicks = 0;
  }
}

/** Opens the doors that those who open doors wait at. */
function openDoors(world: World, living: readonly Living[]): void {
  const waiting = living.filter((l) => l.door && get<KindValue>(world, l.kind, EncounterKind)?.opensDoors);
  if (waiting.length === 0) return;
  for (const e of listEntities(world, "og.Door")) {
    const d = get<{ open: boolean; toggle: Entity; mesh: number; link: number }>(world, e, Door)!;
    if (d.open || d.toggle || !d.mesh) continue;
    if (waiting.some((l) => l.door!.link === d.link && calls.nav.sameMesh(world as unknown as W, l.door!.nav, d.mesh))) set(world, e, Door, { open: true });
  }
}

/** Puts those who are stuck where nobody sees them at a new place. */
function unstrand(world: World, e: Entity, enc: EncounterValue, around: readonly Someone[], living: Living[]): void {
  if (enc.strandedTicks === 0) return;
  const rule = get<SpawnsValue>(world, e, EncounterSpawns);
  const w = world as unknown as W;
  for (const l of living) {
    // Once per that long: a search that finds nothing is not run each tick.
    if (l.encounter !== e || l.stranded === 0 || l.stranded % enc.strandedTicks !== 0) continue;
    const k = get<KindValue>(world, l.kind, EncounterKind);
    if (!k || !rule || around.some((p) => distance(p.at, l.at) < rule.minDistance) || seen(w, rule, around, l.at, k.height)) continue;
    const rng = must<{ fork(label: string): RngStream }>((world.resource as (t: Token) => unknown)(Rng)).fork(`encounter/${e}/${enc.draws}`);
    enc.draws += 1;
    const place = new Search(world, rule, rng, around, living, e, 1).find(k);
    if (!place) continue;
    set(world, l.entity, Transform, { position: place.at, quaternion: turned(place.yaw) });
    set(world, l.entity, EncounterMember, { from: place.at, stillTicks: 0 });
    must(calls.render.snap(w, l.entity));
    l.at = place.at;
    enc.moved += 1;
  }
}

/** One goal's tick. */
function stepGoal(world: World, e: Entity, g: GoalValue, encounters: ReadonlyMap<Entity, EncounterValue>, players: readonly Someone[], living: readonly Living[], tally: Tally): void {
  if (g.state === "done" || g.state === "failed") return;
  const enc = encounters.get(g.encounter);
  if (g.encounter && !(enc && enc.active && enc.state === "running")) return;
  const kind = get<KindValue>(world, g.of, EncounterKind);
  const fallen = kind ? kind.spawned - kind.alive : enc ? enc.spawned - enc.alive : 0;
  if (g.state === "waiting") {
    const before = get<GoalValue>(world, g.after, Goal);
    if (before && !(before.state === "done" || (before.state === "failed" && before.optional))) return;
    g.state = "active";
    g.base = fallen;
    emit(world, GoalChanged, { goal: e, state: "active" });
  }
  const up = players.filter((p) => !p.dead);
  const area = areaOf(world, e, g);
  const holds = area !== null && (g.everyone ? up.length > 0 && up.every((p) => within(area, p.at)) : up.some((p) => within(area, p.at)));
  let done = false;
  switch (g.kind) {
    case "eliminate":
      g.count = fallen - g.base;
      done = g.target > 0 ? g.count >= g.target : enc !== undefined && enc.spent && (g.of ? !living.some((l) => l.encounter === g.encounter && l.kind === g.of) : enc.alive === 0);
      break;
    case "hold":
      if (holds && !(g.contested && living.some((l) => l.encounter === g.encounter && within(area, l.at)))) g.count += 1;
      else g.count = Math.max(0, g.count - g.decay);
      done = g.count >= g.ticks;
      break;
    case "survive":
      g.count += 1;
      done = g.count >= g.ticks;
      break;
    case "reach":
      done = holds;
      break;
    case "escort": {
      const at = get<PoseValue>(world, g.subject, Transform)?.position;
      done = area !== null && at !== undefined && within(area, at);
      break;
    }
    case "collect":
      g.count = 0;
      for (const p of players) {
        const bag = get<{ container: Entity }>(world, p.entity, Collector)?.container || p.entity;
        if (g.item) g.count += itemCount(world, bag, g.item);
      }
      done = g.target > 0 && g.count >= g.target;
      break;
  }
  g.elapsedTicks += 1;
  const lost = g.subject && (!world.alive(g.subject) || get<HealthValue>(world, g.subject, Health)?.dead);
  if (lost || (!done && g.limitTicks > 0 && g.elapsedTicks >= g.limitTicks)) g.state = "failed";
  else if (done) g.state = "done";
  if (g.state === "done" && (g.kind === "reach" || g.kind === "escort")) g.count = 1;
  if (g.state !== "active") emit(world, GoalChanged, { goal: e, state: g.state });
  if (g.quest && g.state === "failed" && !g.optional) must(calls.story.failQuest(world as unknown as W, g.quest));
}

/** Tells a goal's quest what it has counted. One that has not started, or is not at that stage yet, is told when it is. */
function tellQuest(world: World, g: GoalValue): void {
  if (!g.quest) return;
  const counts = (g.kind === "eliminate" || g.kind === "collect") && g.target > 0;
  const told = counts ? Math.min(g.count, g.target) : g.state === "done" ? 1 : 0;
  if (told > g.told && calls.story.progress(world as unknown as W, g.quest, g.step, told - g.told)) g.told = told;
}

/** og.encounter: who lives, how the players fare, each encounter's wave, the goals, then who has won or lost. */
export const encounterStep = defineSystem(
  "og.encounter",
  {
    // Apart from each other, so none is counted twice; together they grant the columns census reads where an enemy has them.
    queries: {
      minds: { write: [EncounterMember], all: [Transform, Health, NavAgent] },
      bodies: { write: [EncounterMember], all: [Transform, Health], none: [NavAgent] },
      bare: { write: [EncounterMember], all: [Transform], none: [Health] },
    },
    reads: [EncounterWave, EncounterSpawns, Respawn, Health, NavAgent, Collector, Container, ItemStack, Rng],
    writes: [
      Encounter,
      EncounterKind,
      EncounterPacing,
      EncounterMember,
      EncounterPlayer,
      Goal,
      Transform,
      NavFilter,
      Door,
      EncounterEnded,
      EncounterWaveStarted,
      GoalChanged,
    ],
    after: ["og.respawn"],
  },
  (q: { archetypes(): readonly View[] }, time: { scaledDt: number; tick: number }, world: World) => {
    if (!(time.scaledDt > 0)) return;
    const dt = time.scaledDt;
    const tally = new Tally();
    const living = census(world, q.archetypes(), time.tick, tally);
    openDoors(world, living);
    const players = readPlayers(world, dt);
    const up = players.filter((p) => !p.dead);
    const around = up.length > 0 ? up : players;
    const encounters = new Map<Entity, EncounterValue>();
    for (const e of listEntities(world, "og.Encounter")) {
      const enc = get<EncounterValue>(world, e, Encounter)!;
      encounters.set(e, enc);
      const fallen = enc.spawned - enc.alive;
      const now = tally.of(e);
      enc.spawned += now.came;
      now.came = 0;
      if (enc.state === "waiting" && enc.active) enc.state = "running";
      if (enc.state === "running" && enc.active) {
        const pace = stepPace(world, e, up, Math.max(0, enc.spawned - now.alive - fallen), dt);
        if (!enc.spent) stepWave(world, e, enc, players, around, living, tally, pace, dt);
        unstrand(world, e, enc, around, living);
        enc.spawned += now.came;
      }
      enc.alive = now.alive;
    }
    for (const kind of listEntities(world, "og.EncounterKind")) {
      const k = get<KindValue>(world, kind, EncounterKind)!;
      const { came, alive } = tally.of(kind);
      if (came !== 0 || alive !== k.alive) set(world, kind, EncounterKind, { alive, spawned: k.spawned + came });
    }
    const needs = new Map<Entity, { left: number; failed: boolean }>();
    for (const e of listEntities(world, "og.Goal")) {
      const g = get<GoalValue>(world, e, Goal)!;
      stepGoal(world, e, g, encounters, players, living, tally);
      tellQuest(world, g);
      set(world, e, Goal, { state: g.state, count: g.count, elapsedTicks: g.elapsedTicks, base: g.base, told: g.told });
      if (g.optional) continue;
      const n = needs.get(g.encounter) ?? { left: 0, failed: false };
      if (g.state === "failed") n.failed = true;
      else if (g.state !== "done") n.left += 1;
      needs.set(g.encounter, n);
    }
    const allOut = players.length > 0 && players.every((p) => p.out);
    for (const [e, enc] of encounters) {
      if (enc.state === "running" && enc.active) {
        const n = needs.get(e);
        const won = n ? n.left === 0 : enc.spent && enc.alive === 0;
        if (n?.failed || allOut || won) {
          enc.state = n?.failed || allOut ? "lost" : "won";
          emit(world, EncounterEnded, { encounter: e, won: enc.state === "won" });
        }
      }
      const { state, wave, waveTicks, purse, wait, spent, alive, spawned, moved, refusal, refusedTicks, refused, draws } = enc;
      set(world, e, Encounter, { state, wave, waveTicks, purse, wait, spent, alive, spawned, moved, refusal, refusedTicks, refused, draws });
    }
  },
);

/** Beside a point, nearest first: the point, then eight ways at one body's width, two, three. */
function beside(world: World, at: V3, r: RespawnValue, self: Entity): V3 {
  const w = world as unknown as W;
  for (let ring = 0; ring <= 3; ring++) {
    for (let i = 0; i < (ring === 0 ? 1 : 8); i++) {
      const a = (i * Math.PI) / 4;
      const out = ring * r.radius * 2 * ELBOW;
      const p = { x: at.x + math.sin(a) * out, y: at.y, z: at.z + math.cos(a) * out };
      if (clear(w, p, r.radius, r.height, 0, self)) return p;
    }
  }
  return at;
}

/** og.respawn: each og.Respawn in entity order: the point it stands in, then its wait and its return. */
export const respawnStep = defineSystem(
  "og.respawn",
  { reads: [], writes: [Respawn, RespawnPoint, Transform, Health, Hurt, Velocity, Respawned], queries: {} },
  (_q: unknown, time: { scaledDt: number; tick: number }, world: World) => {
    if (!(time.scaledDt > 0)) return;
    const saves: string[] = [];
    const points = listEntities(world, "og.RespawnPoint").map((entity) => {
      const p = get<PointValue>(world, entity, RespawnPoint)!;
      return { entity, ...p, area: areaOf(world, entity, p) };
    });
    for (const e of listEntities(world, "og.Respawn")) {
      const r = get<RespawnValue>(world, e, Respawn)!;
      const pose = get<PoseValue>(world, e, Transform);
      const h = get<HealthValue>(world, e, Health);
      if (!pose || !h) continue;
      const next = { position: r.position, yaw: r.yaw, point: r.point, placed: true, downTicks: 0, out: false, lives: r.lives };
      if (!r.placed) Object.assign(next, { position: pose.position, yaw: yawOf(pose.quaternion) });
      if (!h.dead) {
        for (const p of points) {
          const order = points.find((o) => o.entity === next.point)?.order ?? 0;
          if (p.entity === next.point || p.order < order || !p.area || !within(p.area, pose.position)) continue;
          Object.assign(next, { position: p.area.at, yaw: p.area.yaw, point: p.entity });
          if (p.taken) continue;
          p.taken = true;
          set(world, p.entity, RespawnPoint, { taken: true });
          if (p.save) saves.push(p.save);
        }
      } else if (r.lives === 0) next.out = true;
      else if (r.downTicks < r.waitTicks) next.downTicks = r.downTicks + 1;
      else {
        const position = beside(world, next.position, r, e);
        if (next.lives > 0) next.lives -= 1;
        must(heal(world, { target: e, amount: Math.max(1e-3, h.max * r.health), revive: true }));
        set(world, e, Transform, { position, quaternion: turned(next.yaw) });
        if (get(world, e, Velocity)) set(world, e, Velocity, { linear: { x: 0, y: 0, z: 0 }, angular: { x: 0, y: 0, z: 0 } });
        if (r.safeTicks > 0 && get(world, e, Hurt)) set(world, e, Hurt, { invulnerableUntil: time.tick + r.safeTicks });
        must(calls.render.snap(world as unknown as W, e));
        emit(world, Respawned, { entity: e, position, lives: next.lives });
      }
      set(world, e, Respawn, next);
    }
    // Last, as a save made inside a system asks: what it holds is this system's work done.
    for (const name of saves) must(world.saveCheckpoint(name));
  },
);

export const encounter: readonly SystemToken[] = Object.freeze([respawnStep, encounterStep]);

/** og.encounter.view: an encounter for a HUD, and what holds it up. */
export function view(world: World, encounter: Entity): EncounterView | null {
  const enc = get<EncounterValue>(world, encounter, Encounter);
  if (!enc) return null;
  const pacing = get<PacingValue>(world, encounter, EncounterPacing);
  const time = must<{ rate: number }>((world.resource as (t: Token) => unknown)(T.Time!));
  const goals: GoalView[] = [];
  for (const e of listEntities(world, "og.Goal")) {
    const g = get<GoalValue>(world, e, Goal)!;
    if (g.encounter !== encounter) continue;
    const timed = g.kind === "hold" || g.kind === "survive";
    const all = g.kind === "eliminate" && g.target === 0;
    const counted = g.kind === "eliminate" || g.kind === "collect";
    // Every one of the waves is not known until they are spent: it is what has come so far.
    const target = timed ? g.ticks : all ? g.count + enc.alive : counted ? g.target : 1;
    const unit = timed ? time.rate : 1;
    goals.push({
      goal: e,
      kind: g.kind,
      state: g.state,
      progress: g.state === "done" ? 1 : target > 0 ? Math.min(all && !enc.spent ? 0.99 : 1, g.count / target) : 0,
      count: g.count / unit,
      target: target / unit,
      left: g.limitTicks > 0 ? Math.max(0, g.limitTicks - g.elapsedTicks) / time.rate : 0,
      optional: g.optional,
    });
  }
  const tried = enc.refused.reduce((a, b) => a + b, 0);
  const why = enc.refused.flatMap((n, i) => (n > 0 ? [`${n} ${WORDS[REFUSALS[i]!]}`] : [])).join("; ");
  return {
    state: enc.state,
    wave: enc.wave + 1,
    waves: enc.waves.length,
    alive: enc.alive,
    fallen: enc.spawned - enc.alive,
    stress: pacing?.stress ?? 0,
    pace: pacing?.pace ?? 1,
    held: enc.refusal === "none" ? "" : `${tried} places tried, none taken for ${enc.refusedTicks} ticks: ${why}`,
    goals,
  };
}

/** og.encounter's functions (IDL `host false`). */
export const encounterModule = Object.freeze({ view });
