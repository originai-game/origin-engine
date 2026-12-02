import { og, math, defineComponent, u32, type Entity, type World } from "@origingame/engine";
import { must, playSfx, spawnVfx } from "../kit-support.ts";
import { rigMeta } from "../rig/rig.ts";
import { WeaponRow } from "../schema/weapons.ts";

export const WEAPON_IDS = ["pulse-rifle", "rail-carbine"] as const;
export type WeaponId = (typeof WEAPON_IDS)[number];

/** Collision layer bit for arena walls and tactical cover blocks. */
export const COVER_COLLIDER_LAYER = 1;

/** Per-weapon ammo state stored as child entities under the player (supports any number of WeaponRow entries). */
export const WeaponSlot = defineComponent("ShooterWeaponSlot", {
  index: u32(),
  mag: u32(),
  reserve: u32(),
});

export function loadWeaponTable(world: World) {
  must(og.table.load(world, "base/kit/tables/weapons", WeaponRow));
}

export function getWeapon(world: World, index: number) {
  const id = WEAPON_IDS[index % WEAPON_IDS.length]!;
  const row = must(og.table.row(world, "base/kit/tables/weapons", id));
  return { id, spec: must(og.table.get(world, row, WeaponRow)) };
}

export function initWeaponSlots(world: World, hero: Entity) {
  for (let i = 0; i < WEAPON_IDS.length; i++) {
    const { spec } = getWeapon(world, i);
    const slot = must(world.spawn({ name: `kit-weapon-${i}`, parent: hero, bare: true }));
    must(world.insert(slot, WeaponSlot, { index: i, mag: spec.magazine, reserve: spec.reserve }));
  }
}

export function getWeaponAmmo(world: World, index: number): { mag: number; reserve: number } {
  const slot = world.find(`kit-weapon-${index % WEAPON_IDS.length}`);
  if (slot === null) {
    const { spec } = getWeapon(world, index);
    return { mag: spec.magazine, reserve: spec.reserve };
  }
  const data = must(world.get(slot, WeaponSlot));
  return { mag: data.mag, reserve: data.reserve };
}

export function setWeaponAmmo(world: World, index: number, mag: number, reserve: number) {
  const slot = world.find(`kit-weapon-${index % WEAPON_IDS.length}`);
  if (slot !== null) {
    must(world.set(slot, WeaponSlot, { mag, reserve }));
  }
}

/** Add `packs` magazines of reserve ammunition across all weapons and return total rounds added. */
export function resupplyAllWeapons(world: World, packs: number): number {
  let added = 0;
  for (let i = 0; i < WEAPON_IDS.length; i++) {
    const { spec } = getWeapon(world, i);
    const cur = getWeaponAmmo(world, i);
    const gain = Math.max(1, spec.magazine * Math.max(1, packs));
    const maxReserve = spec.reserve + spec.magazine * 2;
    const nextReserve = Math.min(maxReserve, cur.reserve + gain);
    setWeaponAmmo(world, i, cur.mag, nextReserve);
    added += Math.max(0, nextReserve - cur.reserve) || gain;
  }
  return added;
}

export interface FireResult {
  readonly hitEntity: Entity | null;
  readonly hitPoint: { x: number; y: number; z: number } | null;
  readonly hitWall: boolean;
  readonly damage: number;
}

