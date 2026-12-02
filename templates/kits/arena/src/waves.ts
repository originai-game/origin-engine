import { og, math, defineComponent, f32, u32, type Entity, type World } from "@origingame/engine";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import { clamp, formatWorldPoint, must, playSfx, position, spawnVfx } from "./kit-support.ts";
import { rigMeta } from "./rig/rig.ts";
import { WaveRow } from "./schema/waves.ts";

export const WAVE_IDS = ["wave-1", "wave-2", "wave-3"] as const;
export const TOTAL_WAVES = WAVE_IDS.length;
export const TOTAL_RIVALS = 7;

export const ARCHETYPE_SKIRMISHER = 0;
export const ARCHETYPE_ARCHER = 1;
export const ARCHETYPE_CHARGER = 2;

export const CHARGER_STUN_TICKS = 160;
const WALL_COLLIDER_LAYER = 1;
const ARCHER_BOLT_SPEED = 9.8;
const CHARGER_RUSH_SPEED = 10.4;
const CHARGER_RUSH_TICKS = 38;

const RIVAL_ARCHETYPES: readonly number[] = [
  ARCHETYPE_SKIRMISHER, // rival-0 (Wave 1)
  ARCHETYPE_ARCHER,     // rival-1 (Wave 1)
  ARCHETYPE_CHARGER,    // rival-2 (Wave 2)
  ARCHETYPE_ARCHER,     // rival-3 (Wave 2)
  ARCHETYPE_CHARGER,    // rival-4 (Wave 3)
  ARCHETYPE_ARCHER,     // rival-5 (Wave 3)
  ARCHETYPE_SKIRMISHER, // rival-6 (Wave 3 Champion)
];

const WAVE_RANGES: readonly (readonly [number, number])[] = [
  [0, 2],
  [2, 4],
  [4, 7],
];

const WAVE_SPAWNS: readonly (readonly [number, number])[] = [
  [-1.2, -4.4], // Wave 1 Skirmisher
  [2.4, -5.0],  // Wave 1 Archer
  [-4.8, -5.8], // Wave 2 Charger (north of NW pillar for clean pillar-slam baiting)
  [3.4, -5.2],  // Wave 2 Archer
  [4.8, -5.8],  // Wave 3 Charger (north of NE pillar)
  [-3.2, -5.4], // Wave 3 Archer
  [0.0, -5.6],  // Wave 3 Skirmisher Champion
];

export const Rival = defineComponent("ArenaRival", {
  wave: u32(1),
  active: u32(0),
  archetype: u32(0),
  damage: f32(1),
  baseSpeed: f32(2.35),
  attackRange: f32(1.5),
  telegraphTicks: u32(28),
  telegraphLeft: u32(0),
  attackCooldown: u32(0),
  chargeTicks: u32(0),
  chargeDirX: f32(0),
  chargeDirZ: f32(1),
  stunTicks: u32(0),
  knockX: f32(0),
  knockZ: f32(0),
  knockTicks: u32(0),
});

// Exact half-extents of the four symmetrical pillars (1.35 x 1.35 in both 3D and 2D).
export const PILLARS_2D = [
  { x: -4.8, y: 3.6, hw: 0.675, hh: 0.675 },
  { x: 4.8, y: 3.6, hw: 0.675, hh: 0.675 },
  { x: -4.8, y: -3.6, hw: 0.675, hh: 0.675 },
  { x: 4.8, y: -3.6, hw: 0.675, hh: 0.675 },
] as const;

export function hitsPillar(x: number, axis2: number, radius: number): { x: number; y: number; hw: number; hh: number } | null {
  for (const p of PILLARS_2D) {
    if (Math.abs(x - p.x) < p.hw + radius && Math.abs(axis2 - p.y) < p.hh + radius) {
      return p;
    }
  }
  return null;
}

