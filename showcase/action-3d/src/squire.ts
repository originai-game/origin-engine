// The squire who keeps the Ash Gate: the knight's model without a blade,
// moved only by og.motion (no character controller, no collider). From the
// start he walks his round in front of the gate, turns to hail its path,
// walks back to his post and cheers.
import { og, type World } from "@origingame/engine";
import { must } from "./must.ts";

const POST = { x: 3, y: 0, z: -6.6 };
const ROUND = { x: 3, y: 0, z: -4.2 };
const PACE = 1.2;
const SOUTH = 0;
const WEST = -Math.PI / 2;

export function startSquire(world: World): void {
  const anim = must(og.load.animation(world, "base/models/knight"));
  const s = must(world.instantiate(must(og.load.gltf(world, "base/models/knight")), { name: "squire", position: POST, quaternion: og.transform.fromHeading(SOUTH) }));
  must(world.insert(s, og.Skeleton, { asset: anim.skeleton, rootMotion: "off" }));
  must(world.insert(s, og.MotionAgent, { drive: true }));
  must(og.motion.walkTo(world, s, { position: ROUND, speed: PACE }));
  must(og.motion.face(world, s, { heading: WEST }));
  must(og.motion.pose(world, s, { pose: "wave", duration: 2 }));
  must(og.motion.walkTo(world, s, { position: POST, speed: PACE }));
  must(og.motion.face(world, s, { heading: SOUTH }));
  must(og.motion.pose(world, s, { pose: "cheer", duration: 2 }));
}

/** The squire's current goal and how many of his six he has finished (og.motion.status). */
export function squireFacts(world: World) {
  const s = world.find("squire");
  if (s === null) return {};
  const status = must(og.motion.status(world, s));
  return { squireGoal: status.goal, squireGoalsDone: status.completed };
}
