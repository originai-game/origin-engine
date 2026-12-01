import { og, math, defineComponent, f32, u32, type Entity, type World } from "@origingame/engine";
import { must, position } from "./kit-support.ts";
import { rigMeta } from "./rig/rig.ts";
import { WaveRow } from "./schema/waves.ts";

export const WAVE_IDS = ["wave-1", "wave-2", "wave-3"] as const;
export const TOTAL_WAVES = WAVE_IDS.length;
export const TOTAL_RIVALS = 6;

export const Rival = defineComponent("ArenaRival", {
  wave: u32(1),
  active: u32(0),
  damage: f32(1),
  attackRange: f32(1.5),
  telegraphTicks: u32(28),
  telegraphLeft: u32(0),
  attackCooldown: u32(0),
});

// Four symmetrical pillars mirrored from stage.ts for 2D nav grid and player clamping.
export const PILLARS_2D = [
  { x: -4.8, y: 3.6, hw: 0.9, hh: 0.9 },
  { x: 4.8, y: 3.6, hw: 0.9, hh: 0.9 },
  { x: -4.8, y: -3.6, hw: 0.9, hh: 0.9 },
  { x: 4.8, y: -3.6, hw: 0.9, hh: 0.9 },
] as const;

const WAVE_SPAWNS: readonly (readonly [number, number])[] = [
  [-0.95, -4.4],
  [0.95, -4.4],
  [-1.4, -5.1],
  [1.4, -5.1],
  [-1.6, -5.3],
  [1.6, -5.3],
];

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
        if (Math.abs(cx - p.x) <= p.hw && Math.abs(cy - p.y) <= p.hh) {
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

export function setupRivals(world: World) {
  const nav2d = rigMeta.is2d ? build2dArenaGrid(world) : null;
  for (let i = 0; i < TOTAL_RIVALS; i++) {
    const e = world.find(`rival-${i}`);
    if (e === null) continue;
    const waveIdx = Math.floor(i / 2);
    const spec = getWaveSpec(world, waveIdx);
    must(world.insert(e, Rival, {
      wave: spec.wave,
      active: 0,
      damage: spec.damage,
      attackRange: spec.attackRange,
      telegraphTicks: spec.telegraphTicks,
      telegraphLeft: 0,
      attackCooldown: 0,
    }));
    if (nav2d !== null) {
      must(world.set(e, og.NavAgent, { nav: nav2d, speed: spec.speed, seeking: false }));
    } else {
      must(world.set(e, og.NavAgent, { speed: spec.speed, seeking: false }));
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
  const startIdx = waveIndex * 2;
  const endIdx = Math.min(TOTAL_RIVALS, startIdx + spec.count);
  for (let i = startIdx; i < endIdx; i++) {
    const e = world.find(`rival-${i}`);
    if (e === null) continue;
    const [sx, sz] = WAVE_SPAWNS[i]!;
    if (rigMeta.is2d) {
      must(world.set(e, og.Transform, {
        position: { x: sx, y: -sz, z: 0 },
        scale: { x: 1, y: 1, z: 1 },
      }));
    } else {
      must(world.set(e, og.Transform, {
        position: { x: sx, y: 0, z: sz },
        scale: { x: 1, y: 1, z: 1 },
      }));
    }
    must(world.set(e, og.Health, { value: spec.hp, max: spec.hp, dead: false }));
    must(world.set(e, og.NavAgent, { speed: spec.speed, seeking: false }));
    must(world.set(e, og.AiAgent, { active: true }));
    must(og.ai.restart(world, e));
    must(world.set(e, Rival, {
      wave: spec.wave,
      active: 1,
      damage: spec.damage,
      attackRange: spec.attackRange,
      telegraphTicks: spec.telegraphTicks,
      telegraphLeft: 0,
      attackCooldown: 18,
    }));
  }
  return spec;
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
}

/**
 * Observe AI-driven rivals (og.AiAgent + og.Perception + og.NavAgent pursue around pillars),
 * drive melee telegraph wind-ups with scale feedback, and land strikes when wind-up completes.
 */
export function advanceRivals(world: World, hero: Entity, heroDodging: boolean): RivalStepResult {
  const heroPos = position(world, hero);
  let activeCount = 0;
  let detections = 0;
  let navPlans = 0;
  let telegraphs = 0;
  let attacks = 0;

  for (let i = 0; i < TOTAL_RIVALS; i++) {
    const e = world.find(`rival-${i}`);
    if (e === null) continue;
    const rival = world.get(e, Rival);
    if (!rival.ok || rival.value.active === 0) continue;
    activeCount++;

    const p = position(world, e);
    const perc = world.get(e, og.Perception);
    const nav = world.get(e, og.NavAgent);
    if (perc.ok && ((perc.value.sees && perc.value.target === hero) || perc.value.heard)) {
      detections++;
    }
    if (nav.ok) navPlans += nav.value.plans;

    const dx = heroPos.x - p.x;
    const d2 = rigMeta.is2d ? heroPos.y - p.y : heroPos.z - p.z;
    const dist = math.sqrt(dx * dx + d2 * d2);

    let telegraphLeft = rival.value.telegraphLeft;
    let attackCooldown = rival.value.attackCooldown;

    if (telegraphLeft > 0) {
      telegraphLeft--;
      if (telegraphLeft === 0) {
        must(world.set(e, og.Transform, { scale: { x: 1, y: 1, z: 1 } }));
        attackCooldown = 62;
        if (!heroDodging && dist <= rival.value.attackRange + 0.45) {
          og.combat.damage(world, { target: hero, amount: rival.value.damage, source: e });
          attacks++;
        }
      } else {
        const pulse = 1.12 + (telegraphLeft % 6 < 3 ? 0.08 : 0);
        must(world.set(e, og.Transform, { scale: { x: pulse, y: pulse, z: pulse } }));
      }
    } else if (attackCooldown > 0) {
      attackCooldown--;
    } else if (dist <= rival.value.attackRange) {
      telegraphLeft = rival.value.telegraphTicks;
      telegraphs++;
      must(world.set(e, og.Transform, { scale: { x: 1.18, y: 1.18, z: 1.18 } }));
    }

    if (telegraphLeft !== rival.value.telegraphLeft || attackCooldown !== rival.value.attackCooldown) {
      must(world.set(e, Rival, { telegraphLeft, attackCooldown }));
    }
  }

  return { activeCount, detections, navPlans, telegraphs, attacks };
}
