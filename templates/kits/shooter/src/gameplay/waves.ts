import { og, math, defineComponent, f32, u32, type Entity, type World } from "@origingame/engine";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import { clamp, formatWorldPoint, must, position } from "../kit-support.ts";
import { rigMeta } from "../rig/rig.ts";
import { EnemyRow } from "../schema/enemies.ts";
import { fireEnemyShot } from "./weapons.ts";

export const TOTAL_TARGETS = 9;
export const ARCHETYPE_RAIDER = 0;
export const ARCHETYPE_HEAVY = 1;

/** Indices in stage.ts instantiated from base/kit/heavy (Wave 1: 1, Wave 2: 1, Wave 3: 2). */
const HEAVY_INDICES = new Set([2, 4, 6, 8]);

export const Enemy = defineComponent("ShooterEnemy", {
  archetype: u32(),
  speed: f32(),
  active: u32(),
  fireCooldown: u32(),
  baseCooldown: u32(),
  shotSpeed: f32(),
  shotCount: u32(),
  spreadRad: f32(),
  points: u32(),
});

const LANES = [0, -5.2, 5.2] as const;

// 2D cover layout mirrored from forms/2d/content/kit/stage.ts & cover.ts (2.6 x 0.8).
export const COVERS_2D = [
  { x: -4.0, y: -1.2, hw: 1.3, hh: 0.4 },
  { x: 4.0, y: -1.2, hw: 1.3, hh: 0.4 },
  { x: -3.2, y: 2.4, hw: 1.3, hh: 0.4 },
  { x: 3.2, y: 2.4, hw: 1.3, hh: 0.4 },
] as const;

/** Resolve 2D arena wall bounds and axis-separated AABB cover collisions so entities never clip through cover. */
export function resolve2dMove(
  prevX: number,
  prevY: number,
  targetX: number,
  targetY: number,
  half: number,
): { x: number; y: number } {
  let x = clamp(targetX, -10.2, 10.2);
  let y = prevY;
  for (const box of COVERS_2D) {
    const minX = box.hw + half;
    const minY = box.hh + half;
    if (Math.abs(y - box.y) < minY && Math.abs(x - box.x) < minX) {
      x = prevX <= box.x ? box.x - minX : box.x + minX;
    }
  }
  y = clamp(targetY, -6.7, 6.7);
  for (const box of COVERS_2D) {
    const minX = box.hw + half;
    const minY = box.hh + half;
    if (Math.abs(x - box.x) < minX && Math.abs(y - box.y) < minY) {
      y = prevY <= box.y ? box.y - minY : box.y + minY;
    }
  }
  return { x, y };
}

/** Push a static point (such as a dropped supply crate in 2D) outside any 2D cover block. */
export function clear2dCoverPoint(x: number, y: number, margin = 0.55): { x: number; y: number } {
  let cx = clamp(x, -9.6, 9.6);
  let cy = clamp(y, -5.8, 5.8);
  for (const box of COVERS_2D) {
    const minX = box.hw + margin;
    const minY = box.hh + margin;
    const dx = cx - box.x;
    const dy = cy - box.y;
    if (Math.abs(dx) < minX && Math.abs(dy) < minY) {
      if (minX - Math.abs(dx) < minY - Math.abs(dy)) {
        cx = box.x + (dx >= 0 ? minX : -minX);
      } else {
        cy = box.y + (dy >= 0 ? minY : -minY);
      }
    }
  }
  return { x: clamp(cx, -9.6, 9.6), y: clamp(cy, -5.8, 5.8) };
}

export function loadEnemyTable(world: World) {
  must(og.table.load(world, "base/kit/tables/enemies", EnemyRow));
}

function getEnemySpec(world: World, isHeavy: boolean) {
  const row = must(og.table.row(world, "base/kit/tables/enemies", isHeavy ? "heavy" : "raider"));
  return must(og.table.get(world, row, EnemyRow));
}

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
        // Inflate cover obstacles by agent radius so 2D nav paths steer cleanly around corners.
        if (Math.abs(cx - box.x) <= box.hw + 0.4 && Math.abs(cy - box.y) <= box.hh + 0.4) {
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
    const isHeavy = HEAVY_INDICES.has(i);
    const spec = getEnemySpec(world, isHeavy);
    const wave = Math.floor(i / 3);
    const speed = spec.speed + wave * (isHeavy ? 0.15 : 0.35);
    must(world.insert(e, Enemy, {
      archetype: isHeavy ? ARCHETYPE_HEAVY : ARCHETYPE_RAIDER,
      speed,
      active: 0,
      fireCooldown: 0,
      baseCooldown: spec.fireCooldown,
      shotSpeed: spec.shotSpeed,
      shotCount: spec.shotCount,
      spreadRad: spec.spreadRad,
      points: spec.points,
    }));
    must(world.set(e, og.Health, { value: spec.health, max: spec.health }));
    if (nav2d !== null) {
      must(world.set(e, og.NavAgent, { nav: nav2d, speed, seeking: false }));
    } else {
      must(world.set(e, og.NavAgent, { speed, seeking: false }));
    }
    must(world.set(e, og.AiAgent, { active: false }));
  }
}

