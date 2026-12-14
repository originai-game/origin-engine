// A pilot drives a car round the racing line (og.path): it steers for a point
// a little way ahead on the line, lifts where the line bends and works a
// manual gearbox by the revs. The rival
// always has one; the `autopilot` command gives the player's car one too.
import { Path, defineComponent, defineSystem, f32, math, og, type Entity, type World } from "@origingame/engine";
import { Held, PlayerControls } from "./car.ts";
import { Course } from "./course.ts";
import { must, named } from "./must.ts";

/** The slip angle (rad) past which a pilot catches a slide instead of following the line. */
const SLIDE = 0.1;

/** A car driven along `line`: it aims `lookahead` metres ahead, cruises on straights and slows to `corner` in bends. */
export const Pilot = defineComponent("Pilot", { line: Path(), lookahead: f32(10), cruise: f32(24), corner: f32(10) });

/** Give a car a pilot on the course's line. */
export function pilot(world: World, car: Entity, cruise: number): void {
  const course = must(world.resource(Course));
  if (course.laid === 0) throw new Error("no course to follow: start a race first");
  must(world.insert(car, Pilot, { line: course.line, cruise }));
}

export const Pilots = defineSystem(
  "Pilots",
  { queries: { pilots: { all: [Pilot, og.Vehicle, og.Transform] } }, access: { read: [Held, Pilot, og.Transform, og.Velocity], write: [og.Vehicle], resources: [Course] } },
  (q, time, world) => {
    const length = must(world.resource(Course)).length;
    const player = named(world, "car");
    const rival = world.find("rival");
    if (rival === null) return;
    const here = must(world.get(player, og.Transform)).position;
    const other = must(world.get(rival, og.Transform)).position;
    const gap = math.sqrt((here.x - other.x) ** 2 + (here.z - other.z) ** 2);
    const separation = Math.max(0, Math.min(1, (15 - gap) / 9));
    for (const a of q.archetypes()) {
      for (let i = 0; i < a.count; i++) {
        const car = a.entity(i);
        const p = must(world.get(car, Pilot));
        const t = must(world.get(car, og.Transform));
        const v = must(world.get(car, og.Vehicle));
        const at = must(og.path.nearest(world, p.line, t.position)).t;
        const aim = must(og.path.sample(world, p.line, (at + p.lookahead / length) % 1));
        const now = must(og.path.sample(world, p.line, at)).tangent;
        const later = must(og.path.sample(world, p.line, (at + 22 / length) % 1)).tangent;
        // How far the line turns over the next 22 m: 0 straight, 1 a right angle.
        const bend = Math.min(1, (1 - (now.x * later.x + now.z * later.z)) * 4);
        const target = p.cruise - (p.cruise - p.corner) * bend;
        const forward = og.transform.forward(t.quaternion);
        // Keep to the grid's side when close, returning to the line once clear.
        const lane = (car === player ? 1.4 : -1.4) * separation;
        const to = { x: aim.position.x + lane * aim.tangent.z - t.position.x, z: aim.position.z - lane * aim.tangent.x - t.position.z };
        // The angle from the car's heading to the aim, positive to its left (+x of a car facing +z).
        const angle = math.atan2(forward.z * to.x - forward.x * to.z, forward.x * to.x + forward.z * to.z);
        // Full lock only at walking pace: a fast car turns in no more than it can hold,
        // and the way it already yaws is steered against.
        const lock = Math.max(0.3, Math.min(1, 6 / Math.max(1, Math.abs(v.speed))));
        const velocity = must(world.get(car, og.Velocity));
        const yaw = velocity.angular.y;
        const held = world.has(car, Held);
        // The slip angle, from the heading to the way the car goes, positive to its left:
        // past SLIDE it slides, and the throttle is lifted and the lock let go to catch it.
        const drift = math.atan2(forward.z * velocity.linear.x - forward.x * velocity.linear.z, forward.x * velocity.linear.x + forward.z * velocity.linear.z);
        const sliding = Math.abs(v.speed) > 4 && Math.abs(drift) > SLIDE;
        const reach = sliding ? 1 : lock;
        // A manual gearbox is shifted by the revs, a gear at a time and at most every third of a second.
        const manual = v.model === "drivetrain" && !v.automatic && time.tick % 20 === 0;
        const top = v.gears.length > 0 ? v.gears.length : 6;
        const gear = !manual || held ? v.gear : v.rpm > v.maxRpm * 0.85 && v.gear < top ? v.gear + 1 : v.rpm < v.maxRpm * 0.35 && v.gear > 1 ? v.gear - 1 : Math.max(1, v.gear);
        must(world.set(car, og.Vehicle, {
          gear,
          steer: Math.max(-reach, Math.min(reach, (yaw * 0.5 - angle) / Math.max(0.1, v.maxSteer))),
          throttle: held || sliding ? 0 : v.speed < target ? 1 : 0,
          brake: held ? 1 : v.speed > target + 0.5 ? 0.8 : 0,
          handbrake: 0,
        }));
      }
    }
  },
);

export const pilotCommands = {
  /** `autopilot`: a pilot takes the player's car round the line (`autopilot:off` hands it back). */
  autopilot: (world: World, [mode = "on"]: readonly string[]) => {
    const car = named(world, "car");
    if (mode === "off") {
      must(world.remove(car, Pilot));
      must(world.insert(car, PlayerControls, {}));
    } else {
      must(world.remove(car, PlayerControls));
      pilot(world, car, 20);
    }
  },
};
