// `play:night[:<phase or how many are aboard>]`: a hand on the wheel that knows the work, for the route
// test and recordings. It holds the game's own `drive` as a player does.
import { math, og, vec3, type PlayAnswer, type World } from "@origingame/engine";
import { MOUTH } from "../lib/coast.ts";
import { BOAT } from "./boat.ts";
import { Mission, Survivor } from "./mission-state.ts";
import { must } from "./must.ts";
import { PEOPLE, survivorName } from "./people.ts";
import { WRECK } from "./wreck.ts";

const wrap = (a: number) => math.atan2(math.sin(a), math.cos(a));
const unit = (v: number) => Math.max(-1, Math.min(1, v));

/** Out, alongside each man and home, until the night is over or it comes to `until`. */
export function night(world: World, _ticks: number, [until]: readonly string[]): PlayAnswer {
  const { phase, aboard } = must(world.resource(Mission));
  if (phase === "over" || phase === until || String(aboard) === until) return { done: true };
  const boat = world.find(BOAT)!;
  const t = must(world.get(boat, og.Transform));
  const v = must(world.get(boat, og.Velocity));
  let goal: { x: number; z: number } = { x: MOUTH.x, z: t.position.z > 60 ? 40 : MOUTH.z - 30 };
  let slow = false;
  if (phase !== "home") {
    let nearest = Infinity;
    for (let i = 0; i < PEOPLE.adrift.length; i++) {
      const e = world.find(survivorName(i))!;
      if (must(world.get(e, Survivor)).state > 0) continue;
      const p = must(world.get(e, og.Transform)).position;
      const d = Math.hypot(p.x - t.position.x, p.z - t.position.z);
      if (d < nearest) {
        nearest = d;
        goal = { x: p.x, z: p.z };
        slow = true;
      }
    }
  }
  const x = goal.x - t.position.x, z = goal.z - t.position.z, d = Math.hypot(x, z);
  const ahead = vec3.applyQuaternion({ x: 0, y: 0, z: 1 }, t.quaternion);
  const speed = vec3.dot(v.linear, ahead);
  const off = wrap(math.atan2(x, z) - math.atan2(ahead.x, ahead.z));
  // Under the wreck's side he backs off, stern swinging for home, before he turns.
  const wreck = vec3.sub(must(world.get(world.find(WRECK)!, og.Transform)).position, t.position);
  if (phase === "home" && Math.hypot(wreck.x, wreck.z) < 38 && vec3.dot(wreck, ahead) > 0) return { actions: { drive: { x: unit(off * 1.6), y: -1 } } };
  // Into the seas he keeps her slow enough to stay in the water; before them she can run.
  // Ease off to come alongside with no way on; with him abeam, only hold her.
  const want = slow ? (d < 7 ? 0 : Math.min(8, 1.6 + (d - 7) * 0.14)) : 11;
  return { actions: { drive: {
    x: slow && d < 7 ? 0 : unit(-off * 1.6 + v.angular.y * 0.8),
    y: unit((Math.abs(off) > 1.2 && slow ? Math.min(want, 3) : want) - speed),
  } } };
}