/** Axis-separated 2D arena & pillar collision resolver (with sub-stepping so dashes never tunnel). */
export function resolve2dMove(
  prevX: number,
  prevY: number,
  targetX: number,
  targetY: number,
  half: number,
): { x: number; y: number } {
  const dx = targetX - prevX;
  const dy = targetY - prevY;
  const dist = math.sqrt(dx * dx + dy * dy);
  const steps = Math.max(1, Math.ceil(dist / 0.3));
  let x = prevX;
  let y = prevY;
  const maxX = 9.5 - half;
  const maxY = 7.5 - half;
  for (let s = 1; s <= steps; s++) {
    const nx = clamp(prevX + (dx * s) / steps, -maxX, maxX);
    const ny = clamp(prevY + (dy * s) / steps, -maxY, maxY);
    let rx = nx;
    for (const p of PILLARS_2D) {
      const minX = p.hw + half;
      const minY = p.hh + half;
      if (Math.abs(y - p.y) < minY && Math.abs(rx - p.x) < minX) {
        rx = x <= p.x ? p.x - minX : p.x + minX;
      }
    }
    x = clamp(rx, -maxX, maxX);
    let ry = ny;
    for (const p of PILLARS_2D) {
      const minX = p.hw + half;
      const minY = p.hh + half;
      if (Math.abs(x - p.x) < minX && Math.abs(ry - p.y) < minY) {
        ry = y <= p.y ? p.y - minY : p.y + minY;
      }
    }
    y = clamp(ry, -maxY, maxY);
  }
  return { x, y };
}

/** Clamp a ground-plane point outside all four pillars and within arena walls (works in both 2D and 3D). */
export function clampArenaGround(x: number, axis2: number, half: number): { x: number; axis2: number } {
  const maxX = 9.4 - half;
  const max2 = 7.4 - half;
  let cx = clamp(x, -maxX, maxX);
  let c2 = clamp(axis2, -max2, max2);
  for (const p of PILLARS_2D) {
    const minX = p.hw + half;
    const min2 = p.hh + half;
    const dx = cx - p.x;
    const d2 = c2 - p.y;
    if (Math.abs(dx) < minX && Math.abs(d2) < min2) {
      if (minX - Math.abs(dx) < min2 - Math.abs(d2)) {
        cx = p.x + (dx >= 0 ? minX : -minX);
      } else {
        c2 = p.y + (d2 >= 0 ? min2 : -min2);
      }
    }
  }
  return { x: clamp(cx, -maxX, maxX), axis2: clamp(c2, -max2, max2) };
}

export function loadWaveTable(world: World) {
  must(og.table.load(world, "base/kit/tables/waves", WaveRow));
}

export function getWaveSpec(world: World, waveIndex: number) {
  const id = WAVE_IDS[Math.max(0, Math.min(WAVE_IDS.length - 1, waveIndex))]!;
  const row = must(og.table.row(world, "base/kit/tables/waves", id));
  return must(og.table.get(world, row, WaveRow));
}

function build2dArenaGrid(world: World) {
  const width = 40;
  const height = 32;
  const cellSize = 0.5;
  const originX = -10;
  const originY = -8;
  const costs = new Uint8Array(width * height);
  costs.fill(1);
  for (let row = 0; row < height; row++) {
    const cy = originY + (row + 0.5) * cellSize;
    for (let col = 0; col < width; col++) {
      const cx = originX + (col + 0.5) * cellSize;
      if (col === 0 || col === width - 1 || row === 0 || row === height - 1) {
        costs[row * width + col] = 0;
        continue;
      }
      for (const p of PILLARS_2D) {
        // Inflate pillar cells by agent radius so 2D paths steer cleanly around pillar corners.
        if (Math.abs(cx - p.x) <= p.hw + 0.45 && Math.abs(cy - p.y) <= p.hh + 0.45) {
          costs[row * width + col] = 0;
          break;
        }
      }
    }
  }
  return must(og.nav.grid(world, {
    width,
    height,
    cellSize,
    origin: { x: originX, y: originY },
    costs,
  }));
}

function rivalWaveIndex(index: number): number {
  for (let w = 0; w < WAVE_RANGES.length; w++) {
    const [start, end] = WAVE_RANGES[w]!;
    if (index >= start && index < end) return w;
  }
  return WAVE_RANGES.length - 1;
}

