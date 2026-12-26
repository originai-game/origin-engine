// The `pilot` command: a hand on the wheel that knows the work, for the route
// test and recordings. It answers Helm with a throttle and a helm, as the
// player's keys do; the sea, the boat and the rules are the game's own.
import { bool, defineResource, math, og, vec3, type World } from "@origingame/engine";
import { MOUTH } from "../lib/coast.ts";
import { Mission, Survivor } from "./mission-state.ts";
import { must } from "./must.ts";

export const Pilot = defineResource("Pilot", { on: bool(false) });

const wrap = (a: number) => math.atan2(math.sin(a), math.cos(a));
const unit = (v: number) => Math.max(-1, Math.min(1, v));

/** What the pilot wants of a boat at `t` making `speed`: x the helm, y the throttle. */
export function pilotWish(world: World, t: { position: { x: number; y: number; z: number }; quaternion: { x: number; y: number; z: number; w: number } }, speed: number, turning: number): { x: number; y: number } {
  const phase = must(world.resource(Mission)).phase;
  if (phase === "over") return { x: 0, y: 0 };
  let goal: { x: number; z: number } = { x: MOUTH.x, z: t.position.z > 60 ? 40 : MOUTH.z - 30 };
  let slow = false;
  if (phase !== "home") {
    let nearest = Infinity;
    for (let i = 0; i < 3; i++) {
      const e = world.find(`survivor-${i}`)!;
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
  const off = wrap(math.atan2(x, z) - math.atan2(ahead.x, ahead.z));
  // Ease off to come alongside with no way on; with him abeam, only hold her.
  // Into the seas he keeps her slow enough to stay in the water; before them she can run.
  const want = slow ? (d < 7 ? 0 : Math.min(8, 1.6 + (d - 7) * 0.14)) : 11;
  return { x: slow && d < 7 ? 0 : unit(-off * 1.6 + turning * 0.8), y: unit((Math.abs(off) > 1.2 && slow ? Math.min(want, 3) : want) - speed) };
}
