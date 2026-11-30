import { og, defineComponent, f32, type Entity, type World } from "@origingame/engine";
import { must, position } from "../kit-support.ts";
import { rigMeta } from "../rig/rig.ts";

export const TOTAL_TARGETS = 9;
export const Enemy = defineComponent("ShooterEnemy", { speed: f32(), active: f32() });

const LANES = [0, -5.2, 5.2] as const;

export function setupWaveTargets(world: World) {
  for (let i = 0; i < TOTAL_TARGETS; i++) {
    const e = world.find(`target-${i}`);
    if (e === null) continue;
    const wave = Math.floor(i / 3);
    must(world.insert(e, Enemy, { speed: 1.05 + wave * 0.35, active: 0 }));
  }
}

export function spawnWaveTarget(world: World, index: number) {
  const e = world.find(`target-${index}`);
  if (e === null) return;
  const lane = LANES[index % LANES.length]!;
  if (rigMeta.is2d) {
    must(world.set(e, og.Transform, { position: { x: lane, y: 6.2, z: 0 } }));
  } else {
    must(world.set(e, og.Transform, { position: { x: lane, y: 0.75, z: -6.8 } }));
  }
  must(world.set(e, Enemy, { active: 1 }));
}

export interface WaveAdvanceResult {
  readonly breaches: number;
  readonly blips: { id: string; kind: string; x: number; y: number; label: string; pinned: boolean }[];
  readonly aimed: boolean;
}

export function advanceWaveTargets(
  world: World,
  hero: Entity,
  spawned: number,
  aimDir: { x: number; y: number; z: number },
  dt: number,
): WaveAdvanceResult {
  const heroPos = position(world, hero);
  let breaches = 0;
  let aimed = false;
  const blips: { id: string; kind: string; x: number; y: number; label: string; pinned: boolean }[] = [];

  for (let i = 0; i < spawned; i++) {
    const e = world.find(`target-${i}`);
    if (e === null) continue;
    const enemy = world.get(e, Enemy);
    if (!enemy.ok || !enemy.value.active) continue;
    const p = position(world, e);
    if (rigMeta.is2d) {
      const ny = p.y - enemy.value.speed * dt;
      must(world.set(e, og.Transform, { position: { x: p.x, y: ny, z: 0 } }));
      if (ny < -6.2) {
        must(world.despawn(e));
        breaches++;
        og.combat.damage(world, { target: hero, amount: 1, bypassInvulnerability: true });
        continue;
      }
      const dx = p.x - heroPos.x, dy = ny - heroPos.y;
      if (dx * aimDir.x + dy * aimDir.y > 0 && Math.abs(dx * aimDir.y - dy * aimDir.x) < 0.75) aimed = true;
      blips.push({ id: `target-${i}`, kind: "foe", x: (p.x + 11) / 22, y: (7.5 - ny) / 15, label: `T${i + 1}`, pinned: true });
    } else {
      const nz = p.z + enemy.value.speed * dt;
      must(world.set(e, og.Transform, { position: { x: p.x, y: p.y, z: nz } }));
      if (nz > 7.2) {
        must(world.despawn(e));
        breaches++;
        og.combat.damage(world, { target: hero, amount: 1, bypassInvulnerability: true });
        continue;
      }
      const dx = p.x - heroPos.x, dz = nz - heroPos.z;
      if (dx * aimDir.x + dz * aimDir.z > 0 && Math.abs(dx * aimDir.z - dz * aimDir.x) < 0.9) aimed = true;
      blips.push({ id: `target-${i}`, kind: "foe", x: (p.x + 11) / 22, y: (nz + 9) / 18, label: `T${i + 1}`, pinned: true });
    }
  }
  return { breaches, blips, aimed };
}
