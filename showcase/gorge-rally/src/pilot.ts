// A driver for tests and recordings: the same throttle, brake and steering a
// player has, from the road ahead.
import { og, type World } from "@origingame/engine";
import { course, headingAt, pointAt } from "./course.ts";
import { must } from "./must.ts";
import { Rally } from "./rally.ts";

/** The sideways pull it corners at, and what it can count on to slow down with (m/s²). */
const PULL = 4.2, SLOWS = 3.4, FLAT_OUT = 25;

export interface Controls { throttle: number; brake: number; steer: number }

export function pilot(world: World, speed: number): Controls {
  const along = must(world.resource(Rally)).along, c = course(world), truck = world.find("truck")!;
  const { position: at, quaternion: q } = must(world.get(truck, og.Transform));
  const nose = Math.atan2(2 * (q.x * q.z + q.w * q.y), 1 - 2 * (q.x * q.x + q.y * q.y));
  const aim = pointAt(world, along + 6 + speed * 0.55), way = Math.atan2(aim.x - at.x, aim.z - at.z) - nose;
  // The fastest it may go here and still make every bend within reach.
  let limit = FLAT_OUT;
  for (let d = 0; d < 90; d += 6) {
    const turn = headingAt(world, along + d + 7) - headingAt(world, along + d - 7), bend = Math.abs(Math.atan2(Math.sin(turn), Math.cos(turn))) / 14;
    limit = Math.min(limit, Math.sqrt(PULL / Math.max(bend, 1e-3) + 2 * SLOWS * d));
  }
  for (let i = 0; i < c.noteAt.length; i++) if (c.noteCall[i] === 3 && Math.abs(c.noteAt[i]! + 6 - along) < 16) limit = Math.min(limit, 11);
  const spare = limit - speed;
  return { throttle: Math.max(0, Math.min(1, spare * 0.5)), brake: Math.max(0, Math.min(1, (-spare - 0.6) * 0.35)), steer: Math.max(-1, Math.min(1, -Math.atan2(Math.sin(way), Math.cos(way)) * 2.4)) };
}
