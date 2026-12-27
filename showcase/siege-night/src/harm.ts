// What the horde and the Bellbreaker do to the captain: a blow that comes on
// his shield, set or driven before him, is taken by the shield, and any other by him.
import { og, type Entity, type World } from "@origingame/engine";
import { SHIELD } from "../lib/moves.ts";
import { Act, Captain_ } from "./captain.ts";
import { must } from "./must.ts";

/** From (x, z), `amount` on him, or `shield` on the shield if it stands in the way. Whether he was hurt. */
export function harmCaptain(world: World, from: { x: number; z: number; source?: Entity }, amount: number, shield: number): boolean {
  const k = world.find("captain")!;
  const p = must(world.get(k, og.Transform)).position, c = must(world.get(k, Captain_));
  const dx = from.x - p.x, dz = from.z - p.z, d = Math.sqrt(dx * dx + dz * dz) || 1;
  const behind = c.act === Act.Set || c.act === Act.Shove || c.act === Act.Heave || c.act === Act.Dash;
  if (behind && (dx * Math.sin(c.facing) + dz * Math.cos(c.facing)) / d > -0.1) {
    must(world.set(k, Captain_, { shield: Math.max(0, c.shield - shield) }));
    must(og.camera.shake(world, Math.min(0.4, shield / SHIELD.full)));
    return false;
  }
  must(og.combat.damage(world, { target: k, amount, ...(from.source !== undefined ? { source: from.source } : {}), point: { x: p.x, y: p.y + 1, z: p.z }, normal: { x: -dx / d, y: 0, z: -dz / d } }));
  return true;
}