export function setupRivals(world: World) {
  const nav2d = rigMeta.is2d ? build2dArenaGrid(world) : null;
  for (let i = 0; i < TOTAL_RIVALS; i++) {
    const e = world.find(`rival-${i}`);
    if (e === null) continue;
    const waveIdx = rivalWaveIndex(i);
    const spec = getWaveSpec(world, waveIdx);
    const archetype = RIVAL_ARCHETYPES[i] ?? ARCHETYPE_SKIRMISHER;
    const speed = archetype === ARCHETYPE_CHARGER
      ? spec.speed * 0.85
      : archetype === ARCHETYPE_ARCHER
        ? spec.speed * 0.92
        : spec.speed;
    must(world.insert(e, Rival, {
      wave: spec.wave,
      active: 0,
      archetype,
      damage: spec.damage,
      baseSpeed: speed,
      attackRange: spec.attackRange,
      telegraphTicks: spec.telegraphTicks,
      telegraphLeft: 0,
      attackCooldown: 0,
      chargeTicks: 0,
      chargeDirX: 0,
      chargeDirZ: 1,
      stunTicks: 0,
      knockX: 0,
      knockZ: 0,
      knockTicks: 0,
    }));
    if (nav2d !== null) {
      must(world.set(e, og.NavAgent, { nav: nav2d, speed, seeking: false }));
    } else {
      must(world.set(e, og.NavAgent, { speed, seeking: false }));
    }
    must(world.set(e, og.AiAgent, { active: false }));
    must(world.set(e, og.Transform, {
      position: rigMeta.is2d ? { x: 0, y: 100, z: 0 } : { x: 0, y: -30, z: -100 },
      scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
    }));
  }
}

export function spawnWave(world: World, waveIndex: number) {
  const spec = getWaveSpec(world, waveIndex);
  const [startIdx, endIdx] = WAVE_RANGES[Math.max(0, Math.min(WAVE_RANGES.length - 1, waveIndex))]!;
  for (let i = startIdx; i < endIdx; i++) {
    const e = world.find(`rival-${i}`);
    if (e === null) continue;
    const [sx, sz] = WAVE_SPAWNS[i]!;
    const archetype = RIVAL_ARCHETYPES[i] ?? ARCHETYPE_SKIRMISHER;
    const hp = archetype === ARCHETYPE_CHARGER
      ? spec.hp + 2
      : archetype === ARCHETYPE_ARCHER
        ? Math.max(2, spec.hp - 1)
        : spec.hp;
    const speed = archetype === ARCHETYPE_CHARGER
      ? spec.speed * 0.85
      : archetype === ARCHETYPE_ARCHER
        ? spec.speed * 0.92
        : spec.speed;
    const spawnPos = rigMeta.is2d ? { x: sx, y: -sz, z: 0 } : { x: sx, y: 0, z: sz };
    must(world.set(e, og.Transform, {
      position: spawnPos,
      scale: { x: 1, y: 1, z: 1 },
    }));
    must(world.set(e, og.Health, { value: hp, max: hp, dead: false }));
    must(world.set(e, og.NavAgent, { speed, seeking: false, drive: true }));
    must(world.set(e, og.AiAgent, { active: true }));
    must(og.ai.restart(world, e));
    must(world.set(e, Rival, {
      wave: spec.wave,
      active: 1,
      archetype,
      damage: archetype === ARCHETYPE_CHARGER ? Math.max(2, spec.damage) : spec.damage,
      baseSpeed: speed,
      attackRange: spec.attackRange,
      telegraphTicks: spec.telegraphTicks,
      telegraphLeft: 0,
      attackCooldown: archetype === ARCHETYPE_ARCHER ? 26 : archetype === ARCHETYPE_CHARGER ? 12 : 16,
      chargeTicks: 0,
      chargeDirX: 0,
      chargeDirZ: rigMeta.is2d ? -1 : 1,
      stunTicks: 0,
      knockX: 0,
      knockZ: 0,
      knockTicks: 0,
    }));
    spawnVfx(world, "burst-ring", rigMeta.is2d ? spawnPos : { x: spawnPos.x, y: 0.25, z: spawnPos.z }, {
      scale: 0.85,
      tint: archetype === ARCHETYPE_CHARGER
        ? { r: 0.95, g: 0.42, b: 0.18 }
        : archetype === ARCHETYPE_ARCHER
          ? { r: 0.24, g: 0.85, b: 0.58 }
          : { r: 0.95, g: 0.26, b: 0.24 },
    });
  }
  return spec;
}

