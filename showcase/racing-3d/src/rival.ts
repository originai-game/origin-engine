// The rival: a coupe on its own four og.VehicleWheel wheels with an engine
// and a gearbox that shifts by itself, piloted round the racing line, its
// tail lights streaking behind it (og.Trail). Like the player's car it is a
// top-level body: a free body roams the world, and the course never moves.
import { og, type Entity, type Quaternion, type Vector3, type World } from "@origingame/engine";
import { spawnCar } from "./car.ts";
import { must } from "./must.ts";
import { pilot } from "./pilot.ts";

/** The rival's cruising speed on the straights, m/s. */
const RIVAL_CRUISE = 21;

export function spawnRival(world: World, at: Vector3, quaternion: Quaternion): Entity {
  const rival = spawnCar(world, "rival", "coupe", at, quaternion, true);
  pilot(world, rival, RIVAL_CRUISE);
  for (const side of [-1, 1]) {
    const light = must(world.spawn({ name: `rival/tail-${side < 0 ? "l" : "r"}`, parent: rival, position: { x: side * 0.7, y: 0.3, z: -2.0 } }));
    // Keep each streak within a metre of the bumper at cruising speed.
    must(world.insert(light, og.Trail, { lifetime: 1 / RIVAL_CRUISE, widthStart: 0.08, color: { r: 2.5, g: 0.15, b: 0.1 }, colorEnd: { r: 0.6, g: 0.02, b: 0.02 } }));
  }
  return rival;
}
