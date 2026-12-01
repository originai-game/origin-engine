import { og, math, defineComponent, f32, u32, type Entity, type World } from "@origingame/engine";
import { must, position } from "../kit-support.ts";
import { rigMeta } from "../rig/rig.ts";
import { fireEnemyShot } from "./weapons.ts";

export const TOTAL_TARGETS = 9;
export const Enemy = defineComponent("ShooterEnemy", {
  speed: f32(),
  active: u32(),
  fireCooldown: u32(),
});

const LANES = [0, -5.2, 5.2] as const;

// 2D cover layout mirrored from forms/2d/content/kit/stage.ts for deterministic grid pathfinding.
const COVERS_2D = [
  { x: -4.0, y: -1.2, hw: 1.35, hh: 0.45 },
  { x: 4.0, y: -1.2, hw: 1.35, hh: 0.45 },
  { x: -3.2, y: 2.4, hw: 1.35, hh: 0.45 },
  { x: 3.2, y: 2.4, hw: 1.35, hh: 0.45 },
] as const;

function build2dArenaGrid(world: World) {
  const width = 44;
  const height = 30;
  const cellSize = 0.5;
  const originX = -11;
  const originY = -7.5;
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
      for (const box of COVERS_2D) {
        if (Math.abs(cx - box.x) <= box.hw && Math.abs(cy - box.y) <= box.hh) {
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

export function setupWaveTargets(world: World) {
  const nav2d = rigMeta.is2d ? build2dArenaGrid(world) : null;
  for (let i = 0; i < TOTAL_TARGETS; i++) {
    const e = world.find(`target-${i}`);
    if (e === null) continue;
    const wave = Math.floor(i / 3);
    const speed = 2.0 + wave * 0.4;
    must(world.insert(e, Enemy, { speed, active: 0, fireCooldown: 0 }));
    if (nav2d !== null) {
      must(world.set(e, og.NavAgent, { nav: nav2d, speed, seeking: false }));
    } else {
      must(world.set(e, og.NavAgent, { speed, seeking: false }));
    }
    must(world.set(e, og.AiAgent, { active: false }));
  }
}

export function spawnWaveTarget(world: World, index: number) {
  const e = world.find(`target-${index}`);
  if (e === null) return;
  const lane = LANES[index % LANES.length]!;
  const enemy = world.get(e, Enemy);
  const speed = enemy.ok ? enemy.value.speed : 2.2;
  if (rigMeta.is2d) {
    must(world.set(e, og.Transform, { position: { x: lane, y: 6.0, z: 0 } }));
  } else {
    must(world.set(e, og.Transform, { position: { x: lane, y: 0, z: -6.8 } }));
  }
  must(world.set(e, og.NavAgent, { speed, seeking: false }));
  must(world.set(e, og.AiAgent, { active: true }));
  must(og.ai.restart(world, e));
  must(world.set(e, Enemy, { active: 1, fireCooldown: 65 }));
}

export interface WaveAdvanceResult {
  readonly breaches: number;
  readonly blips: { id: string; kind: string; x: number; y: number; label: string; pinned: boolean }[];
  readonly aimed: boolean;
  readonly detections: number;
  readonly navPlans: number;
  readonly enemyShots: number;
}

/**
 * Observe AI-driven wave raiders (og.ai + og.Perception + og.NavAgent move them around arena cover),
 * fire enemy plasma shots when they hold line-of-sight, check contact/breach damage, and collect radar blips.
 */
export function advanceWaveTargets(
  world: World,
  hero: Entity,
  spawned: number,
  aimDir: { x: number; y: number; z: number },
): WaveAdvanceResult {
  const heroPos = position(world, hero);
  let breaches = 0;
  let aimed = false;
  let detections = 0;
  let navPlans = 0;
  let enemyShots = 0;
  const blips: { id: string; kind: string; x: number; y: number; label: string; pinned: boolean }[] = [];

  for (let i = 0; i < spawned; i++) {
    const e = world.find(`target-${i}`);
    if (e === null) continue;
    const enemy = world.get(e, Enemy);
    if (!enemy.ok || !enemy.value.active) continue;

    const p = position(world, e);
    const perc = world.get(e, og.Perception);
    const nav = world.get(e, og.NavAgent);
    const seesHero = perc.ok && perc.value.sees && perc.value.target === hero;
    if (seesHero || (perc.ok && perc.value.heard)) detections++;
    if (nav.ok) navPlans += nav.value.plans;

    let cooldown = enemy.value.fireCooldown;
    if (cooldown > 0) cooldown--;

    if (rigMeta.is2d) {
      if (p.y < -6.3) {
        must(world.despawn(e));
        breaches++;
        og.combat.damage(world, { target: hero, amount: 1, bypassInvulnerability: true });
        continue;
      }
      const dx = heroPos.x - p.x;
      const dy = heroPos.y - p.y;
      const dist = math.sqrt(dx * dx + dy * dy);
      if (dist < 1.1) {
        og.combat.damage(world, { target: hero, amount: 1, source: e });
      } else if (seesHero && dist <= 11.0 && cooldown === 0) {
        fireEnemyShot(world, e, { x: p.x, y: p.y, z: 0 }, { x: dx / dist, y: dy / dist, z: 0 });
        cooldown = 95;
        enemyShots++;
      }
      const rx = p.x - heroPos.x;
      const ry = p.y - heroPos.y;
      if (rx * aimDir.x + ry * aimDir.y > 0 && Math.abs(rx * aimDir.y - ry * aimDir.x) < 0.75) aimed = true;
      blips.push({ id: `target-${i}`, kind: "foe", x: (p.x + 11) / 22, y: (7.5 - p.y) / 15, label: `T${i + 1}`, pinned: true });
    } else {
      if (p.z > 7.2) {
        must(world.despawn(e));
        breaches++;
        og.combat.damage(world, { target: hero, amount: 1, bypassInvulnerability: true });
        continue;
      }
      const dx = heroPos.x - p.x;
      const dz = heroPos.z - p.z;
      const dist = math.sqrt(dx * dx + dz * dz);
      if (dist < 1.2) {
        og.combat.damage(world, { target: hero, amount: 1, source: e });
      } else if (seesHero && dist <= 12.5 && cooldown === 0) {
        const muzzle = { x: p.x, y: p.y + 1.0, z: p.z };
        const dy = heroPos.y + 0.1 - muzzle.y;
        const len = math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
        fireEnemyShot(world, e, muzzle, { x: dx / len, y: dy / len, z: dz / len });
        cooldown = 95;
        enemyShots++;
      }
      const rx = p.x - heroPos.x;
      const rz = p.z - heroPos.z;
      if (rx * aimDir.x + rz * aimDir.z > 0 && Math.abs(rx * aimDir.z - rz * aimDir.x) < 0.9) aimed = true;
      blips.push({ id: `target-${i}`, kind: "foe", x: (p.x + 11) / 22, y: (p.z + 9) / 18, label: `T${i + 1}`, pinned: true });
    }

    if (cooldown !== enemy.value.fireCooldown) {
      must(world.set(e, Enemy, { fireCooldown: cooldown }));
    }
  }

  return { breaches, blips, aimed, detections, navPlans, enemyShots };
}
