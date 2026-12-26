// Fire-bolts, by the hundred: each flies its own arc from a bowman's hands to
// one spot, strikes who stands there, lights what will burn, and stays in the
// ground a while.
import { defineComponent, defineSystem, f32, og, u32, Vector3, type World } from "@origingame/engine";
import { groundHeight } from "../lib/ground.ts";
import { Timber } from "../lib/timber.ts";
import { Blow, strike } from "./blows.ts";
import { solid } from "./field.ts";
import { must } from "./must.ts";

const BOLT = { radius: 1.15, damage: 24, burn: 1.6, stuck: 100 } as const;
export const Bolt = defineComponent("Bolt", { from: Vector3(), to: Vector3(), loosed: u32(0), flight: u32(60), arc: f32(4), landed: u32(0), seed: u32(0) });

export function startBolts(world: World): void {
  const pattern = (name: string, t: Timber, material: Parameters<typeof og.render.standardMaterial>[1]) => {
    const e = must(world.spawn({ name, position: { x: 0, y: -50, z: 0 } }));
    must(world.insert(e, og.Mesh, { geometry: solid(world, t), material: must(og.render.standardMaterial(world, material)), castShadow: false }));
  };
  // It flies along +Z; its fire streams back from the head.
  pattern("bolt-pattern", new Timber().limb([0, 0, -0.7], [0, 0, 0], 0.014, 0.014, 4).limb([0, 0, 0.04], [0, 0, -1.5], 0.035, 0, 6), { color: { r: 0.02, g: 0.01, b: 0.005 }, emissive: { r: 1, g: 0.33, b: 0.05 }, emissiveIntensity: 5 });
  pattern("stuck-pattern", new Timber().limb([0, 0, -0.75], [0, 0, 0.05], 0.013, 0.013, 4), { color: { r: 0.3, g: 0.21, b: 0.13 }, roughness: 0.8 });
}

/** One bolt from `from`, on its way at `at` (a tick now or to come), to (x, z). */
export function shoot(world: World, from: Vector3, x: number, z: number, at: number, seed: number): void {
  const d = Math.sqrt((x - from.x) ** 2 + (z - from.z) ** 2);
  const e = must(world.spawn({ position: { x: from.x, y: -60, z: from.z } }));
  const m = must(world.get(world.find("bolt-pattern")!, og.Mesh));
  must(world.insert(e, og.Mesh, { geometry: m.geometry, material: m.material, castShadow: false }));
  must(world.insert(e, Bolt, { from, to: { x, y: groundHeight(x, z), z }, loosed: at, flight: Math.round(30 + d * 0.95), arc: 1.5 + d * 0.16, seed }));
}

export const Archery = defineSystem(
  "Archery",
  { reads: [og.Time], writes: [Bolt, og.Transform, og.Mesh, Blow], access: { write: [og.Vfx, og.Parent] }, after: ["Garrison", "TheTolls"], state: "session", value: "playing" },
  (q, time, world) => {
    if (time.scaledDt === 0) return;
    const tick = time.tick;
    const stuck = must(world.get(world.find("stuck-pattern")!, og.Mesh));
    const spark = must(og.load.vfx(world, "base/fx/bolt-land"));
    const later: (() => void)[] = [];
    for (const a of q.archetypes()) {
      const b = a.column(Bolt), t = a.column(og.Transform);
      for (let i = 0; i < a.count; i++) {
        const age = tick - b.loosed[i]!;
        if (age < 0) continue;
        const e = a.entity(i);
        if (b.landed[i] !== 0) { if (tick - b.landed[i]! > BOLT.stuck) later.push(() => must(world.despawn(e))); continue; }
        const u = Math.min(1, age / b.flight[i]!), arc = b.arc[i]!;
        const [fx, fy, fz] = [b.from[3 * i]!, b.from[3 * i + 1]!, b.from[3 * i + 2]!], [tx, ty, tz] = [b.to[3 * i]!, b.to[3 * i + 1]!, b.to[3 * i + 2]!];
        const dx = tx - fx, dy = ty - fy + 4 * arc * (1 - 2 * u), dz = tz - fz;
        t.position[3 * i] = fx + (tx - fx) * u; t.position[3 * i + 1] = fy + (ty - fy) * u + 4 * arc * u * (1 - u); t.position[3 * i + 2] = fz + (tz - fz) * u;
        // Along its path: turned about +Y, then pitched about its own +X.
        const yaw = Math.atan2(dx, dz) / 2, pitch = -Math.atan2(dy, Math.sqrt(dx * dx + dz * dz)) / 2;
        const sy = Math.sin(yaw), cy = Math.cos(yaw), sp = Math.sin(pitch), cp = Math.cos(pitch);
        t.quaternion[4 * i] = cy * sp; t.quaternion[4 * i + 1] = sy * cp; t.quaternion[4 * i + 2] = -sy * sp; t.quaternion[4 * i + 3] = cy * cp;
        if (u < 1) continue;
        b.landed[i] = tick;
        const seed = b.seed[i]!;
        later.push(() => {
          must(world.set(e, og.Mesh, { geometry: stuck.geometry, material: stuck.material }));
          strike(world, { x: tx, y: ty, z: tz }, { radius: BOLT.radius, damage: BOLT.damage, push: 1.5, burn: BOLT.burn });
          if (seed % 3 === 0) must(og.vfx.spawn(world, { asset: spark, position: { x: tx, y: ty, z: tz }, seed, priority: 0 }));
        });
      }
      a.release();
    }
    for (const run of later) run();
  },
);
