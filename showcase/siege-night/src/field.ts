// What earlier assaults left before the walls: barricades, arrows, the dead,
// broken shields, scorched ground and smoke, and up the pass the horde's camp.
// Nothing here moves; the crowd's grid goes round what stands.
import { og, quat, type Entity, type Geometry, type Material, type World } from "@origingame/engine";
import { groundHeight, outside, pass } from "../lib/ground.ts";
import { BARRICADES } from "../lib/plan.ts";
import { Timber, barricade, shield, tent, volley, type Skin } from "../lib/timber.ts";
import { wood } from "./fortress.ts";
import { LAYER_WORLD, SURFACE_WOOD } from "./layers.ts";
import { must } from "./must.ts";

export function solid(world: World, t: Timber): Geometry {
  const skin: Skin = t.skin();
  return must(og.render.bufferGeometry(world, skin));
}
const chance = (k: number, salt: number) => { const v = Math.sin(k * 12.9898 + salt * 78.233) * 43758.5453; return v - Math.floor(v); };

export function startField(world: World): void {
  const oak = wood(world, { r: 0.16, g: 0.105, b: 0.065 });
  const iron = must(og.render.standardMaterial(world, { color: { r: 0.09, g: 0.09, b: 0.1 }, metalness: 0.9, roughness: 0.55 }));
  const place = (name: string, x: number, z: number, y = 0): { position: { x: number; y: number; z: number }; name: string } => ({ name, position: { x, y: groundHeight(x, z) + y, z } });
  const put = (name: string, x: number, z: number, heading: number, parts: readonly (readonly [Geometry, Material])[], tilt = 0, y = 0): Entity => {
    const e = must(world.spawn({ ...place(name, x, z, y), quaternion: tilt === 0 ? og.transform.fromHeading(heading) : quat.multiply(og.transform.fromHeading(heading), og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, tilt)) }));
    for (const [k, [geometry, material]] of parts.entries()) {
      const p = k === 0 ? e : must(world.spawn({ name: `${name}/${k}`, parent: e }));
      must(world.insert(p, og.Mesh, { geometry, material, castShadow: true, receiveShadow: true }));
    }
    return e;
  };

  const frise = solid(world, barricade());
  for (const [i, b] of BARRICADES.entries()) {
    const e = put(`barricade-${i}`, b.x, b.z, b.heading, [[frise, oak]]);
    must(world.insert(e, og.Collider, { shape: "box", size: { x: 3.4, y: 1.5, z: 0.9 }, offset: { x: 0, y: 0.75, z: 0 }, layers: LAYER_WORLD, surfaceTag: SURFACE_WOOD }));
  }

  const ash = must(og.render.standardMaterial(world, { color: { r: 0.3, g: 0.21, b: 0.13 }, roughness: 0.8 }));
  const feather = must(og.render.standardMaterial(world, { color: { r: 0.27, g: 0.25, b: 0.22 }, roughness: 0.95 }));
  const volleys = [1, 2, 3].map((seed) => { const v = volley(13, 3.4, seed * 211); return [[solid(world, v.shafts), ash], [solid(world, v.feathers), feather]] as const; });
  const open = (k: number, salt: number, lo: number, hi: number) => { for (let n = 0; n < 9; n++) { const p = pass(lo + (hi - lo) * chance(k * 9 + n, salt), (chance(k * 9 + n, salt + 1) - 0.5) * 46); if (outside(p.x, p.z) < -2 && p.z < -4) return p; } return pass((lo + hi) / 2, 0); };
  for (let i = 0; i < 15; i++) { const p = open(i, 11, 4, 56); put(`arrows-${i}`, p.x, p.z, chance(i, 5) * 0.8, volleys[i % 3]!); }

  const boss = shield();
  const board = [solid(world, boss.boards), wood(world, { r: 0.24, g: 0.05, b: 0.035 })] as const, rim = [solid(world, boss.iron), iron] as const;
  for (let i = 0; i < 16; i++) { const p = open(i, 23, 2, 52); put(`shield-${i}`, p.x, p.z, chance(i, 7) * 6.28, [board, rim], (chance(i, 8) - 0.5) * 0.5 + (i % 5 === 0 ? 1 : 0), i % 5 === 0 ? 0.25 : 0.03); }

  // The dead of the last assault, as the horde's own lie: the last frame of the same fall.
  for (let i = 0; i < 20; i++) {
    const p = open(i, 31, 3, 50), heavy = i % 6 === 0, id = heavy ? "brute" : "raider";
    const rig = must(og.load.animation(world, `base/models/${id}`));
    const fall = rig.clips.find((c) => c.name === "Death01")!;
    const e = must(world.spawn({ ...place(`dead-${i}`, p.x, p.z), quaternion: og.transform.fromHeading(chance(i, 9) * 6.28) }));
    must(world.insert(e, og.Model, { asset: must(og.load.gltf(world, `base/models/${id}`)), tint: { r: 0.55, g: 0.52, b: 0.5 } }));
    must(world.insert(e, og.CrowdAnimation, { skeleton: rig.skeleton, clip: fall.clip, loop: false, speed: 0, offset: fall.duration }));
  }

  const scorch = must(og.load.texture(world, "base/textures/char"));
  for (let i = 0; i < 22; i++) {
    const p = open(i, 41, 2, 60), size = 4 + chance(i, 6) * 7;
    const e = must(world.spawn({ ...place(`scorch-${i}`, p.x, p.z), quaternion: quat.multiply(og.transform.fromHeading(chance(i, 4) * 6.28), og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2)), scale: { x: size, y: size, z: 3 } }));
    must(world.insert(e, og.Decal, { texture: scorch, opacity: 0.9 }));
  }
  const smoke = must(og.load.vfx(world, "base/fx/battle-smoke")), fire = must(og.load.vfx(world, "base/fx/blaze"));
  for (const [i, [a, c, size]] of ([[17, 19, 1], [30, -17, 1.2], [44, 20, 1.5], [62, -20, 1.7], [66, 19, 1.4]] as const).entries()) {
    const p = pass(a, c);
    const e = must(world.spawn(place(`smoulder-${i}`, p.x, p.z)));
    must(world.insert(e, og.Vfx, { asset: smoke, scale: size, seed: i + 70, startTick: world.tick }));
    const f = must(world.spawn(place(`smoulder-${i}/fire`, p.x, p.z)));
    must(world.insert(f, og.Vfx, { asset: fire, scale: size * 0.9, seed: i + 80, startTick: world.tick }));
    must(world.insert(f, og.PointLight, { color: { r: 1, g: 0.46, b: 0.15 }, intensity: 30 * size, distance: 20, radius: 0.5 }));
  }

  const t = tent();
  const canvas = must(og.render.standardMaterial(world, { color: { r: 0.3, g: 0.25, b: 0.19 }, roughness: 0.95 }));
  const camp = [[solid(world, t.cloth), canvas], [solid(world, t.poles), oak]] as const;
  for (const [i, [a, c, turn]] of ([[88, -20, 0.5], [94, -14, 0.2], [90, 20, -0.4], [96, 13, -0.2], [101, -20, 0.9], [102, 20, -0.8], [105, -9, 0.1], [106, 8, -0.1]] as const).entries()) {
    const p = pass(a, c);
    const e = put(`tent-${i}`, p.x, p.z, 1.0122 + Math.PI + turn, camp);
    must(world.set(e, og.Transform, { scale: { x: 1.35, y: 1.35, z: 1.35 } }));
    if (i % 2 !== 0) continue;
    const lamp = must(world.spawn({ name: `tent-${i}/lamp`, parent: e, position: { x: 0, y: 1.3, z: 0 } }));
    must(world.insert(lamp, og.PointLight, { color: { r: 1, g: 0.55, b: 0.22 }, intensity: 22, distance: 9, radius: 0.3 }));
  }

  // Dead grass where feet have not worn it off.
  const { data } = must(og.terrain.load(world, "base/terrain/pass"));
  const grass = must(world.spawn({ name: "grass" }));
  must(world.insert(grass, og.GroundCover, { data, layers: 1, patchSize: 7, patchThreshold: 0.52, seed: 4 }));
  must(world.insert(grass, og.CoverBlades, { density: 260, height: 0.42, dryness: 0.9, baseColor: { r: 0.05, g: 0.05, b: 0.025 }, tipColor: { r: 0.26, g: 0.24, b: 0.11 }, tufts: 0.5, clumpSize: 0.7 }));
}

/** Whether a barricade stands within `reach` of (x, z). */
export const barricaded = (x: number, z: number, reach: number): boolean => BARRICADES.some((b) => {
  const s = Math.sin(b.heading), c = Math.cos(b.heading), dx = x - b.x, dz = z - b.z;
  return Math.abs(dx * c - dz * s) < 1.7 + reach && Math.abs(dx * s + dz * c) < 0.5 + reach;
});