/** Activate the next wave target and return true if it is an Armored Heavy. */
export function spawnWaveTarget(world: World, index: number): boolean {
  const e = world.find(`target-${index}`);
  if (e === null) return false;
  const lane = LANES[index % LANES.length]!;
  const enemy = world.get(e, Enemy);
  const speed = enemy.ok ? enemy.value.speed : 2.2;
  const isHeavy = enemy.ok && enemy.value.archetype === ARCHETYPE_HEAVY;
  if (rigMeta.is2d) {
    must(world.set(e, og.Transform, { position: { x: lane, y: 6.0, z: 0 } }));
  } else {
    must(world.set(e, og.Transform, { position: { x: lane, y: 0, z: -6.8 } }));
  }
  must(world.set(e, og.NavAgent, { speed, seeking: false }));
  must(world.set(e, og.AiAgent, { active: true }));
  must(og.ai.restart(world, e));
  must(world.set(e, Enemy, { active: 1, fireCooldown: isHeavy ? 80 : 65 }));
  return isHeavy;
}

export function spawnSupplyDrop(
  world: World,
  at: { x: number; y: number; z: number },
  kind: "ammo" | "medkit",
  dropSeq: number,
): Entity {
  const prefabPath = kind === "medkit" ? "base/kit/supply-medkit" : "base/kit/supply-ammo";
  const prefab = must(og.load.prefab(world, prefabPath));
  let dropPos: { x: number; y: number; z: number };
  if (rigMeta.is2d) {
    const safe = clear2dCoverPoint(at.x, at.y);
    dropPos = { x: safe.x, y: safe.y, z: 0 };
  } else {
    dropPos = {
      x: clamp(at.x, -9.4, 9.4),
      y: 0.35,
      z: clamp(at.z, -7.4, 6.4),
    };
  }
  return must(world.instantiate(prefab, { name: `supply-${dropSeq}`, position: dropPos }));
}

export interface WaveAdvanceResult {
  readonly breaches: number;
  readonly blips: { id: string; kind: string; x: number; y: number; label: string; pinned: boolean }[];
  readonly enemyBars: OverheadBar[];
  readonly aimed: boolean;
  readonly detections: number;
  readonly navPlans: number;
  readonly enemyShots: number;
}

/**
 * Observe AI-driven wave raiders and heavies (og.ai + og.Perception + og.NavAgent move them around arena cover),
 * fire enemy plasma shots when they hold line-of-sight, check contact/breach damage, and collect radar blips + overhead bars.
 */
