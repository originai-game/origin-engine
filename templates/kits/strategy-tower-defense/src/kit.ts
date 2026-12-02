import {
  og,
  math,
  defineComponent,
  defineEvent,
  defineResource,
  defineSystem,
  Entity as EntityField,
  f32,
  str,
  TableRow,
  u32,
  type Color,
  type Entity,
  type Vector3,
  type World,
} from "@origingame/engine";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import {
  clamp,
  formatWorldPoint,
  loadBestScore,
  must,
  playSfx,
  pollBestScore,
  position,
  pushDamageNumber,
  saveBestScore,
  spawnVfx,
  stepDamageNumbers,
  type FloatingNumber,
} from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { kitForm, kitView } from "./kit-config.ts";
import { BUILD_PADS, padPos } from "./map-layout.ts";
import { TowerRow } from "./schema/towers.ts";
import { WaveRow } from "./schema/waves.ts";
import {
  tdHud,
  type TdCommandSlot,
  type TdSelectedTower,
  type TdTowerStatRow,
  type TdWaveEnemyRow,
} from "./hud-state.ts";

export { TowerRow } from "./schema/towers.ts";
export { WaveRow } from "./schema/waves.ts";

const IS_2D = kitForm === "2d";
const TOTAL_WAVES = 3;
const STARTING_GOLD = 130;
const EARLY_CALL_BONUS = 20;
const WAVE_COUNTDOWN_TICKS = 480; // 8 seconds between waves if not called early
const BEST_SCORE_KEY = "td.best";
const WAVE_IDS = ["wave-1", "wave-2", "wave-3"] as const;
const TOWER_IDS = ["arrow-1", "arrow-2", "cannon-1", "cannon-2", "frost-1", "frost-2"] as const;
const TOWER_BASE_IDS = ["arrow-1", "cannon-1", "frost-1"] as const;

// Targeting priority modes per tower: 0 = First, 1 = Strongest, 2 = Closest.
const TARGET_MODES = 3;

// Creep archetype indices.
const ARCH_RUNNER = 0;
const ARCH_SOLDIER = 1;
const ARCH_TANK = 2;
const ARCH_BOSS = 3;

interface ArchetypeSpec {
  readonly id: string;
  readonly nameKey: string;
  readonly icon: string;
  readonly hp: number;
  readonly speed: number;
  readonly bounty: number;
  readonly baseDamage: number;
  readonly model: string;
  readonly scale3d: number;
  readonly size2d: number;
  readonly color2d: Color;
  readonly accent2d: Color;
  readonly tint3d: Color;
  readonly hurtRadius: number;
  readonly boss: boolean;
}

const ARCHETYPES: readonly ArchetypeSpec[] = [
  {
    id: "runner",
    nameKey: "kit.td.enemy.runner",
    icon: "bolt",
    hp: 4,
    speed: 3.85,
    bounty: 16,
    baseDamage: 1,
    model: "base/kit/runner-model",
    scale3d: 0.94,
    size2d: 0.62,
    color2d: { r: 0.95, g: 0.56, b: 0.16 },
    accent2d: { r: 1.0, g: 0.90, b: 0.42 },
    tint3d: { r: 1, g: 1, b: 1 },
    hurtRadius: 0.58,
    boss: false,
  },
  {
    id: "soldier",
    nameKey: "kit.td.enemy.soldier",
    icon: "skull",
    hp: 7,
    speed: 2.75,
    bounty: 20,
    baseDamage: 2,
    model: "base/kit/creep-model",
    scale3d: 1.0,
    size2d: 0.78,
    color2d: { r: 0.88, g: 0.20, b: 0.22 },
    accent2d: { r: 0.98, g: 0.80, b: 0.24 },
    tint3d: { r: 1, g: 1, b: 1 },
    hurtRadius: 0.68,
    boss: false,
  },
  {
    id: "tank",
    nameKey: "kit.td.enemy.tank",
    icon: "shield",
    hp: 13,
    speed: 2.05,
    bounty: 28,
    baseDamage: 3,
    model: "base/kit/boss-model",
    scale3d: 1.06,
    size2d: 0.96,
    color2d: { r: 0.30, g: 0.34, b: 0.42 },
    accent2d: { r: 0.88, g: 0.24, b: 0.26 },
    tint3d: { r: 0.92, g: 0.95, b: 1.0 },
    hurtRadius: 0.78,
    boss: false,
  },
  {
    id: "boss",
    nameKey: "kit.td.enemy.boss",
    icon: "crown",
    hp: 22,
    speed: 1.95,
    bounty: 48,
    baseDamage: 4,
    model: "base/kit/boss-model",
    scale3d: 1.30,
    size2d: 1.12,
    color2d: { r: 0.22, g: 0.20, b: 0.28 },
    accent2d: { r: 1.0, g: 0.84, b: 0.22 },
    tint3d: { r: 1.0, g: 0.92, b: 0.78 },
    hurtRadius: 0.86,
    boss: true,
  },
];

const CHILL_TINT: Color = { r: 0.38, g: 0.86, b: 1.0 };
const COLOR_GOLD: Color = { r: 1.0, g: 0.84, b: 0.24 };
const COLOR_ORANGE: Color = { r: 1.0, g: 0.48, b: 0.14 };
const COLOR_CYAN: Color = { r: 0.32, g: 0.90, b: 1.0 };
const COLOR_CRIMSON: Color = { r: 1.0, g: 0.24, b: 0.26 };

const TdUiEvent = defineEvent("TdUiEvent", {
  action: str(32),
  value: str(32),
});

export function sendTdUi(world: World, action: string, value = "") {
  must(og.input.intent(world, TdUiEvent, { action, value }));
}

const TowerUnit = defineComponent("TdTowerUnit", {
  row: TableRow(),
  padIndex: u32(),
  cooldownTicks: u32(),
  targeting: u32(0), // 0 = first, 1 = strongest, 2 = closest
});

const CreepUnit = defineComponent("TdCreepUnit", {
  archetype: u32(ARCH_SOLDIER),
  bounty: u32(18),
  baseDamage: f32(2),
  baseSpeed: f32(2.8),
  speedStat: EntityField(),
  bodySprite: EntityField(),
  chillTicksLeft: u32(0),
  chillMaxTicks: u32(0),
  boss: u32(),
  chilled: u32(),
  pendingDespawn: u32(0),
});

const Run = defineResource("TdRun", {
  gold: u32(STARTING_GOLD),
  wave: u32(1),
  phase: u32(0), // 0 countdown, 1 active, 2 done
  countdownTicks: u32(WAVE_COUNTDOWN_TICKS),
  toSpawn: u32(0),
  spawnIndex: u32(0),
  spawnTimer: u32(0),
  creepSeq: u32(0),
  minCreepId: u32(0),
  aliveCreeps: u32(0),
  selectedPad: u32(0),
  previewTower: u32(0), // 0 arrow, 1 cannon, 2 frost
  inspectorOpen: u32(0),
  gameSpeed: u32(1),
  speedToggles: u32(0),
  targetChanges: u32(0),
  matchTicks: u32(0),
  hudAgeTicks: u32(0),
  lastRingPad: u32(99),
  lastRingKind: u32(99),
  lastRingRange: f32(0),
  towersBuilt: u32(0),
  towersActive: u32(0),
  upgrades: u32(0),
  sells: u32(0),
  shotsFired: u32(0),
  kills: u32(0),
  splashHits: u32(0),
  chillApps: u32(0),
  chillExpired: u32(0),
  runnersSpawned: u32(0),
  soldiersSpawned: u32(0),
  tanksSpawned: u32(0),
  bossSpawned: u32(0),
  breaches: u32(0),
  score: u32(0),
  ended: u32(0),
  hitSeq: u32(0),
  // Camera verification telemetry (read directly from PanCamera & Camera)
  camMoved: u32(0),
  camZoomed: u32(0),
  initCamZoom: f32(1),
  initCamDist: f32(23),
  creepPathed: u32(0),
  maxCreepDist: f32(0),
  earlyCalls: u32(0),
});

// Per-world cached static table specs so 60Hz Play never pays repeated FFI table decode cost.
interface TowerSpecValue {
  readonly nameKey: string;
  readonly descKey: string;
  readonly kind: string;
  readonly glyph: string;
  readonly tier: number;
  readonly cost: number;
  readonly sellRefund: number;
  readonly damage: number;
  readonly range: number;
  readonly fireTicks: number;
  readonly projectileSpeed: number;
  readonly splashRadius: number;
  readonly slowFactor: number;
  readonly slowTicks: number;
  readonly upgradeRow: unknown;
}

interface WaveSpecValue {
  readonly nameKey: string;
  readonly wave: number;
  readonly runners: number;
  readonly soldiers: number;
  readonly tanks: number;
  readonly hasBoss: boolean;
  readonly hpScale: number;
  readonly speedScale: number;
  readonly bountyBonus: number;
  readonly spawnIntervalTicks: number;
  readonly spawnList: readonly number[];
  readonly enemyRows: readonly TdWaveEnemyRow[];
}

interface TableCache {
  readonly towersById: Record<string, { readonly row: number; readonly spec: TowerSpecValue }>;
  readonly towersByHandle: Record<number, TowerSpecValue>;
  readonly waves: readonly WaveSpecValue[];
}

function tableCacheStore(world: World) {
  const scope = og.ui.scope(world, "td-tables");
  return {
    scope,
    cache: scope.writable<TableCache | null>("cache", null),
  };
}