/** Spawn fresh mid-arena Heal and Fury pickups between waves. */
export function spawnWavePickups(world: World, waveNumber: number): number {
  const healPos = waveNumber % 2 === 0
    ? (rigMeta.is2d ? { x: 3.0, y: 0.0, z: 0 } : { x: 3.0, y: 0.45, z: 0.0 })
    : (rigMeta.is2d ? { x: -3.0, y: 0.0, z: 0 } : { x: -3.0, y: 0.45, z: 0.0 });
  const furyPos = waveNumber % 2 === 0
    ? (rigMeta.is2d ? { x: 0.0, y: 1.5, z: 0 } : { x: 0.0, y: 0.45, z: -1.5 })
    : (rigMeta.is2d ? { x: 0.0, y: -0.2, z: 0 } : { x: 0.0, y: 0.45, z: 0.2 });

  const healPrefab = must(og.load.prefab(world, "base/kit/pickup-heal"));
  const furyPrefab = must(og.load.prefab(world, "base/kit/pickup-fury"));
  let spawned = 0;

  const healName = `wave-${waveNumber}-heal`;
  if (world.find(healName) === null) {
    must(world.instantiate(healPrefab, { name: healName, position: healPos }));
    spawnVfx(world, "pickup-burst", healPos, { scale: 0.9, tint: { r: 0.25, g: 0.92, b: 0.52 } });
    spawned++;
  }
  const furyName = `wave-${waveNumber}-fury`;
  if (world.find(furyName) === null) {
    must(world.instantiate(furyPrefab, { name: furyName, position: furyPos }));
    spawnVfx(world, "pickup-burst", furyPos, { scale: 0.9, tint: { r: 1.0, g: 0.56, b: 0.16 } });
    spawned++;
  }
  if (spawned > 0) {
    playSfx(world, "beacon", { pitch: 1.08, gain: 0.7 });
  }
  return spawned;
}

export function applyRivalKnockback(
  world: World,
  rivalEntity: Entity,
  fromPos: { x: number; y: number; z: number },
  strength: number,
): boolean {
  const rival = world.get(rivalEntity, Rival);
  if (!rival.ok || rival.value.active === 0) return false;
  const rp = position(world, rivalEntity);
  const dx = rp.x - fromPos.x;
  const d2 = rigMeta.is2d ? rp.y - fromPos.y : rp.z - fromPos.z;
  const len = math.sqrt(dx * dx + d2 * d2);
  const nx = len > 0.001 ? dx / len : 0;
  const n2 = len > 0.001 ? d2 / len : (rigMeta.is2d ? 1 : -1);
  // Chargers resist knockback unless stunned!
  const resist = rival.value.archetype === ARCHETYPE_CHARGER && rival.value.stunTicks === 0 ? 0.45 : 1;
  must(world.set(rivalEntity, Rival, {
    knockX: nx * strength * resist,
    knockZ: n2 * strength * resist,
    knockTicks: 6,
  }));
  return true;
}

function fireArcherBolt(
  world: World,
  archer: Entity,
  origin: { x: number; y: number; z: number },
  dx: number,
  d2: number,
  damage: number,
) {
  const len = math.sqrt(dx * dx + d2 * d2) || 1;
  const ux = dx / len;
  const u2 = d2 / len;
  playSfx(world, "shoot", { pitch: 0.88, gain: 0.65 });

  let bolt: Entity;
  if (rigMeta.is2d) {
    const spawnAt = { x: origin.x + ux * 0.72, y: origin.y + u2 * 0.72, z: 0 };
    const angle = math.atan2(-ux, u2);
    bolt = must(world.spawn({
      position: spawnAt,
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, angle),
    }));
    must(world.insert(bolt, og.Sprite, {
      width: 0.2,
      height: 0.52,
      color: { r: 1.0, g: 0.62, b: 0.18 },
    }));
  } else {
    const spawnAt = { x: origin.x + ux * 0.75, y: 0.95, z: origin.z + u2 * 0.75 };
    const yaw = math.atan2(-ux, -u2);
    bolt = must(world.instantiate(must(og.load.gltf(world, "base/kit/bolt-model")), {
      position: spawnAt,
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, yaw),
    }));
  }

  must(world.insert(bolt, og.HitVolume, {
    shape: "sphere",
    radius: 0.22,
    team: 2,
    colliders: WALL_COLLIDER_LAYER,
    active: true,
  }));
  must(world.insert(bolt, og.Projectile, {
    damage,
    shooter: archer,
    pierce: 1,
    velocity: rigMeta.is2d
      ? { x: ux * ARCHER_BOLT_SPEED, y: u2 * ARCHER_BOLT_SPEED, z: 0 }
      : { x: ux * ARCHER_BOLT_SPEED, y: 0, z: u2 * ARCHER_BOLT_SPEED },
    lifetimeTicks: 120,
    stopOnCollider: true,
  }));
}

