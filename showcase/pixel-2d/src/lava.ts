// The lava pool between the ruins and the shrine: a 2D fluid (og.Fluid2D)
// settled in the dip, held by the level's tile outlines, glowing. A runner whose feet reach its particles
// (og.physics.fluidParticles) is burnt and thrown up out of it.
import { og, defineResource, defineSystem, u32, type World } from "@origingame/engine";
import { FxCue } from "./fx.ts";
import { hurtRunner, Runner } from "./runner.ts";
import { GROUND, LAYER, PLACE, must } from "./state.ts";

/** How often the lava threw a runner out. */
export const Lava = defineResource("CavernLava", { burns: u32() });

/** The pool's floor (content/tiles/level.ts: its surface row 20). */
const FLOOR = GROUND - 3;

export function startLava(world: World): void {
  const width = PLACE.lavaEnd - PLACE.lavaStart;
  // Poured into the dip, floor to ground level, wall to wall; the tilemap's colliders hold it.
  const pool = must(world.spawn({ name: "lava", position: { x: PLACE.lavaStart + width / 2, y: (FLOOR + GROUND) / 2, z: 0 } }));
  must(world.insert(pool, og.Fluid2D, {
    count: 520, size: { x: width - 0.4, y: 1.4 }, radius: 0.2, viscosity: 1.2, seed: 7,
    color: { r: 0.92, g: 0.14, b: 0.01 }, opacity: 1, blobScale: 1.8, layer: LAYER.lava,
  }));
  const glow = must(world.spawn({ name: "lava/glow", parent: pool, position: { x: 0, y: 0.5, z: 0 } }));
  must(world.insert(glow, og.Light2D, { color: { r: 1, g: 0.34, b: 0.06 }, intensity: 1.9, distance: 9, falloff: 1.3, castShadows: false }));
}

/** A runner in the lava is burnt and thrown up. */
export const LavaBurns = defineSystem(
  "LavaBurns",
  { reads: [Runner, og.Transform], writes: [Lava, FxCue, og.Damaged, og.Parried, og.PoiseBroken, og.Died], access: { read: [og.Fluid2D], write: [og.PlatformerController, og.Health, og.Hurt, og.Guard] }, state: "session", value: "playing" },
  (q, _t, world) => {
    const pool = world.find("lava");
    if (pool === null) return;
    // Refused until the fluid has taken its first step.
    const particles = og.physics.fluidParticles(world, pool);
    if (!particles.ok) return;
    const drops = particles.value;
    for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) {
      const runner = a.entity(i);
      const feet = must(world.get(runner, og.Transform)).position;
      if (feet.x < PLACE.lavaStart || feet.x > PLACE.lavaEnd) continue;
      const touching = drops.some((p) => Math.abs(p.x - feet.x) < 0.5 && p.y > feet.y - 0.3 && p.y < feet.y + 0.6);
      if (!touching) continue;
      must(world.set(runner, og.PlatformerController, { velocityOp: "set", velocityArg: { x: 0, y: 13 } }));
      if (hurtRunner(world, runner, 1, { x: feet.x, y: feet.y - 1 })) {
        must(world.resource(Lava)).burns += 1;
        og.assert.reachable("the lava burns a runner");
      }
    }
  },
);

/** The pool's particles in the dip (between its walls, above its floor) and below its floor (through the ground). */
function lavaKept(world: World): { held: number; sunk: number } {
  const pool = world.find("lava");
  const particles = pool === null ? null : og.physics.fluidParticles(world, pool);
  if (particles === null || !particles.ok) return { held: 0, sunk: 0 };
  const held = particles.value.filter((p) => p.x > PLACE.lavaStart && p.x < PLACE.lavaEnd && p.y > FLOOR - 0.1).length;
  return { held, sunk: particles.value.filter((p) => p.y <= FLOOR - 0.1).length };
}

export function lavaFacts(world: World) {
  const kept = lavaKept(world);
  return { burns: must(world.resource(Lava)).burns, lavaHeld: kept.held, lavaSunk: kept.sunk };
}