export function advanceWaveTargets(
  world: World,
  hero: Entity,
  spawned: number,
  dropCount: number,
  aimDir: { x: number; y: number; z: number },
): WaveAdvanceResult {
  const heroPos = position(world, hero);
  let breaches = 0;
  let aimed = false;
  let detections = 0;
  let navPlans = 0;
  let enemyShots = 0;
  const blips: { id: string; kind: string; x: number; y: number; label: string; pinned: boolean }[] = [];
  const enemyBars: OverheadBar[] = [];

  for (let i = 0; i < spawned; i++) {
    const e = world.find(`target-${i}`);
    if (e === null) continue;
    const enemy = world.get(e, Enemy);
    if (!enemy.ok || !enemy.value.active) continue;

    let p = position(world, e);
    const isHeavy = enemy.value.archetype === ARCHETYPE_HEAVY;

    // Enforce 2D cover clearance if steering ever pushes an enemy corner into cover.
    if (rigMeta.is2d) {
      const half = isHeavy ? 0.58 : 0.42;
      let fixedX = clamp(p.x, -10.1, 10.1);
      let fixedY = clamp(p.y, -6.9, 6.6);
      let pushed = false;
      for (const box of COVERS_2D) {
        const minX = box.hw + half;
        const minY = box.hh + half;
        const dx = fixedX - box.x;
        const dy = fixedY - box.y;
        if (Math.abs(dx) < minX && Math.abs(dy) < minY) {
          if (minX - Math.abs(dx) < minY - Math.abs(dy)) {
            fixedX = box.x + (dx >= 0 ? minX : -minX);
          } else {
            fixedY = box.y + (dy >= 0 ? minY : -minY);
          }
          pushed = true;
        }
      }
      if (pushed) {
        must(world.set(e, og.Transform, { position: { x: fixedX, y: fixedY, z: 0 } }));
        p = { x: fixedX, y: fixedY, z: 0 };
      }
    }

    const perc = world.get(e, og.Perception);
    const nav = world.get(e, og.NavAgent);
    const seesHero = perc.ok && perc.value.sees && perc.value.target === hero;
    if (seesHero || (perc.ok && perc.value.heard)) detections++;
    if (nav.ok) navPlans += nav.value.plans;

    let cooldown = enemy.value.fireCooldown;
    if (cooldown > 0) cooldown--;

    const shotOpts = {
      speed: enemy.value.shotSpeed || 10.5,
      count: enemy.value.shotCount || 1,
      spreadRad: enemy.value.spreadRad || 0,
    };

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
      if (dist < (isHeavy ? 1.25 : 1.1)) {
        og.combat.damage(world, { target: hero, amount: 1, source: e });
      } else if (seesHero && dist <= 11.5 && cooldown === 0) {
        fireEnemyShot(world, e, { x: p.x, y: p.y, z: 0 }, { x: dx / dist, y: dy / dist, z: 0 }, shotOpts);
        cooldown = enemy.value.baseCooldown || 90;
        enemyShots++;
      }
      const rx = p.x - heroPos.x;
      const ry = p.y - heroPos.y;
      if (rx * aimDir.x + ry * aimDir.y > 0 && Math.abs(rx * aimDir.y - ry * aimDir.x) < (isHeavy ? 0.95 : 0.75)) {
        aimed = true;
      }
      blips.push({
        id: `target-${i}`,
        kind: "foe",
        x: (p.x + 11) / 22,
        y: (7.5 - p.y) / 15,
        label: isHeavy ? `H${i + 1}` : `R${i + 1}`,
        pinned: true,
      });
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
      if (dist < (isHeavy ? 1.35 : 1.2)) {
        og.combat.damage(world, { target: hero, amount: 1, source: e });
      } else if (seesHero && dist <= 13.0 && cooldown === 0) {
        const muzzle = { x: p.x, y: p.y + (isHeavy ? 1.15 : 1.0), z: p.z };
        const dy = heroPos.y + 0.1 - muzzle.y;
        const len = math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
        fireEnemyShot(world, e, muzzle, { x: dx / len, y: dy / len, z: dz / len }, shotOpts);
        cooldown = enemy.value.baseCooldown || 90;
        enemyShots++;
      }
      const rx = p.x - heroPos.x;
      const rz = p.z - heroPos.z;
      if (rx * aimDir.x + rz * aimDir.z > 0 && Math.abs(rx * aimDir.z - rz * aimDir.x) < (isHeavy ? 1.1 : 0.9)) {
        aimed = true;
      }
      blips.push({
        id: `target-${i}`,
        kind: "foe",
        x: (p.x + 11) / 22,
        y: (p.z + 9) / 18,
        label: isHeavy ? `H${i + 1}` : `R${i + 1}`,
        pinned: true,
      });
    }

    const hp = world.get(e, og.Health);
    if (hp.ok && hp.value.max > 0) {
      const barPos = rigMeta.is2d
        ? { x: p.x, y: p.y + (isHeavy ? 0.84 : 0.68), z: 0 }
        : { x: p.x, y: p.y + (isHeavy ? 2.0 : 1.7), z: p.z };
      enemyBars.push({
        id: `bar-${i}`,
        entity: 0,
        at: formatWorldPoint(barPos),
        value: Math.max(0, hp.value.value),
        max: hp.value.max,
        side: "enemy",
      });
    }

    if (cooldown !== enemy.value.fireCooldown) {
      must(world.set(e, Enemy, { fireCooldown: cooldown }));
    }
  }

  // Show active supply pickups on the radar as objective blips.
  for (let s = 0; s <= dropCount; s++) {
    const supply = world.find(`supply-${s}`);
    if (supply === null) continue;
    const tr = world.get(supply, og.Transform);
    if (!tr.ok) continue;
    const sp = tr.value.position;
    blips.push({
      id: `supply-${s}`,
      kind: "objective",
      x: (sp.x + 11) / 22,
      y: rigMeta.is2d ? (7.5 - sp.y) / 15 : (sp.z + 9) / 18,
      label: "",
      pinned: false,
    });
  }

  return { breaches, blips, enemyBars, aimed, detections, navPlans, enemyShots };
}