export function countActiveRivals(world: World): number {
  let count = 0;
  for (let i = 0; i < TOTAL_RIVALS; i++) {
    const e = world.find(`rival-${i}`);
    if (e === null) continue;
    const rival = world.get(e, Rival);
    if (rival.ok && rival.value.active > 0) count++;
  }
  return count;
}

export interface RivalStepResult {
  readonly activeCount: number;
  readonly detections: number;
  readonly navPlans: number;
  readonly telegraphs: number;
  readonly attacks: number;
  readonly boltsFired: number;
  readonly chargerStuns: number;
  readonly enemyBars: OverheadBar[];
}

/**
 * Advance all three gladiator archetypes (Skirmisher, Ranged Archer, Armored Charger):
 * handle knockback, pillar-slam og.Status stuns, ranged wall-stopping bolts, telegraphs,
 * and collect world-space OverheadBars.
 */
export function advanceRivals(
  world: World,
  hero: Entity,
  heroDodging: boolean,
  dt: number,
): RivalStepResult {
  const heroPos = position(world, hero);
  let activeCount = 0;
  let detections = 0;
  let navPlans = 0;
  let telegraphs = 0;
  let attacks = 0;
  let boltsFired = 0;
  let chargerStuns = 0;
  const enemyBars: OverheadBar[] = [];

  for (let i = 0; i < TOTAL_RIVALS; i++) {
    const e = world.find(`rival-${i}`);
    if (e === null) continue;
    const rivalRes = world.get(e, Rival);
    if (!rivalRes.ok || rivalRes.value.active === 0) continue;
    const rv = rivalRes.value;
    activeCount++;

    let p = position(world, e);
    const half = rv.archetype === ARCHETYPE_CHARGER ? 0.55 : 0.44;
    let telegraphLeft = rv.telegraphLeft;
    let attackCooldown = rv.attackCooldown;
    let chargeTicks = rv.chargeTicks;
    let chargeDirX = rv.chargeDirX;
    let chargeDirZ = rv.chargeDirZ;
    let stunTicks = rv.stunTicks;
    let knockX = rv.knockX;
    let knockZ = rv.knockZ;
    let knockTicks = rv.knockTicks;

    // 1. Apply knockback displacement cleanly inside arena bounds & around pillars.
    if (knockTicks > 0 && dt > 0) {
      const kx = knockX * dt;
      const k2 = knockZ * dt;
      if (rigMeta.is2d) {
        const next = resolve2dMove(p.x, p.y, p.x + kx, p.y + k2, half);
        must(world.set(e, og.Transform, { position: { x: next.x, y: next.y, z: 0 } }));
        p = { x: next.x, y: next.y, z: 0 };
      } else {
        const next = clampArenaGround(p.x + kx, p.z + k2, half);
        must(world.set(e, og.Transform, { position: { x: next.x, y: p.y, z: next.axis2 } }));
        p = { x: next.x, y: p.y, z: next.axis2 };
      }
      knockTicks--;
      knockX *= 0.82;
      knockZ *= 0.82;
    } else if (rigMeta.is2d && chargeTicks === 0) {
      // Prevent 2D nav/steering corners from ever clipping into pillars or walls.
      const clamped = clampArenaGround(p.x, p.y, half);
      if (Math.abs(clamped.x - p.x) > 0.001 || Math.abs(clamped.axis2 - p.y) > 0.001) {
        must(world.set(e, og.Transform, { position: { x: clamped.x, y: clamped.axis2, z: 0 } }));
        p = { x: clamped.x, y: clamped.axis2, z: 0 };
      }
    }

    const perc = world.get(e, og.Perception);
    const nav = world.get(e, og.NavAgent);
    const seesHero = perc.ok && perc.value.sees && perc.value.target === hero;
    if (seesHero || (perc.ok && perc.value.heard)) detections++;
    if (nav.ok) navPlans += nav.value.plans;

    const dx = heroPos.x - p.x;
    const d2 = rigMeta.is2d ? heroPos.y - p.y : heroPos.z - p.z;
    const dist = math.sqrt(dx * dx + d2 * d2);

    // 2. Stunned state (Armored Charger slammed into a pillar via og.Status).
    if (stunTicks > 0) {
      stunTicks--;
      if (stunTicks === 0) {
        must(world.set(e, og.Transform, { scale: { x: 1, y: 1, z: 1 } }));
        must(world.set(e, og.NavAgent, { drive: true, speed: rv.baseSpeed }));
        must(world.set(e, og.AiAgent, { active: true }));
        must(og.ai.restart(world, e));
      } else {
        const wobble = stunTicks % 10 < 5 ? 1.09 : 0.96;
        must(world.set(e, og.Transform, {
          scale: rigMeta.is2d ? { x: wobble, y: 0.86, z: 1 } : { x: wobble, y: 0.84, z: wobble },
        }));
      }
    } else if (rv.archetype === ARCHETYPE_CHARGER) {
      // 3A. Armored Charger: linear rush telegraph + pillar-slam stun!
      if (chargeTicks > 0 && dt > 0) {
        chargeTicks--;
        const step = CHARGER_RUSH_SPEED * dt;
        const nx = p.x + chargeDirX * step;
        const n2 = (rigMeta.is2d ? p.y : p.z) + chargeDirZ * step;
        const pillarHit = hitsPillar(nx, n2, 0.56);

        if (pillarHit !== null) {
          // Pillar slam! Stop rush, push back from pillar face, apply og.Status "stun".
          const safe = clampArenaGround(nx, n2, 0.58);
          const slamPos = rigMeta.is2d
            ? { x: safe.x, y: safe.axis2, z: 0 }
            : { x: safe.x, y: p.y, z: safe.axis2 };
          must(world.set(e, og.Transform, { position: slamPos, scale: { x: 1.12, y: 0.82, z: rigMeta.is2d ? 1 : 1.12 } }));
          p = slamPos;
          chargeTicks = 0;
          stunTicks = CHARGER_STUN_TICKS;
          attackCooldown = 70;
          chargerStuns++;
          must(world.set(e, og.NavAgent, { drive: false, seeking: false }));
          must(world.set(e, og.AiAgent, { active: false }));

          const stunStatus = must(world.spawn({ parent: e, bare: true }));
          must(world.insert(stunStatus, og.Status, {
            kind: "stun",
            stacking: "refresh",
            ticks: CHARGER_STUN_TICKS,
            stacks: 1,
            maxStacks: 1,
            periodTicks: 50,
          }));

          const vfxPos = rigMeta.is2d ? slamPos : { x: slamPos.x, y: 1.05, z: slamPos.z };
          spawnVfx(world, "burst-ring", vfxPos, { scale: 1.55, tint: { r: 0.34, g: 0.88, b: 1.0 } });
          spawnVfx(world, "hit-spark", vfxPos, { scale: 1.15, tint: { r: 1.0, g: 0.86, b: 0.28 } });
          playSfx(world, "shield", { pitch: 0.72, gain: 1.15 });
          og.camera.shake(world, 0.3);
          og.time.hitStop(world, 4);
          og.assert.reachable("arena charger stunned");
        } else if (Math.abs(nx) >= 8.95 || Math.abs(n2) >= 6.95) {
          // Wall stop without pillar stun.
          const clamped = clampArenaGround(nx, n2, 0.55);
          const stopPos = rigMeta.is2d
            ? { x: clamped.x, y: clamped.axis2, z: 0 }
            : { x: clamped.x, y: p.y, z: clamped.axis2 };
          must(world.set(e, og.Transform, { position: stopPos, scale: { x: 1, y: 1, z: 1 } }));
          p = stopPos;
          chargeTicks = 0;
          attackCooldown = 58;
          must(world.set(e, og.NavAgent, { drive: true, speed: rv.baseSpeed }));
          must(world.set(e, og.AiAgent, { active: true }));
          must(og.ai.restart(world, e));
          spawnVfx(world, "hit-spark", rigMeta.is2d ? stopPos : { x: stopPos.x, y: 0.9, z: stopPos.z }, { scale: 0.75 });
          playSfx(world, "land", { pitch: 0.78, gain: 0.8 });
        } else {
          const moved = rigMeta.is2d ? { x: nx, y: n2, z: 0 } : { x: nx, y: p.y, z: n2 };
          must(world.set(e, og.Transform, { position: moved }));
          p = moved;
          const hdx = heroPos.x - p.x;
          const hd2 = rigMeta.is2d ? heroPos.y - p.y : heroPos.z - p.z;
          const hitDist = math.sqrt(hdx * hdx + hd2 * hd2);
          if (hitDist <= 1.2) {
            if (!heroDodging) {
              const dealt = og.combat.damage(world, { target: hero, amount: rv.damage, source: e });
              if (dealt.ok && dealt.value) attacks++;
            }
            chargeTicks = 0;
            attackCooldown = 66;
            must(world.set(e, og.Transform, { scale: { x: 1, y: 1, z: 1 } }));
            must(world.set(e, og.NavAgent, { drive: true, speed: rv.baseSpeed }));
            must(world.set(e, og.AiAgent, { active: true }));
            must(og.ai.restart(world, e));
          } else if (chargeTicks === 0) {
            attackCooldown = 54;
            must(world.set(e, og.Transform, { scale: { x: 1, y: 1, z: 1 } }));
            must(world.set(e, og.NavAgent, { drive: true, speed: rv.baseSpeed }));
            must(world.set(e, og.AiAgent, { active: true }));
            must(og.ai.restart(world, e));
          }
        }
      } else if (telegraphLeft > 0) {
        telegraphLeft--;
        if (telegraphLeft === 0) {
          chargeTicks = CHARGER_RUSH_TICKS;
          must(world.set(e, og.Transform, {
            scale: rigMeta.is2d ? { x: 1.08, y: 1.12, z: 1 } : { x: 1.06, y: 0.94, z: 1.15 },
          }));
          playSfx(world, "dash", { pitch: 0.68, gain: 0.85 });
        } else {
          const pulse = 1.12 + (telegraphLeft % 6 < 3 ? 0.08 : 0);
          must(world.set(e, og.Transform, { scale: { x: pulse, y: pulse, z: rigMeta.is2d ? 1 : pulse } }));
        }
      } else if (attackCooldown > 0) {
        attackCooldown--;
      } else if (dist >= 1.9 && dist <= 9.8 && (seesHero || dist <= 7.0)) {
        // Lock charge direction toward player and telegraph!
        const len = dist || 1;
        chargeDirX = dx / len;
        chargeDirZ = d2 / len;
        telegraphLeft = Math.max(20, rv.telegraphTicks - 2);
        telegraphs++;
        must(world.set(e, og.NavAgent, { drive: false, seeking: false }));
        must(world.set(e, og.AiAgent, { active: false }));
        if (!rigMeta.is2d) {
          must(world.set(e, og.Transform, {
            quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(chargeDirX, chargeDirZ)),
            scale: { x: 1.18, y: 1.18, z: 1.18 },
          }));
        } else {
          must(world.set(e, og.Transform, { scale: { x: 1.18, y: 1.18, z: 1 } }));
        }
        spawnVfx(world, "burst-ring", rigMeta.is2d ? p : { x: p.x, y: 0.25, z: p.z }, {
          scale: 0.9,
          tint: { r: 1.0, g: 0.36, b: 0.16 },
        });
        playSfx(world, "accent", { pitch: 0.72, gain: 0.65 });
      } else if (dist < 1.9) {
        // Close-range bash fallback if player hugs the charger.
        telegraphLeft = rv.telegraphTicks;
        chargeDirX = dx / (dist || 1);
        chargeDirZ = d2 / (dist || 1);
        telegraphs++;
        must(world.set(e, og.NavAgent, { drive: false, seeking: false }));
        must(world.set(e, og.AiAgent, { active: false }));
      }
    } else if (rv.archetype === ARCHETYPE_ARCHER) {
      // 3B. Ranged Archer: keeps spacing, telegraphs & fires wall-stopping og.Projectile bolts!
      if (telegraphLeft > 0) {
        telegraphLeft--;
        if (telegraphLeft === 0) {
          must(world.set(e, og.Transform, { scale: { x: 1, y: 1, z: 1 } }));
          must(world.set(e, og.NavAgent, { drive: true, speed: rv.baseSpeed }));
          attackCooldown = 78;
          fireArcherBolt(world, e, p, dx, d2, rv.damage);
          boltsFired++;
          og.assert.reachable("arena archer fired");
        } else {
          const pulse = 1.1 + (telegraphLeft % 6 < 3 ? 0.06 : 0);
          must(world.set(e, og.Transform, { scale: { x: pulse, y: pulse, z: rigMeta.is2d ? 1 : pulse } }));
        }
      } else if (attackCooldown > 0) {
        attackCooldown--;
      } else if (seesHero && dist <= 12.0 && dist >= 1.5) {
        telegraphLeft = 20;
        telegraphs++;
        must(world.set(e, og.NavAgent, { drive: false, seeking: false }));
        if (!rigMeta.is2d) {
          must(world.set(e, og.Transform, {
            quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(dx, d2)),
            scale: { x: 1.14, y: 1.14, z: 1.14 },
          }));
        }
        spawnVfx(world, "hit-spark", rigMeta.is2d ? p : { x: p.x, y: 1.1, z: p.z }, {
          scale: 0.45,
          tint: { r: 1.0, g: 0.78, b: 0.24 },
        });
      }
    } else {
      // 3C. Melee Skirmisher: pursues around pillars, telegraphs melee strike, lands hit.
      if (telegraphLeft > 0) {
        telegraphLeft--;
        if (telegraphLeft === 0) {
          must(world.set(e, og.Transform, { scale: { x: 1, y: 1, z: 1 } }));
          attackCooldown = 62;
          if (!heroDodging && dist <= rv.attackRange + 0.45) {
            const dealt = og.combat.damage(world, { target: hero, amount: rv.damage, source: e });
            if (dealt.ok && dealt.value) attacks++;
          }
        } else {
          const pulse = 1.12 + (telegraphLeft % 6 < 3 ? 0.08 : 0);
          must(world.set(e, og.Transform, { scale: { x: pulse, y: pulse, z: rigMeta.is2d ? 1 : pulse } }));
        }
      } else if (attackCooldown > 0) {
        attackCooldown--;
      } else if (dist <= rv.attackRange) {
        telegraphLeft = rv.telegraphTicks;
        telegraphs++;
        must(world.set(e, og.Transform, { scale: { x: 1.18, y: 1.18, z: rigMeta.is2d ? 1 : 1.18 } }));
        playSfx(world, "accent", { pitch: 1.05, gain: 0.45 });
      }
    }

    if (
      telegraphLeft !== rv.telegraphLeft ||
      attackCooldown !== rv.attackCooldown ||
      chargeTicks !== rv.chargeTicks ||
      chargeDirX !== rv.chargeDirX ||
      chargeDirZ !== rv.chargeDirZ ||
      stunTicks !== rv.stunTicks ||
      knockX !== rv.knockX ||
      knockZ !== rv.knockZ ||
      knockTicks !== rv.knockTicks
    ) {
      must(world.set(e, Rival, {
        telegraphLeft,
        attackCooldown,
        chargeTicks,
        chargeDirX,
        chargeDirZ,
        stunTicks,
        knockX,
        knockZ,
        knockTicks,
      }));
    }

    // 4. Publish world-space OverheadBar for each active gladiator.
    const hpRes = world.get(e, og.Health);
    if (hpRes.ok && hpRes.value.value > 0) {
      const barY = p.y + (rigMeta.is2d ? (rv.archetype === ARCHETYPE_CHARGER ? 0.85 : 0.72) : (rv.archetype === ARCHETYPE_CHARGER ? 2.25 : 1.95));
      enemyBars.push({
        id: `rival-${i}`,
        entity: 0,
        at: formatWorldPoint({ x: p.x, y: barY, z: p.z }),
        value: Math.ceil(hpRes.value.value),
        max: Math.max(1, Math.ceil(hpRes.value.max)),
        side: stunTicks > 0 ? "neutral" : "enemy",
        resource: stunTicks > 0 ? stunTicks : 0,
        resourceMax: stunTicks > 0 ? CHARGER_STUN_TICKS : 0,
      });
    }
  }

  return {
    activeCount,
    detections,
    navPlans,
    telegraphs,
    attacks,
    boltsFired,
    chargerStuns,
    enemyBars,
  };
}
