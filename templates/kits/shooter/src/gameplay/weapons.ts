import { og, math, type Entity, type World } from "@origingame/engine";
import { must, sound } from "../kit-support.ts";
import { rigMeta } from "../rig/rig.ts";
import { WeaponRow } from "../schema/weapons.ts";

export const WEAPON_IDS = ["pulse-rifle", "rail-carbine"] as const;
export type WeaponId = (typeof WEAPON_IDS)[number];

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

/** Fire either a physical og.Projectile (driven by og.projectiles) or a cover-respecting hitscan ray. */
export function fireWeapon(
  world: World,
  hero: Entity,
  origin: { x: number; y: number; z: number },
  dir: { x: number; y: number; z: number },
  weaponIndex: number,
): FireResult {
  const { spec } = getWeapon(world, weaponIndex);
  sound(world);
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
  must(world.insert(shot, og.HitVolume, { shape: "sphere", radius: 0.24, team: 1, colliders: 1, active: true }));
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