function ensureTableCache(world: World): TableCache {
  const { scope, cache } = tableCacheStore(world);
  const existing = scope.get(cache);
  if (existing !== null) return existing;

  const towersById: Record<string, { readonly row: number; readonly spec: TowerSpecValue }> = {};
  const towersByHandle: Record<number, TowerSpecValue> = {};
  for (const id of TOWER_IDS) {
    const row = must(og.table.row(world, "base/kit/tables/towers", id));
    const spec = must(og.table.get(world, row, TowerRow)) as unknown as TowerSpecValue;
    const handle = row as unknown as number;
    towersById[id] = { row: handle, spec };
    towersByHandle[handle] = spec;
  }

  const waves: WaveSpecValue[] = [];
  for (const id of WAVE_IDS) {
    const row = must(og.table.row(world, "base/kit/tables/waves", id));
    const raw = must(og.table.get(world, row, WaveRow));
    const spawnList: number[] = [];
    let rn = raw.runners;
    let so = raw.soldiers;
    let tk = raw.tanks;
    while (rn > 0 || so > 0 || tk > 0) {
      if (so > 0) { spawnList.push(ARCH_SOLDIER); so--; }
      if (rn > 0) { spawnList.push(ARCH_RUNNER); rn--; }
      if (tk > 0) { spawnList.push(ARCH_TANK); tk--; }
    }
    if (raw.hasBoss) spawnList.push(ARCH_BOSS);

    const enemyRows: TdWaveEnemyRow[] = [];
    if (raw.soldiers > 0) enemyRows.push({ id: "soldier", nameKey: "kit.td.enemy.soldier", icon: "skull", count: raw.soldiers, boss: false });
    if (raw.runners > 0) enemyRows.push({ id: "runner", nameKey: "kit.td.enemy.runner", icon: "bolt", count: raw.runners, boss: false });
    if (raw.tanks > 0) enemyRows.push({ id: "tank", nameKey: "kit.td.enemy.tank", icon: "shield", count: raw.tanks, boss: false });
    if (raw.hasBoss) enemyRows.push({ id: "boss", nameKey: "kit.td.enemy.boss", icon: "crown", count: 1, boss: true });

    waves.push({
      nameKey: raw.nameKey,
      wave: raw.wave,
      runners: raw.runners,
      soldiers: raw.soldiers,
      tanks: raw.tanks,
      hasBoss: raw.hasBoss,
      hpScale: raw.hpScale,
      speedScale: raw.speedScale,
      bountyBonus: raw.bountyBonus,
      spawnIntervalTicks: raw.spawnIntervalTicks,
      spawnList,
      enemyRows,
    });
  }

  const built: TableCache = { towersById, towersByHandle, waves };
  cache.set(built);
  return built;
}

interface BestScoreCache {
  readonly best: number;
  readonly req: number;
  readonly loaded: boolean;
}

function bestScoreStore(world: World) {
  const scope = og.ui.scope(world, "td-best");
  return {
    scope,
    cache: scope.writable<BestScoreCache>("cache", { best: 0, req: 0, loaded: false }),
  };
}

function syncBestScore(world: World): number {
  const { scope, cache } = bestScoreStore(world);
  const cur = scope.get(cache);
  if (cur.loaded) return cur.best;
  if (cur.req === 0) {
    const req = loadBestScore(world, BEST_SCORE_KEY);
    cache.set({ best: cur.best, req, loaded: req === 0 });
    return cur.best;
  }
  const polled = pollBestScore(world, cur.req, cur.best);
  if (polled.done) {
    cache.set({ best: polled.best, req: 0, loaded: true });
    return polled.best;
  }
  return cur.best;
}

function recordBestScore(world: World, score: number): { best: number; isNewBest: boolean } {
  const { scope, cache } = bestScoreStore(world);
  const cur = scope.get(cache);
  const saved = saveBestScore(world, score, cur.best, BEST_SCORE_KEY);
  cache.set({ best: saved.best, req: cur.req, loaded: cur.loaded });
  return { best: saved.best, isNewBest: saved.isNewBest };
}

function getWaveSpec(cache: TableCache, waveNum: number): WaveSpecValue {
  return cache.waves[clamp(waveNum - 1, 0, cache.waves.length - 1)]!;
}

function getTowerById(cache: TableCache, id: string) {
  return cache.towersById[id]!;
}

function getTowerByHandle(cache: TableCache, row: unknown): TowerSpecValue {
  return cache.towersByHandle[row as number]!;
}

function towerModelPath(kind: string): string {
  if (kind === "cannon") return "base/kit/tower-cannon-model";
  if (kind === "frost") return "base/kit/tower-frost-model";
  return "base/kit/tower-arrow-model";
}

function shotModelPath(kind: string): string {
  if (kind === "cannon") return "base/kit/shot-cannon-model";
  if (kind === "frost") return "base/kit/shot-frost-model";
  return "base/kit/shot-arrow-model";
}

function towerAccentColor(kind: string): Color {
  if (kind === "cannon") return COLOR_ORANGE;
  if (kind === "frost") return COLOR_CYAN;
  return COLOR_GOLD;
}

