// A blow that lands on whoever stands there: the captain's blade and skills,
// a boulder, the warlord's hammer. What can be struck reads them the tick
// after (horde.ts, warlord.ts, engines.ts, walls.ts), so no striker knows its victims.
import { defineEvent, f32, u32, type Vector3, type World } from "@origingame/engine";

/** Who deals it, a bit each: the horde's own boulders spare the horde. */
export const DEFENDER = 1;
export const ATTACKER = 2;

export const Blow = defineEvent("Blow", {
  side: u32(DEFENDER),
  x: f32(0), y: f32(0), z: f32(0),
  radius: f32(1),
  /** Where it faces, and how wide: the cosine of its half angle, -1 all round. */
  dx: f32(0), dz: f32(0), cone: f32(-1),
  damage: f32(0),
  /** How fast it throws who it strikes, along the ground and up (m/s). */
  push: f32(0), lift: f32(0),
  /** Seconds it sets alight for. */
  burn: f32(0),
});

export function strike(world: World, at: Vector3, desc: { side?: number; radius: number; damage: number; dir?: { x: number; z: number }; cone?: number; push?: number; lift?: number; burn?: number }): void {
  world.emit(Blow, { side: desc.side ?? DEFENDER, x: at.x, y: at.y, z: at.z, radius: desc.radius, dx: desc.dir?.x ?? 0, dz: desc.dir?.z ?? 0, cone: desc.cone ?? -1, damage: desc.damage, push: desc.push ?? 0, lift: desc.lift ?? 0, burn: desc.burn ?? 0 });
}

/** How hard a blow lands on something `reach` wide at (x, z): 0 a miss, 1 its middle. */
export function landed(b: { x: number; z: number; radius: number; dx: number; dz: number; cone: number }, x: number, z: number, reach: number): number {
  const ox = x - b.x, oz = z - b.z, d = Math.sqrt(ox * ox + oz * oz);
  if (d > b.radius + reach) return 0;
  if (b.cone > -1 && d > reach && (ox * b.dx + oz * b.dz) / d < b.cone) return 0;
  return 1 - 0.5 * Math.min(1, d / (b.radius + reach));
}
