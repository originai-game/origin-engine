// The handoff street (content/scenes/street.ts) loaded as a game loads an
// Origin Blender handoff: og.load.scene, then world.instantiate once it is
// ready; its anchors by world.find, its route by og.path.find. A rider rolls
// down the street from the spawn anchor, up the ramp the GLB's art collides
// as, through the air and down again, while the far block streams in ahead.
//
//   og run tests/fixtures/scene-handoff --commands "wait:1.6;screenshot;wait:0.82;screenshot;wait:0.33;screenshot;wait:0.57;screenshot;wait:0.28;quit"
import { Asset, bool, defineResource, defineSystem, f32, og, u32 } from "@origingame/engine";
import type { Vector3, World } from "@origingame/engine";
import { RIDE_SPEED, RIDER } from "../lib/handoff.ts";

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/** What the playtest reads (og.game's facts): the handoff as loaded, and the ride. */
export const Handoff = defineResource("Handoff", {
  /** og.load.scene's handle for the street, pending until its blobs are read. */
  scene: Asset(),
  placed: bool(false),
  placedTick: u32(0),
  anchors: u32(0),
  routeLength: f32(0),
  /** The rider's lowest point above the ground slab's top (y 0); the ramp lifts it. */
  clearance: f32(0),
  /** Where the rider is along the street. */
  z: f32(0),
  airborneTicks: u32(0),
  maxClearance: f32(0),
  takeoffZ: f32(0),
  landedTick: u32(0),
  landedZ: f32(0),
  farBlock: bool(false),
  farBlockTick: u32(0),
});

const ANCHORS = ["anchor/spawn", "anchor/pickup"];
/** Seconds before the rider sets off. */
const START = 0.5;
/** Off the ground by more than this: in the air (the capsule's contact skin is a few millimetres). */
const AIR = 0.12;

/** The scene once it is ready: instantiate it, then find what the handoff named. */
function place(world: World, tick: number): void {
  const state = must(world.resource(Handoff));
  must(world.instantiate(state.scene, { name: "handoff" }));
  state.placed = true;
  state.placedTick = tick;
  state.anchors = ANCHORS.filter((n) => world.find(n) !== null).length;
  state.routeLength = must(og.path.length(world, must(og.path.find(world, "route/delivery"))));
  const spawn = must(world.get(world.find("anchor/spawn")!, og.Transform)).position;
  const rider = must(world.spawn({ name: "rider", position: { x: spawn.x, y: spawn.y + RIDER.height / 2 + RIDER.radius, z: spawn.z } }));
  world.insert(rider, og.RigidBody, { kind: "dynamic", lock: 8 + 16 + 32, ccd: true });
  world.insert(rider, og.Collider, { shape: "capsule", radius: RIDER.radius, height: RIDER.height, friction: 0 });
  world.insert(rider, og.Velocity, {});
  const body = must(og.render.capsuleGeometry(world, { radius: RIDER.radius, height: RIDER.height }));
  const jacket = must(og.render.standardMaterial(world, { color: { r: 0.9, g: 0.35, b: 0.1 }, roughness: 0.6 }));
  world.insert(rider, og.Mesh, { geometry: body, material: jacket, castShadow: true, receiveShadow: true });
  // The courier's board under the rider, its shadow the one a landing shows.
  const board = must(world.spawn({ name: "rider/board", parent: rider, position: { x: 0, y: -(RIDER.height / 2 + RIDER.radius) + 0.06, z: 0 } }));
  const deck = must(og.render.boxGeometry(world, { width: 0.5, height: 0.08, depth: 1.3 }));
  const dark = must(og.render.standardMaterial(world, { color: { r: 0.08, g: 0.08, b: 0.1 }, roughness: 0.5 }));
  world.insert(board, og.Mesh, { geometry: deck, material: dark, castShadow: true });
  world.insert(rider, og.StreamAnchor, { maxSpeed: RIDE_SPEED * 1.5 });
}

const Load = defineSystem("Load", { reads: [og.Transform], writes: [Handoff, og.RigidBody, og.Collider, og.Velocity, og.Mesh, og.StreamAnchor] }, (_query, time, world) => {
  const state = must(world.resource(Handoff));
  if (!state.placed && og.load.status(world, state.scene) === "ready") place(world, time.tick);
});

const Ride = defineSystem("Ride", { reads: [og.Transform], writes: [og.Velocity, Handoff] }, (_query, time, world) => {
  const state = must(world.resource(Handoff));
  const rider = world.find("rider");
  if (rider === null) return;
  const at = must(world.get(rider, og.Transform)).position;
  const velocity = must(world.get(rider, og.Velocity));
  // The capsule's lowest point over the slab: the ramp's surface lifts it while it rolls up.
  const clearance = at.y - RIDER.height / 2 - RIDER.radius;
  // Down from the capsule's centre, past the rider itself: the gap under its lowest point.
  const hit = og.physics.castRay(world, { origin: at, direction: { x: 0, y: -1, z: 0 }, maxDistance: 40, filter: { exclude: rider } });
  const gap = hit.ok && hit.value ? hit.value.distance - RIDER.height / 2 - RIDER.radius : clearance;
  state.clearance = clearance;
  state.z = at.z;
  // The drop from the spawn anchor onto the street is not a jump.
  const airborne = time.elapsed >= START && gap > AIR;
  if (airborne) {
    if (state.airborneTicks === 0) state.takeoffZ = at.z;
    state.airborneTicks += 1;
    state.maxClearance = Math.max(state.maxClearance, clearance);
  } else if (state.airborneTicks > 10 && state.landedTick === 0) {
    state.landedTick = time.tick;
    state.landedZ = at.z;
  }
  // Pedal on the ground; in the air the rider keeps the speed it left with.
  if (time.elapsed >= START && !airborne) must(world.set(rider, og.Velocity, { linear: { x: 0, y: velocity.linear.y, z: -RIDE_SPEED } }));
  if (!state.farBlock && world.find("anchor/dropoff") !== null) {
    state.farBlock = true;
    state.farBlockTick = time.tick;
  }
});

/** Side-on and low, level with the rider and keeping pace with it: the gap under it, and its shadow thrown towards the camera. */
const Watch = defineSystem("Watch", { reads: [og.Transform], writes: [og.Camera] }, (_query, _time, world) => {
  const camera = must(world.resource(og.Camera));
  const rider = world.find("rider");
  const z = rider === null ? 20 : must(world.get(rider, og.Transform)).position.z;
  const eye: Vector3 = { x: 8, y: 1.2, z: z - 1.5 };
  camera.position = eye;
  camera.quaternion = og.transform.lookAt(eye, { x: 0, y: 1.1, z });
});

export default og.game({
  systems: [Load, Ride, Watch],
  resources: [Handoff],
  facts: (world) => {
    const s = world.resource(Handoff);
    return s.ok ? { ...s.value } : {};
  },
  start(world) {
    const state = must(world.resource(Handoff));
    state.scene = must(og.load.scene(world, "base/scenes/street"));
    if (og.load.status(world, state.scene) === "ready") place(world, 0);
    const settings = must(world.resource(og.RenderSettings));
    settings.sky = true;
    settings.autoExposure = false;
  },
});