function formatClock(ticks: number): string {
  const totalSec = Math.floor(ticks / 60);
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${m}:${s < 10 ? "0" : ""}${s}`;
}

function spawnTowerEntity(world: World, padIndex: number, rowHandle: number, kind: string, tier: number): Entity {
  const pad = BUILD_PADS[padIndex]!;
  const pos = padPos(pad, IS_2D, 0.16);
  const name = `tower-${padIndex}`;
  const scaleFactor = tier >= 2 ? 1.16 : 1.0;

  let entity: Entity;
  if (IS_2D) {
    entity = must(world.spawn({
      name,
      position: { x: pos.x, y: pos.y, z: 0.15 },
      scale: { x: scaleFactor, y: scaleFactor, z: 1 },
    }));
    const bodyColor =
      kind === "cannon"
        ? { r: 0.42, g: 0.44, b: 0.49 }
        : kind === "frost"
          ? { r: 0.84, g: 0.91, b: 0.96 }
          : { r: 0.78, g: 0.80, b: 0.84 };
    const accentColor =
      kind === "cannon"
        ? { r: 0.94, g: 0.48, b: 0.16 }
        : kind === "frost"
          ? { r: 0.24, g: 0.88, b: 1.0 }
          : { r: 0.16, g: 0.48, b: 0.88 };

    const base = must(world.spawn({ parent: entity, position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(base, og.Sprite, { width: 1.15, height: 1.15, color: bodyColor, layer: 1 }));
    const cap = must(world.spawn({ parent: entity, position: { x: 0, y: 0, z: 0.02 } }));
    must(world.insert(cap, og.Sprite, { width: 0.72, height: 0.72, color: accentColor, layer: 2 }));
    const core = must(world.spawn({ parent: entity, position: { x: 0, y: 0, z: 0.04 } }));
    must(world.insert(core, og.Sprite, {
      width: tier >= 2 ? 0.42 : 0.28,
      height: tier >= 2 ? 0.42 : 0.28,
      color: tier >= 2 ? COLOR_GOLD : { r: 0.96, g: 0.96, b: 0.98 },
      layer: 3,
    }));
  } else {
    entity = must(world.instantiate(must(og.load.gltf(world, towerModelPath(kind))), {
      name,
      position: pos,
      scale: { x: scaleFactor, y: tier >= 2 ? 1.25 : 1.0, z: scaleFactor },
    }));
  }

  must(world.insert(entity, TowerUnit, {
    row: rowHandle as never,
    padIndex,
    cooldownTicks: 6,
    targeting: 0,
  }));
  return entity;
}

function spawnCreep(world: World, creepId: number, waveSpec: WaveSpecValue, archetypeIndex: number): Entity {
  const arch = ARCHETYPES[clamp(archetypeIndex, 0, ARCHETYPES.length - 1)]!;
  const path = must(og.path.find(world, "creep-lane"));
  const startSample = must(og.path.sample(world, path, 0));
  const hp = Math.max(2, Math.round(arch.hp * waveSpec.hpScale));
  const speed = arch.speed * waveSpec.speedScale;
  const bounty = arch.bounty + waveSpec.bountyBonus;
  const name = `creep-${creepId}`;

  let creep: Entity;
  let bodySprite: Entity = 0 as Entity;
  if (IS_2D) {
    creep = must(world.spawn({
      name,
      position: { x: startSample.position.x, y: startSample.position.y, z: 0.22 },
    }));
    const sz = arch.size2d;
    bodySprite = must(world.spawn({ parent: creep, position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(bodySprite, og.Sprite, {
      width: sz,
      height: sz,
      color: arch.color2d,
      layer: 4,
    }));
    const crest = must(world.spawn({ parent: creep, position: { x: 0, y: 0, z: 0.02 } }));
    must(world.insert(crest, og.Sprite, {
      width: sz * (arch.boss ? 0.52 : 0.44),
      height: sz * (arch.boss ? 0.52 : 0.44),
      color: arch.accent2d,
      layer: 5,
    }));
  } else {
    creep = must(world.instantiate(must(og.load.gltf(world, arch.model)), {
      name,
      position: startSample.position,
      scale: { x: arch.scale3d, y: arch.scale3d, z: arch.scale3d },
    }));
    if (world.has(creep, og.Model)) {
      must(world.set(creep, og.Model, { tint: arch.tint3d }));
    }
  }

  must(world.insert(creep, og.PathFollower, {
    path,
    speed,
    distance: 0,
    loop: false,
    align: !IS_2D,
    playing: true,
  }));
  must(world.insert(creep, og.Health, { value: hp, max: hp }));
  must(world.insert(creep, og.HurtVolume, {
    shape: "sphere",
    radius: arch.hurtRadius,
    offset: IS_2D ? { x: 0, y: 0, z: 0 } : { x: 0, y: 0.68, z: 0 },
    team: 2,
  }));

  // Child og.Stat lets Frost og.Status + og.Modifier slow PathFollower.speed deterministically.
  const speedStat = must(world.spawn({ parent: creep, bare: true }));
  must(world.insert(speedStat, og.Stat, { base: speed, value: speed }));

  must(world.insert(creep, CreepUnit, {
    archetype: archetypeIndex,
    bounty,
    baseDamage: arch.baseDamage,
    baseSpeed: speed,
    speedStat,
    bodySprite,
    chillTicksLeft: 0,
    chillMaxTicks: 0,
    boss: arch.boss ? 1 : 0,
    chilled: 0,
    pendingDespawn: 0,
  }));

  return creep;
}

function retireCreepForCleanup(world: World, creepEntity: Entity) {
  if (world.has(creepEntity, og.PathFollower)) {
    must(world.set(creepEntity, og.PathFollower, { playing: false }));
  }
  if (world.has(creepEntity, og.HurtVolume)) {
    must(world.set(creepEntity, og.HurtVolume, { team: 0 }));
  }
  if (IS_2D) {
    must(world.set(creepEntity, og.Transform, { position: { x: 0, y: -999, z: -50 }, scale: { x: 0.001, y: 0.001, z: 1 } }));
  } else if (world.has(creepEntity, og.Model)) {
    must(world.set(creepEntity, og.Model, { visible: false }));
  }
  must(world.set(creepEntity, CreepUnit, { pendingDespawn: 1 }));
}

function setCreepVisualChill(world: World, creepEntity: Entity, archetypeIndex: number, bodySprite: Entity, chilled: boolean) {
  const arch = ARCHETYPES[clamp(archetypeIndex, 0, ARCHETYPES.length - 1)]!;
  if (IS_2D) {
    if (bodySprite !== 0 && world.alive(bodySprite) && world.has(bodySprite, og.Sprite)) {
      must(world.set(bodySprite, og.Sprite, { color: chilled ? CHILL_TINT : arch.color2d }));
    }
  } else if (world.has(creepEntity, og.Model)) {
    must(world.set(creepEntity, og.Model, { tint: chilled ? CHILL_TINT : arch.tint3d }));
  }
}

function fireTowerProjectile(world: World, tower: Entity, spec: TowerSpecValue, targetCreep: Entity) {
  const tPos = position(world, tower);
  const cPos = position(world, targetCreep);
  const pf = must(world.get(targetCreep, og.PathFollower));
  const path = must(og.path.find(world, "creep-lane"));
  const pathLen = Math.max(1, must(og.path.length(world, path)));

  const origin: Vector3 = IS_2D
    ? { x: tPos.x, y: tPos.y, z: 0.25 }
    : { x: tPos.x, y: 1.45, z: tPos.z };

  // Predict creep position along its PathFollower lane (scale-invariant: both speed & projectileSpeed scale together).
  const dx0 = cPos.x - origin.x;
  const dy0 = (IS_2D ? cPos.y : 0.68) - origin.y;
  const dz0 = (IS_2D ? 0 : cPos.z) - origin.z;
  const rawDist = math.sqrt(dx0 * dx0 + dy0 * dy0 + dz0 * dz0) || 1;
  const flightTime = rawDist / Math.max(1, spec.projectileSpeed);
  const leadT = clamp((pf.distance + pf.speed * flightTime) / pathLen, 0, 1);
  const leadSample = must(og.path.sample(world, path, leadT));
  const aimPos: Vector3 = IS_2D
    ? { x: leadSample.position.x, y: leadSample.position.y, z: 0.25 }
    : { x: leadSample.position.x, y: 0.68, z: leadSample.position.z };

  const dx = aimPos.x - origin.x;
  const dy = aimPos.y - origin.y;
  const dz = aimPos.z - origin.z;
  const len = math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
  const dir = { x: dx / len, y: dy / len, z: dz / len };

  // Face tower toward target in 3D/2.5D.
  if (!IS_2D) {
    const yaw = math.atan2(-dir.x, -dir.z);
    must(world.set(tower, og.Transform, {
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, yaw),
    }));
  }

  let shot: Entity;
  if (IS_2D) {
    shot = must(world.spawn({ position: origin }));
    const color = towerAccentColor(spec.kind);
    const size = spec.kind === "cannon" ? 0.42 : 0.30;
    must(world.insert(shot, og.Sprite, { width: size, height: size, color, layer: 7 }));
  } else {
    const yaw = math.atan2(-dir.x, -dir.z);
    shot = must(world.instantiate(must(og.load.gltf(world, shotModelPath(spec.kind))), {
      position: origin,
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, yaw),
    }));
  }

  must(world.insert(shot, og.HitVolume, {
    shape: "sphere",
    radius: spec.kind === "cannon" ? 0.46 : 0.38,
    team: 1,
    active: true,
  }));
  must(world.insert(shot, og.Projectile, {
    damage: spec.damage,
    shooter: tower,
    pierce: 1,
    velocity: {
      x: dir.x * spec.projectileSpeed,
      y: dir.y * spec.projectileSpeed,
      z: dir.z * spec.projectileSpeed,
    },
    lifetimeTicks: 65,
    stopOnCollider: false,
  }));

  if (spec.kind === "frost") {
    playSfx(world, "laser", { pitch: 1.32, gain: 0.48 });
    spawnVfx(world, "beam-flash", origin, { to: aimPos, tint: COLOR_CYAN, scale: 0.42 });
  } else if (spec.kind === "cannon") {
    playSfx(world, "shoot", { pitch: 0.58, gain: 0.72 });
    spawnVfx(world, "hit-spark", origin, { tint: COLOR_ORANGE, scale: 0.65 });
  } else {
    playSfx(world, "shoot", { pitch: 1.28, gain: 0.44 });
    spawnVfx(world, "beam-flash", origin, { to: aimPos, tint: COLOR_GOLD, scale: 0.24 });
  }
}

interface TdRunState {
  gold: number;
  wave: number;
  phase: number;
  countdownTicks: number;
  toSpawn: number;
  spawnIndex: number;
  spawnTimer: number;
  selectedPad: number;
  previewTower: number;
  inspectorOpen: number;
  gameSpeed: number;
  speedToggles: number;
  targetChanges: number;
  towersBuilt: number;
  towersActive: number;
  upgrades: number;
  sells: number;
  earlyCalls: number;
  hitSeq: number;
}

function tryBuildTower(world: World, cache: TableCache, r: TdRunState, towerIndex: number): boolean {
  const padIndex = r.selectedPad % BUILD_PADS.length;
  r.previewTower = clamp(towerIndex, 0, TOWER_BASE_IDS.length - 1);
  if (world.find(`tower-${padIndex}`) !== null) return false;
  const { row, spec } = getTowerById(cache, TOWER_BASE_IDS[towerIndex]!);
  if (r.gold < spec.cost) return false;

  r.gold -= spec.cost;
  r.towersBuilt++;
  r.towersActive++;
  r.inspectorOpen = 1;
  spawnTowerEntity(world, padIndex, row, spec.kind, spec.tier);
  const p = padPos(BUILD_PADS[padIndex]!, IS_2D, 0.4);
  const pitch = spec.kind === "cannon" ? 0.85 : spec.kind === "frost" ? 1.28 : 1.08;
  playSfx(world, "build", { pitch });
  spawnVfx(world, "burst-ring", p, { scale: 0.9, tint: towerAccentColor(spec.kind) });
  og.assert.reachable("tower built");
  return true;
}

function tryUpgradeTower(world: World, cache: TableCache, r: TdRunState): boolean {
  const padIndex = r.selectedPad % BUILD_PADS.length;
  const existing = world.find(`tower-${padIndex}`);
  if (existing === null || !world.has(existing, TowerUnit)) return false;
  const unitRes = world.get(existing, TowerUnit);
  if (!unitRes.ok) return false;
  const unit = unitRes.value;
  const currentSpec = getTowerByHandle(cache, unit.row);
  const nextHandle = currentSpec.upgradeRow as number;
  if (!nextHandle) return false;
  const nextSpec = getTowerByHandle(cache, nextHandle);
  if (r.gold < nextSpec.cost) return false;

  r.gold -= nextSpec.cost;
  r.upgrades++;
  must(world.set(existing, TowerUnit, { row: currentSpec.upgradeRow as never }));
  must(world.set(existing, og.Transform, {
    scale: IS_2D ? { x: 1.18, y: 1.18, z: 1 } : { x: 1.16, y: 1.26, z: 1.16 },
  }));
  if (IS_2D) {
    const crown = must(world.spawn({ parent: existing, position: { x: 0, y: 0, z: 0.06 } }));
    must(world.insert(crown, og.Sprite, { width: 0.44, height: 0.44, color: COLOR_GOLD, layer: 4 }));
  }
  const p = padPos(BUILD_PADS[padIndex]!, IS_2D, 0.65);
  playSfx(world, "upgrade", { pitch: 1.08 });
  spawnVfx(world, "burst-ring", p, { scale: 1.15, tint: COLOR_GOLD });
  spawnVfx(world, "pickup-burst", p, { scale: 0.9, tint: COLOR_GOLD });
  og.assert.reachable("tower upgraded");
  return true;
}

function trySellTower(world: World, cache: TableCache, r: TdRunState, pendingHits: FloatingNumber[]): boolean {
  const padIndex = r.selectedPad % BUILD_PADS.length;
  const existing = world.find(`tower-${padIndex}`);
  if (existing === null || !world.has(existing, TowerUnit)) return false;
  const unitRes = world.get(existing, TowerUnit);
  if (!unitRes.ok) return false;
  const spec = getTowerByHandle(cache, unitRes.value.row);

  r.gold += spec.sellRefund;
  if (r.towersActive > 0) r.towersActive--;
  r.sells++;
  r.inspectorOpen = 0;
  const p = padPos(BUILD_PADS[padIndex]!, IS_2D, 0.7);
  must(world.despawn(existing));
  playSfx(world, "sell");
  spawnVfx(world, "pickup-burst", p, { scale: 0.85, tint: COLOR_GOLD });
  r.hitSeq++;
  pendingHits.push(
    ...pushDamageNumber([], {
      id: `sell-${r.hitSeq}`,
      at: IS_2D ? { x: p.x, y: p.y + 0.55, z: p.z } : { x: p.x, y: p.y + 0.6, z: p.z },
      amount: spec.sellRefund,
      kind: "heal",
      color: "#f5c842",
    }),
  );
  og.assert.reachable("tower sold");
  return true;
}

function tryCycleTargeting(world: World, r: TdRunState, explicitMode?: number): boolean {
  const padIndex = r.selectedPad % BUILD_PADS.length;
  const existing = world.find(`tower-${padIndex}`);
  if (existing === null || !world.has(existing, TowerUnit)) return false;
  const unitRes = world.get(existing, TowerUnit);
  if (!unitRes.ok) return false;
  const nextMode =
    explicitMode !== undefined && explicitMode >= 0 && explicitMode < TARGET_MODES
      ? explicitMode
      : (unitRes.value.targeting + 1) % TARGET_MODES;
  must(world.set(existing, TowerUnit, { targeting: nextMode }));
  r.targetChanges++;
  playSfx(world, "ui", { pitch: 1.05 + nextMode * 0.08 });
  og.assert.reachable("tower targeting changed");
  return true;
}

function toggleGameSpeed(world: World, r: TdRunState) {
  r.gameSpeed = r.gameSpeed === 1 ? 2 : 1;
  r.speedToggles++;
  must(og.time.setScale(world, r.gameSpeed));
  playSfx(world, "ui", { pitch: r.gameSpeed === 2 ? 1.25 : 0.92 });
  og.assert.reachable("speed toggled");
}

function startWaveNow(world: World, cache: TableCache, r: TdRunState, early: boolean): boolean {
  if (r.phase !== 0 || r.wave > TOTAL_WAVES) return false;
  const spec = getWaveSpec(cache, r.wave);
  if (early) {
    r.gold += EARLY_CALL_BONUS;
    r.earlyCalls++;
    playSfx(world, "coin", { pitch: 1.12, gain: 0.7 });
    og.assert.reachable("wave called early");
  } else {
    playSfx(world, "ui", { pitch: 0.9 });
  }
  r.phase = 1;
  r.countdownTicks = 0;
  r.spawnIndex = 0;
  r.toSpawn = spec.spawnList.length;
  r.spawnTimer = 1; // spawn first creep on the very next step
  og.assert.reachable("wave started");
  return true;
}

function pickPadAtScreen(world: World, x: number, y: number): number | null {
  const camera = must(world.resource(og.Camera));
  const ray = camera.screenToRay(x, y);
  let hitX: number;
  let hitZ: number;
  if (IS_2D) {
    if (Math.abs(ray.direction.z) < 0.0001) {
      hitX = ray.origin.x;
      hitZ = -ray.origin.y;
    } else {
      const t = -ray.origin.z / ray.direction.z;
      hitX = ray.origin.x + ray.direction.x * t;
      hitZ = -(ray.origin.y + ray.direction.y * t);
    }
  } else {
    if (Math.abs(ray.direction.y) < 0.0001) return null;
    const t = -ray.origin.y / ray.direction.y;
    if (t <= 0) return null;
    hitX = ray.origin.x + ray.direction.x * t;
    hitZ = ray.origin.z + ray.direction.z * t;
  }

  let bestIndex: number | null = null;
  let bestDistSq = 1.45 * 1.45;
  for (const pad of BUILD_PADS) {
    const dx = hitX - pad.x;
    const dz = hitZ - pad.z;
    const d2 = dx * dx + dz * dz;
    if (d2 <= bestDistSq) {
      bestDistSq = d2;
      bestIndex = pad.index;
    }
  }
  return bestIndex;
}

function pickPadFromPointer(world: World): number | null {
  for (const ev of world.events(og.PointerDown)) {
    if (ev.button !== "left" && ev.button !== "none") continue;
    const pad = pickPadAtScreen(world, ev.x, ev.y);
    if (pad !== null) return pad;
  }
  const input = must(world.resource(og.Input));
  if (input.pointerInside && input.buttonJustPressed("left")) {
    return pickPadAtScreen(world, input.pointer.x, input.pointer.y);
  }
  return null;
}

function buildTowerStats(spec: TowerSpecValue, upgradeSpec: TowerSpecValue | null): TdTowerStatRow[] {
  const rate = (60 / Math.max(1, spec.fireTicks)).toFixed(1);
  const nextRate = upgradeSpec ? (60 / Math.max(1, upgradeSpec.fireTicks)).toFixed(1) : "";
  const stats: TdTowerStatRow[] = [
    {
      id: "damage",
      labelKey: "kit.td.tower.stat.damage",
      value: spec.damage.toFixed(1),
      next: upgradeSpec ? upgradeSpec.damage.toFixed(1) : "",
    },
    {
      id: "range",
      labelKey: "kit.td.tower.stat.range",
      value: spec.range.toFixed(1),
      next: upgradeSpec ? upgradeSpec.range.toFixed(1) : "",
    },
    {
      id: "rate",
      labelKey: "kit.td.tower.stat.rate",
      value: `${rate}/s`,
      next: nextRate ? `${nextRate}/s` : "",
    },
  ];
  if (spec.splashRadius > 0) {
    stats.push({
      id: "splash",
      labelKey: "kit.td.tower.stat.splash",
      value: spec.splashRadius.toFixed(1),
      next: upgradeSpec && upgradeSpec.splashRadius > 0 ? upgradeSpec.splashRadius.toFixed(1) : "",
    });
  }
  if (spec.slowFactor > 0) {
    stats.push({
      id: "slow",
      labelKey: "kit.td.tower.stat.slow",
      value: `${Math.round(spec.slowFactor * 100)}%`,
      next: upgradeSpec && upgradeSpec.slowFactor > 0 ? `${Math.round(upgradeSpec.slowFactor * 100)}%` : "",
    });
  }
  return stats;
}

/**
 * Despawns retired creeps (and their child og.Stat / og.Status / og.Modifier)
 * BEFORE og.abilityList / og.statList rebuild og.AbilityEntities each tick,
 * guaranteeing og.AbilityEntities never holds a despawned entity handle.
 */
const CleanupCreeps = defineSystem(
  "KitTdCleanupCreeps",
  {
    state: "session",
    value: "playing",
    before: ["og.abilityList"],
    reads: [CreepUnit],
    writes: [Run],
  },
  (_q, _time, world) => {
    const r = must(world.resource(Run));
    let nextMin = r.minCreepId;
    let advancingMin = true;
    for (let id = r.minCreepId; id < r.creepSeq; id++) {
      const e = world.find(`creep-${id}`);
      if (e === null) {
        if (advancingMin) nextMin = id + 1;
        continue;
      }
      const cuRes = world.get(e, CreepUnit);
      if (cuRes.ok && cuRes.value.pendingDespawn !== 0) {
        if (cuRes.value.speedStat !== 0 && world.alive(cuRes.value.speedStat)) {
          must(world.despawn(cuRes.value.speedStat));
        }
        must(world.despawn(e));
        if (advancingMin) nextMin = id + 1;
      } else {
        advancingMin = false;
      }
    }
    if (nextMin !== r.minCreepId) r.minCreepId = nextMin;
  },
);

const Play = defineSystem(
  "KitTowerDefense",
  {
    state: "session",
    value: "playing",
    after: ["og.combat", "og.abilities", "og.panCamera"],
    reads: [og.Input, og.PointerDown, og.PanCamera, TdUiEvent],
    writes: [
      Run,
      ShellAction,
      TowerUnit,
      CreepUnit,
      og.Camera,
      og.Transform,
      og.Parent,
      og.Sprite,
      og.Model,
      og.Vfx,
      og.PathFollower,
      og.Health,
      og.Hurt,
      og.Damaged,
      og.Died,
      og.HurtVolume,
      og.HitVolume,
      og.Projectile,
      og.Stat,
      og.Modifier,
      og.Status,
    ],
  },
  (_q, time, world) => {
    const r = must(world.resource(Run));
    const keep = world.find("kit-keep");
    if (keep === null) return;

    const cache = ensureTableCache(world);
    const bestScore = syncBestScore(world);
    const step = time.scaledDt > 0 ? Math.max(1, Math.round(time.scale)) : 0;

    // Adapt 2D orthographic height on narrow portrait viewports without fighting PanCamera.zoom.
    if (IS_2D) {
      const vp = og.ui.viewport(world);
      const aspect = vp.width / Math.max(1, vp.height);
      const targetHeight = aspect < 4 / 3 ? 16.5 * ((4 / 3) / Math.max(0.45, aspect)) : 16.5;
      const cam = must(world.resource(og.Camera));
      if (Math.abs(cam.height - targetHeight) > 0.05) {
        cam.height = targetHeight;
      }
    }

    // Track real PanCamera movement & zoom telemetry for verification.
    if (r.camMoved === 0 || r.camZoomed === 0) {
      const camAnchor = world.find("kit-cam-anchor");
      if (camAnchor !== null) {
        const pan = must(world.get(camAnchor, og.PanCamera));
        const cam = must(world.resource(og.Camera));
        const movedSq = IS_2D
          ? pan.eased.x * pan.eased.x + pan.eased.y * pan.eased.y
          : pan.eased.x * pan.eased.x + pan.eased.z * pan.eased.z;
        if (movedSq > 0.04) {
          r.camMoved = 1;
          og.assert.reachable("camera panned");
        }
        const zoomChanged = IS_2D
          ? Math.abs(cam.zoom - r.initCamZoom) > 0.03
          : Math.abs(pan.distance - r.initCamDist) > 0.35;
        if (zoomChanged) {
          r.camZoomed = 1;
          og.assert.reachable("camera zoomed");
        }
      }
    }

    if (r.ended !== 0) return;

    const isFreshRun = r.matchTicks === 0;
    if (isFreshRun) {
      r.lastRingPad = 99;
      r.hudAgeTicks = 0;
    }
    r.matchTicks += step;
    const newHits: FloatingNumber[] = [];
    let hudDirty = isFreshRun;

    // 1. Handle pointer pad selection, keyboard actions, and HUD button intents.
    const pickedPad = pickPadFromPointer(world);
    if (pickedPad !== null) {
      if (pickedPad !== r.selectedPad) {
        r.selectedPad = pickedPad;
        playSfx(world, "ui", { pitch: 1.04, gain: 0.7 });
      }
      r.inspectorOpen = world.find(`tower-${pickedPad}`) !== null ? 1 : 0;
      hudDirty = true;
    }

    if (og.input.isActionJustPressed(world, "kit.padPrev")) {
      r.selectedPad = (r.selectedPad + BUILD_PADS.length - 1) % BUILD_PADS.length;
      r.inspectorOpen = world.find(`tower-${r.selectedPad}`) !== null ? 1 : 0;
      playSfx(world, "ui", { pitch: 0.96, gain: 0.7 });
      hudDirty = true;
    }
    if (og.input.isActionJustPressed(world, "kit.padNext")) {
      r.selectedPad = (r.selectedPad + 1) % BUILD_PADS.length;
      r.inspectorOpen = world.find(`tower-${r.selectedPad}`) !== null ? 1 : 0;
      playSfx(world, "ui", { pitch: 1.06, gain: 0.7 });
      hudDirty = true;
    }
    if (og.input.isActionJustPressed(world, "kit.buildArrow") && tryBuildTower(world, cache, r, 0)) hudDirty = true;
    if (og.input.isActionJustPressed(world, "kit.buildCannon") && tryBuildTower(world, cache, r, 1)) hudDirty = true;
    if (og.input.isActionJustPressed(world, "kit.buildFrost") && tryBuildTower(world, cache, r, 2)) hudDirty = true;
    if (og.input.isActionJustPressed(world, "kit.upgrade") && tryUpgradeTower(world, cache, r)) hudDirty = true;
    if (og.input.isActionJustPressed(world, "kit.sell") && trySellTower(world, cache, r, newHits)) hudDirty = true;
    if (og.input.isActionJustPressed(world, "kit.cycleTarget") && tryCycleTargeting(world, r)) hudDirty = true;
    if (og.input.isActionJustPressed(world, "kit.toggleSpeed")) { toggleGameSpeed(world, r); hudDirty = true; }
    if (og.input.isActionJustPressed(world, "kit.sendWave") && startWaveNow(world, cache, r, true)) hudDirty = true;

    for (const ev of world.events(TdUiEvent)) {
      hudDirty = true;
      if (ev.action === "build-arrow") tryBuildTower(world, cache, r, 0);
      else if (ev.action === "build-cannon") tryBuildTower(world, cache, r, 1);
      else if (ev.action === "build-frost") tryBuildTower(world, cache, r, 2);
      else if (ev.action === "upgrade") tryUpgradeTower(world, cache, r);
      else if (ev.action === "sell") trySellTower(world, cache, r, newHits);
      else if (ev.action === "cycle-target") tryCycleTargeting(world, r);
      else if (ev.action === "set-target") tryCycleTargeting(world, r, Number(ev.value));
      else if (ev.action === "toggle-speed") toggleGameSpeed(world, r);
      else if (ev.action === "close-inspector") r.inspectorOpen = 0;
      else if (ev.action === "open-inspector") r.inspectorOpen = 1;
      else if (ev.action === "prev-pad") {
        r.selectedPad = (r.selectedPad + BUILD_PADS.length - 1) % BUILD_PADS.length;
        r.inspectorOpen = world.find(`tower-${r.selectedPad}`) !== null ? 1 : 0;
        playSfx(world, "ui", { pitch: 0.96, gain: 0.7 });
      } else if (ev.action === "next-pad") {
        r.selectedPad = (r.selectedPad + 1) % BUILD_PADS.length;
        r.inspectorOpen = world.find(`tower-${r.selectedPad}`) !== null ? 1 : 0;
        playSfx(world, "ui", { pitch: 1.06, gain: 0.7 });
      } else if (ev.action === "send-wave") startWaveNow(world, cache, r, true);
    }

    // Move tactical selection cursor & range ring preview only when selection or tower state changes.
    const selPad = r.selectedPad % BUILD_PADS.length;
    const selTower = world.find(`tower-${selPad}`);
    const selTowerUnitRes = selTower !== null && world.has(selTower, TowerUnit) ? world.get(selTower, TowerUnit) : null;
    const selTowerUnit = selTowerUnitRes && selTowerUnitRes.ok ? selTowerUnitRes.value : null;
    const selTowerSpec = selTowerUnit !== null ? getTowerByHandle(cache, selTowerUnit.row) : null;
    const previewSpec = getTowerById(cache, TOWER_BASE_IDS[clamp(r.previewTower, 0, TOWER_BASE_IDS.length - 1)]!).spec;
    const ringRadius = selTowerSpec ? selTowerSpec.range : previewSpec.range;
    const ringKindCode = selTowerSpec
      ? selTowerSpec.kind === "cannon"
        ? 2
        : selTowerSpec.kind === "frost"
          ? 3
          : 1
      : 0;
    if (r.lastRingPad !== selPad || r.lastRingKind !== ringKindCode || Math.abs(r.lastRingRange - ringRadius) > 0.01) {
      r.lastRingPad = selPad;
      r.lastRingKind = ringKindCode;
      r.lastRingRange = ringRadius;
      const selPadPos = padPos(BUILD_PADS[selPad]!, IS_2D, 0);
      const cursor = world.find("kit-cursor");
      if (cursor !== null) {
        must(world.set(cursor, og.Transform, {
          position: IS_2D ? { x: selPadPos.x, y: selPadPos.y, z: 0.05 } : { x: selPadPos.x, y: 0, z: selPadPos.z },
        }));
      }
      const rangeRing = world.find("kit-range-ring");
      if (rangeRing !== null) {
        must(world.set(rangeRing, og.Transform, {
          position: IS_2D
            ? { x: selPadPos.x, y: selPadPos.y, z: 0.02 }
            : { x: selPadPos.x, y: 0.04, z: selPadPos.z },
          scale: IS_2D
            ? { x: ringRadius, y: ringRadius, z: 1 }
            : { x: ringRadius, y: 1, z: ringRadius },
        }));
        if (!IS_2D && world.has(rangeRing, og.Model)) {
          const tint: Color = selTowerSpec
            ? towerAccentColor(selTowerSpec.kind)
            : { r: 0.48, g: 0.86, b: 1.0 };
          must(world.set(rangeRing, og.Model, { tint }));
        }
      }
    }

    // 2. Process og.Damaged events from og.Projectile hits -> splash damage + Frost Status slow!
    for (const dmg of world.events(og.Damaged)) {
      if (!world.has(dmg.target, CreepUnit)) continue;
      const creepCheck = must(world.get(dmg.target, CreepUnit));
      if (creepCheck.pendingDespawn !== 0) continue;

      hudDirty = true;
      r.hitSeq++;
      const cp = position(world, dmg.target);
      const hitPos: Vector3 = IS_2D
        ? { x: cp.x, y: cp.y + 0.52, z: cp.z }
        : { x: cp.x, y: cp.y + 1.35, z: cp.z };

      let hitColor: Color = COLOR_GOLD;
      const isCrit = dmg.amount >= 4;

      if (dmg.source !== 0 && world.has(dmg.source, TowerUnit)) {
        const unit = must(world.get(dmg.source, TowerUnit));
        const spec = getTowerByHandle(cache, unit.row);
        hitColor = towerAccentColor(spec.kind);

        if (dmg.swing === 0) {
          playSfx(world, "hit", { pitch: spec.kind === "cannon" ? 0.72 : spec.kind === "frost" ? 1.32 : 1.06, gain: 0.46 });
          spawnVfx(world, "hit-spark", IS_2D ? { x: cp.x, y: cp.y, z: 0.3 } : { x: cp.x, y: 0.85, z: cp.z }, {
            tint: hitColor,
            scale: spec.kind === "cannon" ? 0.85 : 0.55,
          });
        }

        // Splash blast from Siege Mortar (swing === 0 marks direct projectile hit; swing === 1 marks splash).
        if (spec.splashRadius > 0 && dmg.swing === 0) {
          spawnVfx(world, "burst-ring", IS_2D ? { x: cp.x, y: cp.y, z: 0.25 } : { x: cp.x, y: 0.25, z: cp.z }, {
            tint: COLOR_ORANGE,
            scale: spec.splashRadius * 0.62,
          });
          const splashSq = spec.splashRadius * spec.splashRadius;
          const splashDmg = spec.damage * 0.65;
          for (let id = r.minCreepId; id < r.creepSeq; id++) {
            const other = world.find(`creep-${id}`);
            if (other === null || other === dmg.target || !world.has(other, og.Health)) continue;
            const ocu = world.get(other, CreepUnit);
            if (!ocu.ok || ocu.value.pendingDespawn !== 0) continue;
            const oh = must(world.get(other, og.Health));
            if (oh.dead) continue;
            const op = position(world, other);
            const dx = op.x - cp.x;
            const dy = IS_2D ? op.y - cp.y : 0;
            const dz = IS_2D ? 0 : op.z - cp.z;
            if (dx * dx + dy * dy + dz * dz <= splashSq) {
              og.combat.damage(world, {
                target: other,
                amount: splashDmg,
                source: dmg.source,
                swing: 1,
                point: op,
              });
              r.splashHits++;
              og.assert.reachable("splash damage landed");
            }
          }
        }

        // Frost chill Status + Modifier on creep's speed og.Stat (scaled cleanly to gameSpeed so slow expires reliably).
        if (spec.slowFactor > 0 && spec.slowTicks > 0) {
          const ch = must(world.get(dmg.target, og.Health));
          if (!ch.dead && creepCheck.speedStat !== 0) {
            const appliedTicks = Math.max(20, Math.round(spec.slowTicks / Math.max(1, r.gameSpeed)));
            const status = must(world.spawn({ parent: dmg.target, bare: true }));
            must(world.insert(status, og.Status, {
              kind: "chill",
              stacking: "strongest",
              strength: spec.slowFactor,
              ticks: appliedTicks,
              stacks: 1,
              maxStacks: 1,
              periodTicks: 0,
            }));
            const mod = must(world.spawn({ parent: status, bare: true }));
            must(world.insert(mod, og.Modifier, {
              stat: creepCheck.speedStat,
              op: "percent",
              amount: -spec.slowFactor,
            }));
            must(world.set(dmg.target, CreepUnit, {
              chilled: 1,
              chillTicksLeft: appliedTicks,
              chillMaxTicks: appliedTicks,
            }));
            setCreepVisualChill(world, dmg.target, creepCheck.archetype, creepCheck.bodySprite, true);
            spawnVfx(world, "burst-ring", IS_2D ? { x: cp.x, y: cp.y, z: 0.25 } : { x: cp.x, y: 0.35, z: cp.z }, {
              tint: COLOR_CYAN,
              scale: 0.6,
            });
            r.chillApps++;
            og.assert.reachable("frost slow applied");
          }
        }
      }

      newHits.push(
        ...pushDamageNumber([], {
          id: `hit-${r.hitSeq}`,
          at: hitPos,
          amount: Math.max(1, Math.round(dmg.amount)),
          kind: isCrit ? "crit" : "",
          ...(hitColor === COLOR_CYAN ? { color: "#5ce6ff" } : {}),
        }),
      );
    }

    // 3. Process og.Died events -> creep kills (gold + score + VFX) & Citadel Keep defeat.
    for (const death of world.events(og.Died)) {
      if (death.entity === keep) {
        r.ended = 2;
        r.gameSpeed = 1;
        must(og.time.setScale(world, 1));
        const keepHealth = must(world.get(keep, og.Health));
        const saved = recordBestScore(world, r.score);
        playSfx(world, "lose");
        finishKitRun(world, {
          won: false,
          title: "kit.td.outcome.defeat",
          grade: "C",
          score: r.score,
          best: Math.max(bestScore, saved.best),
          stats: [
            { id: "kills", name: "kit.td.stat.kills", value: r.kills, best: false },
            { id: "towers", name: "kit.td.stat.towers", value: r.towersBuilt, best: false },
            { id: "keepHp", name: "kit.td.stat.keepHp", value: Math.round(keepHealth.value), best: false },
          ],
        });
        og.assert.reachable("citadel fell");
        return;
      }
      if (!world.has(death.entity, CreepUnit)) continue;
      const creep = must(world.get(death.entity, CreepUnit));
      if (creep.pendingDespawn !== 0) continue;

      hudDirty = true;
      const cp = position(world, death.entity);
      r.gold += creep.bounty;
      r.kills++;
      r.score += creep.bounty * 10;
      if (r.aliveCreeps > 0) r.aliveCreeps--;
      playSfx(world, "kill", { pitch: creep.boss ? 0.72 : 1.06, gain: creep.boss ? 0.95 : 0.65 });
      playSfx(world, "coin", { pitch: 1.08, gain: 0.38 });
      spawnVfx(world, "pickup-burst", IS_2D ? { x: cp.x, y: cp.y, z: 0.28 } : { x: cp.x, y: 0.8, z: cp.z }, {
        tint: COLOR_GOLD,
        scale: creep.boss ? 1.15 : 0.72,
      });
      r.hitSeq++;
      newHits.push(
        ...pushDamageNumber([], {
          id: `gold-${r.hitSeq}`,
          at: IS_2D ? { x: cp.x, y: cp.y + 0.75, z: cp.z } : { x: cp.x, y: cp.y + 1.65, z: cp.z },
          amount: creep.bounty,
          kind: "heal",
          color: "#f5c842",
        }),
      );
      retireCreepForCleanup(world, death.entity);
      og.assert.reachable("creep defeated");
    }

    // 4. Advance wave countdown & dynamic mixed-archetype creep spawning at West Gate.
    let spawnedThisTick = 0;
    if (r.phase === 0) {
      const prevSec = Math.ceil(r.countdownTicks / 60);
      if (r.countdownTicks > 0) {
        r.countdownTicks = Math.max(0, r.countdownTicks - step);
      }
      if (Math.ceil(r.countdownTicks / 60) !== prevSec) hudDirty = true;
      if (r.countdownTicks === 0) {
        if (startWaveNow(world, cache, r, false)) hudDirty = true;
      }
    } else if (r.phase === 1) {
      if (r.toSpawn > 0) {
        if (r.spawnTimer > 0) r.spawnTimer = Math.max(0, r.spawnTimer - step);
        if (r.spawnTimer === 0) {
          const waveSpec = getWaveSpec(cache, r.wave);
          const archIndex = waveSpec.spawnList[clamp(r.spawnIndex, 0, waveSpec.spawnList.length - 1)] ?? ARCH_SOLDIER;
          spawnCreep(world, r.creepSeq, waveSpec, archIndex);
          if (archIndex === ARCH_RUNNER) r.runnersSpawned++;
          else if (archIndex === ARCH_SOLDIER) r.soldiersSpawned++;
          else if (archIndex === ARCH_TANK) r.tanksSpawned++;
          else if (archIndex === ARCH_BOSS) r.bossSpawned++;
          r.creepSeq++;
          r.spawnIndex++;
          spawnedThisTick++;
          r.toSpawn--;
          r.spawnTimer = waveSpec.spawnIntervalTicks;
          hudDirty = true;
        }
      }
    }

    // 5. Sync creep speeds & Frost slow expiry from og.Stat, collect OverheadBars & Keep breaches.
    let liveCount = 0;
    const liveCreeps: { entity: Entity; dist: number; hp: number; x: number; y: number; z: number }[] = [];
    const creepBars: OverheadBar[] = [];
    for (let id = r.minCreepId; id < r.creepSeq; id++) {
      const creepEntity = world.find(`creep-${id}`);
      if (creepEntity === null || !world.has(creepEntity, CreepUnit)) continue;
      const creepRes = world.get(creepEntity, CreepUnit);
      if (!creepRes.ok || creepRes.value.pendingDespawn !== 0) continue;
      const hpRes = world.get(creepEntity, og.Health);
      if (!hpRes.ok) continue;
      if (hpRes.value.dead) {
        liveCount++;
        continue;
      }
      const pfRes = world.get(creepEntity, og.PathFollower);
      if (!pfRes.ok) continue;
      const pf = pfRes.value;
      const creep = creepRes.value;

      if (pf.distance > 0.5) {
        r.creepPathed = 1;
        if (pf.distance > r.maxCreepDist) r.maxCreepDist = pf.distance;
        og.assert.reachable("creep followed path");
      }

      if (pf.finished) {
        hudDirty = true;
        r.breaches++;
        const kp = position(world, keep);
        og.combat.damage(world, {
          target: keep,
          amount: creep.baseDamage,
          source: creepEntity,
        });
        og.camera.shake(world, 0.35);
        playSfx(world, "hurt");
        spawnVfx(world, "burst-ring", IS_2D ? { x: kp.x, y: kp.y, z: 0.3 } : { x: kp.x, y: 0.8, z: kp.z }, {
          tint: COLOR_CRIMSON,
          scale: 1.25,
        });
        r.hitSeq++;
        newHits.push(
          ...pushDamageNumber([], {
            id: `breach-${r.hitSeq}`,
            at: IS_2D ? { x: kp.x, y: kp.y + 1.0, z: kp.z } : { x: kp.x, y: 2.2, z: kp.z },
            amount: Math.round(creep.baseDamage),
            kind: "crit",
            color: "#ff4b4b",
          }),
        );
        retireCreepForCleanup(world, creepEntity);
        og.assert.reachable("keep breached");
        continue;
      }

      // Sync PathFollower.speed from engine-computed og.Stat and clear chill cleanly once og.Status expires.
      let statSlowed = false;
      if (creep.speedStat !== 0 && world.alive(creep.speedStat)) {
        const statRes = world.get(creep.speedStat, og.Stat);
        if (statRes.ok) {
          const desiredSpeed = Math.max(0.75, statRes.value.value);
          if (Math.abs(pf.speed - desiredSpeed) > 0.01) {
            must(world.set(creepEntity, og.PathFollower, { speed: desiredSpeed }));
          }
          statSlowed = statRes.value.value < statRes.value.base - 0.02;
        }
      }

      let nextChillTicks = creep.chillTicksLeft;
      if (nextChillTicks > 0) {
        nextChillTicks = Math.max(0, nextChillTicks - 1);
      }
      if (creep.chilled !== 0) {
        if (!statSlowed && nextChillTicks === 0) {
          must(world.set(creepEntity, CreepUnit, {
            chilled: 0,
            chillTicksLeft: 0,
            chillMaxTicks: 0,
          }));
          setCreepVisualChill(world, creepEntity, creep.archetype, creep.bodySprite, false);
          r.chillExpired++;
          hudDirty = true;
          og.assert.reachable("frost slow expired");
        } else if (nextChillTicks !== creep.chillTicksLeft) {
          must(world.set(creepEntity, CreepUnit, { chillTicksLeft: nextChillTicks }));
        }
      }

      const cp = position(world, creepEntity);
      liveCount++;
      liveCreeps.push({
        entity: creepEntity,
        dist: pf.distance,
        hp: hpRes.value.value,
        x: cp.x,
        y: cp.y,
        z: cp.z,
      });
      creepBars.push({
        id: `creep-${id}`,
        entity: creepEntity as unknown as number,
        at: formatWorldPoint(cp),
        value: hpRes.value.value,
        max: hpRes.value.max,
        side: "enemy",
        resource: nextChillTicks,
        resourceMax: nextChillTicks > 0 ? Math.max(1, creep.chillMaxTicks) : 0,
      });
    }
    r.aliveCreeps = liveCount + spawnedThisTick;

    // 6. Towers acquire living creep in range by their targeting priority (First / Strongest / Closest) and fire!
    for (let i = 0; i < BUILD_PADS.length; i++) {
      const tower = world.find(`tower-${i}`);
      if (tower === null || !world.has(tower, TowerUnit)) continue;
      const unitRes = world.get(tower, TowerUnit);
      if (!unitRes.ok) continue;
      const unit = unitRes.value;
      if (unit.cooldownTicks > 0) {
        must(world.set(tower, TowerUnit, { cooldownTicks: Math.max(0, unit.cooldownTicks - step) }));
        continue;
      }
      if (liveCreeps.length === 0) continue;
      const spec = getTowerByHandle(cache, unit.row);
      const tp = position(world, tower);
      const rangeSq = spec.range * spec.range;

      let bestTarget: Entity | null = null;
      let bestMetric = -Infinity;
      let bestDistTie = -1;
      for (let j = 0; j < liveCreeps.length; j++) {
        const c = liveCreeps[j]!;
        const dx = c.x - tp.x;
        const dy = IS_2D ? c.y - tp.y : 0;
        const dz = IS_2D ? 0 : c.z - tp.z;
        const d2 = dx * dx + dy * dy + dz * dz;
        if (d2 > rangeSq) continue;

        const metric =
          unit.targeting === 1
            ? c.hp // Strongest
            : unit.targeting === 2
              ? -d2 // Closest
              : c.dist; // First (furthest along path)

        if (metric > bestMetric || (metric === bestMetric && c.dist > bestDistTie)) {
          bestMetric = metric;
          bestDistTie = c.dist;
          bestTarget = c.entity;
        }
      }

      if (bestTarget !== null) {
        fireTowerProjectile(world, tower, spec, bestTarget);
        must(world.set(tower, TowerUnit, { cooldownTicks: spec.fireTicks }));
        r.shotsFired++;
      }
    }

    // 7. Wave completion & victory routing (check Keep still alive).
    const keepHealth = must(world.get(keep, og.Health));
    if (!keepHealth.dead && r.phase === 1 && r.toSpawn === 0 && r.aliveCreeps === 0) {
      hudDirty = true;
      if (r.wave >= TOTAL_WAVES) {
        r.phase = 2;
        r.ended = 1;
        r.gameSpeed = 1;
        must(og.time.setScale(world, 1));
        r.score += Math.round(keepHealth.value) * 150 + r.gold * 2;
        const grade = keepHealth.value >= keepHealth.max ? "S" : keepHealth.value >= keepHealth.max - 2 ? "A" : "B";
        const saved = recordBestScore(world, r.score);
        playSfx(world, "win");
        finishKitRun(world, {
          won: true,
          title: "kit.td.outcome.victory",
          grade,
          score: r.score,
          best: Math.max(bestScore, saved.best),
          stats: [
            { id: "kills", name: "kit.td.stat.kills", value: r.kills, best: saved.isNewBest },
            { id: "towers", name: "kit.td.stat.towers", value: r.towersBuilt, best: false },
            { id: "upgrades", name: "kit.td.stat.upgrades", value: r.upgrades, best: false },
            { id: "keepHp", name: "kit.td.stat.keepHp", value: Math.round(keepHealth.value), best: false },
            { id: "gold", name: "kit.td.stat.gold", value: r.gold, best: false },
          ],
        });
        og.assert.reachable("all waves cleared");
      } else {
        r.wave++;
        r.phase = 0;
        r.countdownTicks = WAVE_COUNTDOWN_TICKS;
        playSfx(world, "coin", { pitch: 1.18, gain: 0.65 });
      }
    }

    // 8. Push reactive HUD snapshot immediately on events or at 10Hz for smooth bars/clock.
    r.hudAgeTicks += Math.max(1, step);
    if (!hudDirty && r.hudAgeTicks < 6) return;
    const elapsedHudTicks = r.hudAgeTicks;
    r.hudAgeTicks = 0;

    const activeWaveSpec = getWaveSpec(cache, Math.min(r.wave, TOTAL_WAVES));
    const upgradeHandle = selTowerSpec ? (selTowerSpec.upgradeRow as number) : 0;
    const upgradeSpec = upgradeHandle ? getTowerByHandle(cache, upgradeHandle) : null;

    const arrowSpec = getTowerById(cache, "arrow-1").spec;
    const cannonSpec = getTowerById(cache, "cannon-1").spec;
    const frostSpec = getTowerById(cache, "frost-1").spec;

    const selectedTower: TdSelectedTower | null = selTowerSpec && selTowerUnit
      ? {
          nameKey: selTowerSpec.nameKey,
          glyph: selTowerSpec.glyph,
          tier: selTowerSpec.tier,
          targeting: selTowerUnit.targeting,
          sellRefund: selTowerSpec.sellRefund,
          upgradeNameKey: upgradeSpec ? upgradeSpec.nameKey : selTowerSpec.nameKey,
          upgradeDescKey: upgradeSpec ? upgradeSpec.descKey : selTowerSpec.descKey,
          upgradeCost: upgradeSpec ? upgradeSpec.cost : 0,
          upgradeState:
            upgradeSpec === null
              ? "maxed"
              : r.gold >= upgradeSpec.cost
                ? "affordable"
                : "unaffordable",
          stats: buildTowerStats(selTowerSpec, upgradeSpec),
        }
      : null;

    const commands: TdCommandSlot[] = [
      {
        id: "build-arrow",
        nameKey: "kit.td.cmd.arrow",
        detailKey: arrowSpec.descKey,
        glyph: arrowSpec.glyph,
        key: "1",
        enabled: selTower === null,
        affordable: r.gold >= arrowSpec.cost,
        cost: `${arrowSpec.cost}`,
        active: selTower === null && r.previewTower === 0,
        reasonKey: selTower !== null ? "kit.td.reason.occupied" : r.gold < arrowSpec.cost ? "kit.td.reason.gold" : "",
        reasonCost: arrowSpec.cost,
      },
      {
        id: "build-cannon",
        nameKey: "kit.td.cmd.cannon",
        detailKey: cannonSpec.descKey,
        glyph: cannonSpec.glyph,
        key: "2",
        enabled: selTower === null,
        affordable: r.gold >= cannonSpec.cost,
        cost: `${cannonSpec.cost}`,
        active: selTower === null && r.previewTower === 1,
        reasonKey: selTower !== null ? "kit.td.reason.occupied" : r.gold < cannonSpec.cost ? "kit.td.reason.gold" : "",
        reasonCost: cannonSpec.cost,
      },
      {
        id: "build-frost",
        nameKey: "kit.td.cmd.frost",
        detailKey: frostSpec.descKey,
        glyph: frostSpec.glyph,
        key: "3",
        enabled: selTower === null,
        affordable: r.gold >= frostSpec.cost,
        cost: `${frostSpec.cost}`,
        active: selTower === null && r.previewTower === 2,
        reasonKey: selTower !== null ? "kit.td.reason.occupied" : r.gold < frostSpec.cost ? "kit.td.reason.gold" : "",
        reasonCost: frostSpec.cost,
      },
      {
        id: "upgrade",
        nameKey: "kit.td.cmd.upgrade",
        detailKey: upgradeSpec
          ? upgradeSpec.descKey
          : selTower === null
            ? "kit.td.cmd.upgrade.desc"
            : "kit.td.reason.maxed",
        glyph: "star",
        key: "U",
        enabled: selTower !== null && upgradeSpec !== null,
        affordable: selTower === null ? true : upgradeSpec !== null && r.gold >= upgradeSpec.cost,
        cost: upgradeSpec ? `${upgradeSpec.cost}` : "",
        active: false,
        reasonKey:
          selTower === null
            ? "kit.td.reason.empty"
            : upgradeSpec === null
              ? "kit.td.reason.maxed"
              : r.gold < upgradeSpec.cost
                ? "kit.td.reason.gold"
                : "",
        reasonCost: upgradeSpec?.cost ?? 0,
      },
      {
        id: "sell",
        nameKey: "kit.td.cmd.sell",
        detailKey: "kit.td.cmd.sell.desc",
        glyph: "close",
        key: "R",
        enabled: selTower !== null,
        affordable: true,
        cost: selTowerSpec ? `+${selTowerSpec.sellRefund}` : "",
        active: false,
        reasonKey: selTower === null ? "kit.td.reason.empty" : "",
        reasonCost: 0,
      },
      {
        id: "prev-pad",
        nameKey: "kit.td.cmd.prevPad",
        detailKey: "kit.td.cmd.prevPad.desc",
        glyph: "chevronLeft",
        key: "Q",
        enabled: true,
        affordable: true,
        cost: "",
        active: false,
        reasonKey: "",
        reasonCost: 0,
      },
      {
        id: "next-pad",
        nameKey: "kit.td.cmd.nextPad",
        detailKey: "kit.td.cmd.nextPad.desc",
        glyph: "chevronRight",
        key: "E",
        enabled: true,
        affordable: true,
        cost: "",
        active: false,
        reasonKey: "",
        reasonCost: 0,
      },
      {
        id: "send-wave",
        nameKey: "kit.td.cmd.sendWave",
        detailKey: "kit.td.cmd.sendWave.desc",
        glyph: "play",
        key: "Spc",
        enabled: r.phase === 0 && r.wave <= TOTAL_WAVES,
        affordable: true,
        cost: r.phase === 0 ? `+${EARLY_CALL_BONUS}` : "",
        active: r.phase === 1,
        reasonKey: r.phase === 1 ? "kit.td.reason.waveActive" : "",
        reasonCost: 0,
      },
    ];

    const focusedCommand =
      selTower !== null
        ? upgradeSpec !== null
          ? "upgrade"
          : "sell"
        : r.previewTower === 1
          ? "build-cannon"
          : r.previewTower === 2
            ? "build-frost"
            : "build-arrow";

    must(tdHud(world).update((prev) => {
      const aged = isFreshRun ? [] : stepDamageNumbers(prev.hits, elapsedHudTicks);
      const merged = newHits.length > 0 ? [...aged, ...newHits].slice(-12) : aged;
      return {
        gold: r.gold,
        keepHp: Math.max(0, Math.round(keepHealth.value)),
        keepMax: Math.max(1, Math.round(keepHealth.max)),
        wave: Math.min(r.wave, TOTAL_WAVES),
        waves: TOTAL_WAVES,
        waveNameKey: activeWaveSpec.nameKey,
        waveEnemies: activeWaveSpec.enemyRows,
        phase: r.phase === 2 ? "done" : r.phase === 1 ? "active" : "countdown",
        countdownSec: Math.ceil(r.countdownTicks / 60),
        countdownTotal: Math.round(WAVE_COUNTDOWN_TICKS / 60),
        canCallEarly: r.phase === 0 && r.wave <= TOTAL_WAVES,
        earlyBonus: EARLY_CALL_BONUS,
        kills: r.kills,
        gameSpeed: r.gameSpeed,
        matchTime: formatClock(r.matchTicks),
        selectedPad: selPad,
        selectedTower,
        inspectorOpen: selectedTower !== null && r.inspectorOpen !== 0,
        focusedCommand,
        commands,
        creepBars,
        hits: merged,
        bestScore,
        ended: r.ended,
      };
    }));
  },
);

export const kit = {
  resources: [Run],
  systems: [CleanupCreeps, ...og.systems.cameras, ...og.systems.abilities, ...og.systems.combat, Play],
  commands: {
    td_ui: (world: World, args: readonly string[]) => sendTdUi(world, args[0] ?? "", args[1] ?? ""),
  },
  start(world: World) {
    tableCacheStore(world).cache.set(null);
    must(og.time.setScale(world, 1));
    // Load checked tower & wave tables (TowerRow carries self-referencing upgradeRow TableRow refs).
    must(og.table.load(world, "base/kit/tables/towers", TowerRow));
    must(og.table.load(world, "base/kit/tables/waves", WaveRow));
    ensureTableCache(world);

    // Define PanCamera pan/zoom + tower defense actions.
    must(og.input.defineAction(world, {
      name: "kit.pan",
      label: "Pan Camera",
      kind: "axis2",
      bindings: [
        { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" },
        { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" },
        { control: "pad.leftXY" },
        { control: "pad.dpad" },
      ],
    }));
    must(og.input.defineAction(world, {
      name: "kit.zoom",
      label: "Zoom Camera",
      kind: "axis",
      bindings: [
        { negative: "KeyZ", positive: "KeyX" },
        { negative: "Equal", positive: "Minus" },
        { control: "wheel.y", scale: -2.0 },
      ],
    }));
    for (const spec of [
      { name: "kit.buildArrow", label: "Build Arrow Tower", bindings: [{ control: "Digit1" }] },
      { name: "kit.buildCannon", label: "Build Siege Mortar", bindings: [{ control: "Digit2" }] },
      { name: "kit.buildFrost", label: "Build Frost Obelisk", bindings: [{ control: "Digit3" }] },
      { name: "kit.upgrade", label: "Upgrade Tower", bindings: [{ control: "KeyU" }, { control: "Digit4" }, { control: "pad.y" }] },
      { name: "kit.sell", label: "Sell Tower", bindings: [{ control: "KeyR" }, { control: "Backspace" }, { control: "pad.b" }] },
      { name: "kit.cycleTarget", label: "Cycle Targeting Priority", bindings: [{ control: "KeyF" }] },
      { name: "kit.toggleSpeed", label: "Toggle 1x/2x Speed", bindings: [{ control: "KeyT" }, { control: "Tab" }, { control: "pad.x" }] },
      { name: "kit.padPrev", label: "Previous Pad", bindings: [{ control: "KeyQ" }, { control: "BracketLeft" }, { control: "pad.leftBumper" }] },
      { name: "kit.padNext", label: "Next Pad", bindings: [{ control: "KeyE" }, { control: "BracketRight" }, { control: "pad.rightBumper" }] },
      { name: "kit.sendWave", label: "Send Wave", bindings: [{ control: "Space" }, { control: "pad.a" }] },
    ]) {
      must(og.input.defineAction(world, { name: spec.name, label: spec.label, kind: "button", bindings: spec.bindings }));
    }

    // Configure Camera & PanCamera per supported view (2D ortho vs Isometric 2.5D vs Third-Person 3D).
    const camera = must(world.resource(og.Camera));
    const anchor = world.find("kit-cam-anchor");
    const r = must(world.resource(Run));
    if (IS_2D) {
      camera.orthographic = true;
      camera.height = 16.5;
      camera.zoom = 1.0;
      camera.position = { x: 0, y: 0, z: 20 };
      camera.background = { r: 0.42, g: 0.62, b: 0.80 };
      r.initCamZoom = 1.0;
      r.initCamDist = 20;
      if (anchor !== null) {
        must(world.set(anchor, og.PanCamera, {
          minZoom: 0.65,
          maxZoom: 1.85,
          boundsMin: { x: -6.5, y: -4.5 },
          boundsMax: { x: 6.5, y: 4.5 },
          primed: false,
        }));
      }
    } else if (kitView === "isometric-2.5d") {
      camera.orthographic = false;
      camera.fov = 34;
      camera.zoom = 1.0;
      camera.background = { r: 0.56, g: 0.76, b: 0.94 };
      r.initCamZoom = 1.0;
      r.initCamDist = 24.5;
      if (anchor !== null) {
        must(world.set(anchor, og.PanCamera, {
          distance: 24.5,
          minDistance: 14,
          maxDistance: 35,
          pitch: 0.85,
          yaw: 0.40,
          boundsMin: { x: -6.5, y: -4.5 },
          boundsMax: { x: 6.5, y: 4.5 },
          primed: false,
        }));
      }
    } else {
      // third-person-3d tactical angled overlook
      camera.orthographic = false;
      camera.fov = 44;
      camera.zoom = 1.0;
      camera.background = { r: 0.56, g: 0.76, b: 0.94 };
      r.initCamZoom = 1.0;
      r.initCamDist = 21.0;
      if (anchor !== null) {
        must(world.set(anchor, og.PanCamera, {
          distance: 21.0,
          minDistance: 12,
          maxDistance: 32,
          pitch: 0.72,
          yaw: 0.0,
          boundsMin: { x: -6.5, y: -4.5 },
          boundsMax: { x: 6.5, y: 4.5 },
          primed: false,
        }));
      }
    }

    tdHud(world);
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const keep = world.find("kit-keep");
    const keepHp = keep !== null ? Math.round(must(world.get(keep, og.Health)).value) : 0;
    const anchor = world.find("kit-cam-anchor");
    const pan = anchor !== null ? must(world.get(anchor, og.PanCamera)) : null;
    const cam = must(world.resource(og.Camera));
    const selTower = world.find(`tower-${r.selectedPad % BUILD_PADS.length}`);
    const selUnit = selTower !== null && world.has(selTower, TowerUnit) ? world.get(selTower, TowerUnit) : null;
    return {
      gold: r.gold,
      keepHp,
      wave: r.wave,
      phase: r.phase,
      selectedPad: r.selectedPad,
      selectedTargeting: selUnit && selUnit.ok ? selUnit.value.targeting : -1,
      gameSpeed: r.gameSpeed,
      speedToggles: r.speedToggles,
      targetChanges: r.targetChanges,
      towersBuilt: r.towersBuilt,
      towersActive: r.towersActive,
      upgrades: r.upgrades,
      sells: r.sells,
      shotsFired: r.shotsFired,
      kills: r.kills,
      splashHits: r.splashHits,
      chillApps: r.chillApps,
      chillExpired: r.chillExpired,
      runnersSpawned: r.runnersSpawned,
      soldiersSpawned: r.soldiersSpawned,
      tanksSpawned: r.tanksSpawned,
      bossSpawned: r.bossSpawned,
      breaches: r.breaches,
      earlyCalls: r.earlyCalls,
      score: r.score,
      ended: r.ended,
      camMoved: r.camMoved,
      camZoomed: r.camZoomed,
      camX: pan ? Math.round(pan.eased.x * 100) / 100 : 0,
      camZoom: IS_2D ? Math.round(cam.zoom * 100) / 100 : Math.round((pan?.distance ?? 0) * 100) / 100,
      creepPathed: r.creepPathed,
      maxCreepDist: Math.round(r.maxCreepDist * 10) / 10,
      missingRows: og.table.missing(world).length,
    };
  },
};