/** Fire either a wall-stopping og.Projectile (driven by og.projectiles) or a cover-respecting hitscan rail beam. */
export function fireWeapon(
  world: World,
  hero: Entity,
  origin: { x: number; y: number; z: number },
  dir: { x: number; y: number; z: number },
  weaponIndex: number,
  shotSeq: number,
): FireResult {
  const { spec } = getWeapon(world, weaponIndex);
  const pitchJitter = 0.96 + (shotSeq % 3) * 0.04;
  playSfx(world, spec.hitscan ? "laser" : "shoot", {
    pitch: spec.hitscan ? 1.04 : pitchJitter,
    gain: spec.hitscan ? 1.05 : 0.95,
  });
  // Alert nearby enemies to gunfire so occluded raiders flank around cover.
  must(og.ai.noise(world, { position: origin, loudness: spec.hitscan ? 1.8 : 1.35, source: hero }));
  og.camera.kick(world, { x: -dir.x, y: rigMeta.is2d ? -dir.y : 0.15, z: -dir.z }, spec.recoil);
  og.camera.shake(world, spec.hitscan ? 0.24 : 0.11);

  if (spec.hitscan) {
    const hit = og.physics.castRay(world, {
      origin,
      direction: dir,
      maxDistance: spec.range,
      solid: true,
      filter: { mask: 3, includeSensors: true, exclude: hero },
    });
    const beamEnd = hit.ok && hit.value
      ? hit.value.point
      : {
          x: origin.x + dir.x * spec.range,
          y: origin.y + dir.y * spec.range,
          z: origin.z + dir.z * spec.range,
        };
    spawnVfx(world, "beam-flash", origin, {
      to: beamEnd,
      scale: 0.45,
      tint: { r: 0.34, g: 0.92, b: 1 },
    });
    if (hit.ok && hit.value) {
      const target = hit.value.entity;
      if (world.has(target, og.Health)) {
        og.combat.damage(world, { target, amount: spec.damage, source: hero });
        spawnVfx(world, "hit-spark", hit.value.point, {
          scale: 0.9,
          tint: { r: 0.4, g: 0.94, b: 1 },
        });
        return { hitEntity: target, hitPoint: hit.value.point, hitWall: false, damage: spec.damage };
      }
      spawnVfx(world, "hit-spark", hit.value.point, {
        scale: 0.55,
        tint: { r: 0.98, g: 0.84, b: 0.42 },
      });
      return { hitEntity: null, hitPoint: hit.value.point, hitWall: true, damage: 0 };
    }
    return { hitEntity: null, hitPoint: null, hitWall: false, damage: 0 };
  }

  const spawnAt = {
    x: origin.x + dir.x * 0.75,
    y: origin.y + dir.y * 0.75,
    z: origin.z + dir.z * 0.75,
  };
  let shot: Entity;
  if (rigMeta.is2d) {
    shot = must(world.spawn({ position: spawnAt }));
    must(world.insert(shot, og.Sprite, { width: 0.22, height: 0.42, color: { r: 1, g: 0.84, b: 0.24 } }));
  } else {
    const yaw = math.atan2(-dir.x, -dir.z);
    shot = must(world.instantiate(must(og.load.gltf(world, "base/kit/shot-model")), {
      position: spawnAt,
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, yaw),
    }));
  }
  // Configure HitVolume.colliders to match arena cover/wall layers so stopOnCollider genuinely stops shots on obstacles.
  must(world.insert(shot, og.HitVolume, {
    shape: "sphere",
    radius: 0.24,
    team: 1,
    colliders: COVER_COLLIDER_LAYER,
    active: true,
  }));
  must(world.insert(shot, og.Projectile, {
    damage: spec.damage,
    shooter: hero,
    pierce: 1,
    velocity: { x: dir.x * spec.speed, y: dir.y * spec.speed, z: dir.z * spec.speed },
    lifetimeTicks: 90,
    stopOnCollider: true,
  }));
  return { hitEntity: null, hitPoint: null, hitWall: false, damage: 0 };
}

export interface EnemyShotOptions {
  readonly speed: number;
  readonly count: number;
  readonly spreadRad: number;
}

/** Fire cover-respecting enemy plasma bolts (single for raiders, twin spread volley for heavies). */
export function fireEnemyShot(
  world: World,
  enemy: Entity,
  origin: { x: number; y: number; z: number },
  dir: { x: number; y: number; z: number },
  opts: EnemyShotOptions,
) {
  const count = Math.max(1, opts.count);
  playSfx(world, "shoot", { pitch: count > 1 ? 0.52 : 0.66, gain: 0.55 });
  for (let i = 0; i < count; i++) {
    const offset = count === 1 ? 0 : (i - (count - 1) / 2) * opts.spreadRad;
    const c = math.cos(offset);
    const s = math.sin(offset);
    const shotDir = rigMeta.is2d
      ? { x: dir.x * c - dir.y * s, y: dir.x * s + dir.y * c, z: 0 }
      : { x: dir.x * c - dir.z * s, y: dir.y, z: dir.x * s + dir.z * c };
    const spawnAt = {
      x: origin.x + shotDir.x * 0.85,
      y: origin.y + shotDir.y * 0.85,
      z: origin.z + shotDir.z * 0.85,
    };
    let shot: Entity;
    if (rigMeta.is2d) {
      shot = must(world.spawn({ position: spawnAt }));
      must(world.insert(shot, og.Sprite, {
        width: count > 1 ? 0.28 : 0.24,
        height: count > 1 ? 0.28 : 0.24,
        color: { r: 1, g: 0.3, b: 0.2 },
      }));
    } else {
      const yaw = math.atan2(-shotDir.x, -shotDir.z);
      shot = must(world.instantiate(must(og.load.gltf(world, "base/kit/enemy-shot-model")), {
        position: spawnAt,
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, yaw),
      }));
    }
    must(world.insert(shot, og.HitVolume, {
      shape: "sphere",
      radius: 0.22,
      team: 2,
      colliders: COVER_COLLIDER_LAYER,
      active: true,
    }));
    must(world.insert(shot, og.Projectile, {
      damage: 1,
      shooter: enemy,
      pierce: 1,
      velocity: { x: shotDir.x * opts.speed, y: shotDir.y * opts.speed, z: shotDir.z * opts.speed },
      lifetimeTicks: 110,
      stopOnCollider: true,
    }));
  }
}
