// A blow that lands on whoever stands there: the shield, a bolt, a stone,
// burning pitch, the warlord's hammer. What can be struck reads them the tick
// after (horde.ts, warlord.ts, engines.ts, walls.ts), so no striker knows its victims.
import { bool, defineEvent, defineResource, f32, u32, type Vector3, type World } from "@origingame/engine";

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
  /** Seconds it sets alight for; it lights pitch too. */
  burn: f32(0),
  /** More harm to a giant on his knees. */
  crush: f32(0),
});

export function strike(world: World, at: Vector3, desc: { side?: number; radius: number; damage: number; dir?: { x: number; z: number }; cone?: number; push?: number; lift?: number; burn?: number; crush?: number }): void {
  world.emit(Blow, { side: desc.side ?? DEFENDER, x: at.x, y: at.y, z: at.z, radius: desc.radius, dx: desc.dir?.x ?? 0, dz: desc.dir?.z ?? 0, cone: desc.cone ?? -1, damage: desc.damage, push: desc.push ?? 0, lift: desc.lift ?? 0, burn: desc.burn ?? 0, crush: desc.crush ?? 0 });
}

/** How hard a blow lands on something `reach` wide at (x, z): 0 a miss, 1 its middle. */
export function landed(b: { x: number; z: number; radius: number; dx: number; dz: number; cone: number }, x: number, z: number, reach: number): number {
  const ox = x - b.x, oz = z - b.z, d = Math.sqrt(ox * ox + oz * oz);
  if (d > b.radius + reach) return 0;
  if (b.cone > -1 && d > reach && (ox * b.dx + oz * b.dz) / d < b.cone) return 0;
  return 1 - 0.5 * Math.min(1, d / (b.radius + reach));
}

/** Where the defenders stand fast, which the horde leans on: the captain behind his shield, and the reserve's line. */
export const Stand = defineResource("Stand", {
  /** The captain's shield is set, where, and which way it faces; how many lean on it. */
  set: bool(false), x: f32(0), z: f32(0), dx: f32(0), dz: f32(1), press: u32(0),
  /** The line's middle, its facing, and what it can still bear; 0 when there is none. */
  lineX: f32(0), lineZ: f32(0), lineDx: f32(0), lineDz: f32(1), line: f32(0), until: u32(0),
  /** The tick of the bell's last stroke, whose sound runs out over the field (lib/tolls.ts). */
  tolled: u32(0),
  /** The Three Tolls are being said. */
  calling: bool(false),
});
/** Half the line's length. */
export const LINE_HALF = 4.3;
/** How far (x, z) is before the line, behind it negative; null past its ends. */
export function beforeLine(s: { lineX: number; lineZ: number; lineDx: number; lineDz: number }, x: number, z: number, past = 0.5): number | null {
  const ox = x - s.lineX, oz = z - s.lineZ;
  return Math.abs(ox * s.lineDz - oz * s.lineDx) > LINE_HALF + past ? null : ox * s.lineDx + oz * s.lineDz;
}
