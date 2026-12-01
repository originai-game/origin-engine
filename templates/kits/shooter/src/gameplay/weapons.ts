import { og, math, type Entity, type World } from "@origingame/engine";
import { must, sound } from "../kit-support.ts";
import { rigMeta } from "../rig/rig.ts";
import { WeaponRow } from "../schema/weapons.ts";

export const WEAPON_IDS = ["pulse-rifle", "rail-carbine"] as const;
export type WeaponId = (typeof WEAPON_IDS)[number];

/** Collision layer bit for arena walls and tactical cover blocks. */
export const COVER_COLLIDER_LAYER = 1;

export function loadWeaponTable(world: World) {
  must(og.table.load(world, "base/kit/tables/weapons", WeaponRow));
}

export function getWeapon(world: World, index: number) {
  const id = WEAPON_IDS[index % WEAPON_IDS.length]!;
  const row = must(og.table.row(world, "base/kit/tables/weapons", id));
  return { id, spec: must(og.table.get(world, row, WeaponRow)) };
}

export interface FireResult {
  readonly hitEntity: Entity | null;
  readonly hitPoint: { x: number; y: number; z: number } | null;
  readonly damage: number;
}

/** Fire either a wall-stopping og.Projectile (driven by og.projectiles) or a cover-respecting hitscan ray. */
export function fireWeapon(
  world: World,
  hero: Entity,
  origin: { x: number; y: number; z: number },
  dir: { x: number; y: number; z: number },
  weaponIndex: number,
): FireResult {
  const { spec } = getWeapon(world, weaponIndex);
  sound(world);
  // Alert nearby enemies to gunfire so occluded raiders flank around cover.
  must(og.ai.noise(world, { position: origin, loudness: spec.hitscan ? 1.8 : 1.35, source: hero }));
  og.camera.kick(world, { x: -dir.x, y: rigMeta.is2d ? -dir.y : 0.15, z: -dir.z }, spec.recoil);
  og.camera.shake(world, spec.hitscan ? 0.24 : 0.12);

  if (spec.hitscan) {
    const hit = og.physics.castRay(world, {
      origin,
      direction: dir,
      maxDistance: spec.range,
      solid: true,
      filter: { mask: 3, includeSensors: true, exclude: hero },
    });
    if (hit.ok && hit.value) {
      const target = hit.value.entity;
      if (world.has(target, og.Health)) {
        og.combat.damage(world, { target, amount: spec.damage, source: hero });
        return { hitEntity: target, hitPoint: hit.value.point, damage: spec.damage };
      }
    }
    return { hitEntity: null, hitPoint: null, damage: 0 };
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
  return { hitEntity: null, hitPoint: null, damage: 0 };
}

/** Fire a cover-respecting enemy plasma bolt towards the player. */
export function fireEnemyShot(
  world: World,
  enemy: Entity,
  origin: { x: number; y: number; z: number },
  dir: { x: number; y: number; z: number },
) {
  const speed = 10.5;
  const spawnAt = {
    x: origin.x + dir.x * 0.8,
    y: origin.y + dir.y * 0.8,
    z: origin.z + dir.z * 0.8,
  };
  let shot: Entity;
  if (rigMeta.is2d) {
    shot = must(world.spawn({ position: spawnAt }));
    must(world.insert(shot, og.Sprite, { width: 0.24, height: 0.24, color: { r: 1, g: 0.34, b: 0.22 } }));
  } else {
    const yaw = math.atan2(-dir.x, -dir.z);
    shot = must(world.instantiate(must(og.load.gltf(world, "base/kit/shot-model")), {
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
    velocity: { x: dir.x * speed, y: dir.y * speed, z: dir.z * speed },
    lifetimeTicks: 110,
    stopOnCollider: true,
  }));
}
