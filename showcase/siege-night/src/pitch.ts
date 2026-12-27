// Pitch: the captain throws a pot of it, it breaks into a pool, and whoever
// wades in it is slowed. Anything that burns lights it (a bolt, a stone, his own
// torch), and then it burns whoever is in it.
import { defineComponent, defineResource, defineSystem, f32, og, u32, Vector3, type World } from "@origingame/engine";
import { groundHeight } from "../lib/ground.ts";
import { THROW } from "../lib/moves.ts";
import { Blow, strike } from "./blows.ts";
import { must } from "./must.ts";

export const POOL = { radius: 3.2, ticks: 26 * 60, burns: 420, damage: 9, every: 20 } as const;

export const Pot = defineComponent("Pot", { from: Vector3(), to: Vector3(), loosed: u32(0) });
export const Pool = defineComponent("Pool", { x: f32(0), z: f32(0), until: u32(0), lit: u32(0) });
export const Pitch = defineResource("Pitch", { thrown: u32(0), lit: u32(0) });

export function startPitch(world: World): void {
  const e = must(world.spawn({ name: "pot-pattern", position: { x: 0, y: -50, z: 0 } }));
  const profile = [[0, -0.2], [0.09, -0.2], [0.17, -0.09], [0.185, 0.02], [0.14, 0.13], [0.075, 0.18], [0.095, 0.23], [0.07, 0.23], [0.05, 0.17], [0, 0.15]].map(([x, y]) => ({ x: x!, y: y! }));
  must(world.insert(e, og.Mesh, { geometry: must(og.render.latheGeometry(world, { points: profile, segments: 18 })), material: must(og.render.standardMaterial(world, { color: { r: 0.33, g: 0.17, b: 0.09 }, roughness: 0.85 })), castShadow: true }));
}

/** A pot leaves his hand for (x, z). */
export function hurl(world: World, from: Vector3, x: number, z: number): void {
  const pitch = must(world.resource(Pitch));
  const { geometry, material } = must(world.get(world.find("pot-pattern")!, og.Mesh));
  const e = must(world.spawn({ name: `pot-${pitch.thrown}`, position: from }));
  must(world.insert(e, og.Mesh, { geometry, material, castShadow: true }));
  must(world.insert(e, Pot, { from, to: { x, y: groundHeight(x, z), z }, loosed: world.tick }));
  pitch.thrown += 1;
}

export const Pitchwork = defineSystem(
  "Pitchwork",
  { reads: [og.Time], writes: [Pitch, Blow], access: { write: [Pot, Pool, og.Transform, og.Mesh, og.Vfx, og.Parent] }, after: ["Captain"], state: "session", value: "playing" },
  (_q, time, world) => {
    if (time.scaledDt === 0) return;
    const tick = time.tick, pitch = must(world.resource(Pitch));
    for (const e of must(og.play.entitiesWith(world, "Pot"))) {
      const p = must(world.get(e, Pot));
      const u = (tick - p.loosed) / THROW.flight;
      if (u < 1) {
        must(world.set(e, og.Transform, {
          position: { x: p.from.x + (p.to.x - p.from.x) * u, y: p.from.y + (p.to.y - p.from.y) * u + 9 * u * (1 - u), z: p.from.z + (p.to.z - p.from.z) * u },
          quaternion: og.transform.fromAxisAngle({ x: 0.8, y: 0.6, z: 0 }, u * 9),
        }));
        continue;
      }
      const at = { ...p.to };
      must(world.despawn(e));
      must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/pot-break")), position: at, seed: tick, priority: 3 }));
      const pool = must(world.spawn({ position: at }));
      must(world.insert(pool, og.Vfx, { asset: must(og.load.vfx(world, "base/fx/pitch")), seed: tick, startTick: tick, priority: 3 }));
      must(world.insert(pool, Pool, { x: at.x, z: at.z, until: tick + POOL.ticks }));
      og.assert.reachable("pitch is thrown");
    }

    const fires = [...world.events(Blow)].filter((b) => b.burn > 0);
    const pools = must(og.play.entitiesWith(world, "Pool"));
    const burning = pools.map((e) => must(world.get(e, Pool))).filter((p) => p.lit > 0).map((p) => ({ x: p.x, z: p.z }));
    for (const e of pools) {
      const p = { ...must(world.get(e, Pool)) };
      if (p.lit === 0) {
        const near = (f: { x: number; z: number }, reach: number) => (f.x - p.x) ** 2 + (f.z - p.z) ** 2 < reach * reach;
        if (fires.some((b) => near(b, POOL.radius + Math.min(b.radius, 3))) || burning.some((o) => near(o, 2 * POOL.radius - 0.6))) {
          Object.assign(p, { lit: tick, until: tick + POOL.burns });
          pitch.lit += 1;
          must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/pyre")), position: { x: p.x, y: groundHeight(p.x, p.z), z: p.z }, seed: tick, priority: 3, significanceRadius: 5 }));
          og.assert.reachable("pitch burns");
          must(world.set(e, Pool, p));
        }
      } else if ((tick - p.lit) % POOL.every === 0) strike(world, { x: p.x, y: 0, z: p.z }, { radius: POOL.radius, damage: POOL.damage, burn: 2.5 });
      if (tick >= p.until) must(world.despawn(e));
    }
  },
);

/** The pools that lie on the ground now. */
export function pools(world: World): { x: number; z: number }[] {
  return must(og.play.entitiesWith(world, "Pool")).map((e) => must(world.get(e, Pool))).map((p) => ({ x: p.x, z: p.z }));
}
export function pitchFacts(world: World) { const p = must(world.resource(Pitch)); return { potsThrown: p.thrown, poolsLit: p.lit }; }
