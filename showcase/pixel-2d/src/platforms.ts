// What a runner stands on that moves. The raft over the lava pool is a
// kinematic body carried along a path (og.PathFollower) once the lever is
// thrown, solid only from above (og.ContactHook oneWay), so a runner jumps
// up through it and rides it. The see-saw on the field is a dynamic plank
// on a hinge (og.Joint revolute, its swing limited) that tips under a
// runner's weight; its angle (og.Joint.value) is read back each tick.
import { og, defineResource, defineSystem, f32, u32, type Entity, type World } from "@origingame/engine";
import { freeOnRestart } from "./restart.ts";
import { BIT, GROUND, LAYER, PLACE, must } from "./state.ts";

/** The raft's runs and the see-saw's widest tilt either way, in radians. */
export const Rides = defineResource("CavernRides", { raftMoving: u32(), tiltMin: f32(), tiltMax: f32() });

const SEESAW = { x: 50.5, half: 1.8, limit: 0.32 };

export function startPlatforms(world: World): void {
  const props = must(og.load.flipbook(world, "base/sprites/props"));
  const log = (parent: Entity, name: string, width: number) => {
    const look = must(world.spawn({ name: `${name}/look`, parent, position: { x: 0, y: -0.35, z: 0 } }));
    must(world.insert(look, og.Sprite, { width, height: (props.frameHeight / props.frameWidth) * width, layer: LAYER.props }));
    must(world.insert(look, og.Flipbook, { sheet: props.sheet, clip: og.anim.clip(props, "log"), playing: false }));
  };
  // The raft: back and forth across the pool, a metre over the ground's height.
  const path = must(og.path.create(world, { points: [{ x: PLACE.lavaStart + 1.5, y: GROUND + 0.3, z: 0 }, { x: PLACE.lavaEnd - 1.5, y: GROUND + 0.3, z: 0 }], kind: "linear", closed: true }));
  freeOnRestart(world, { path });
  const raft = must(world.spawn({ name: "raft", position: { x: PLACE.lavaStart + 1.5, y: GROUND + 0.3, z: 0 } }));
  must(world.insert(raft, og.RigidBody, { kind: "kinematic" }));
  must(world.insert(raft, og.Collider, { shape: "box", size: { x: 2.4, y: 0.4, z: 1 }, layers: BIT.solid }));
  must(world.insert(raft, og.ContactHook, { oneWay: { x: 0, y: 1, z: 0 } }));
  must(world.insert(raft, og.PathFollower, { path, speed: 2.2, playing: false }));
  log(raft, "raft", 2.6);
  // The see-saw: a plank on a hinge at its middle.
  const plank = must(world.spawn({ name: "seesaw", position: { x: SEESAW.x, y: GROUND + 0.75, z: 0 } }));
  must(world.insert(plank, og.RigidBody, { kind: "dynamic", mass: 25 }));
  must(world.insert(plank, og.Collider, { shape: "box", size: { x: 2 * SEESAW.half, y: 0.25, z: 1 }, layers: BIT.body, mask: BIT.runner | BIT.body | BIT.solid }));
  must(world.insert(plank, og.Joint, { kind: "revolute", otherAnchor: { x: SEESAW.x, y: GROUND + 0.75, z: 0 }, axis: { x: 0, y: 0, z: 1 }, limits: true, min: -SEESAW.limit, max: SEESAW.limit }));
  log(plank, "seesaw", 2 * SEESAW.half + 0.2);
  const post = must(world.spawn({ name: "seesaw/post", position: { x: SEESAW.x, y: GROUND, z: 0 } }));
  must(world.insert(post, og.Sprite, { width: 0.3, height: 0.75, anchor: { x: 0.5, y: 0 }, color: { r: 0.32, g: 0.22, b: 0.14 }, layer: LAYER.props }));
}

/** The lever sets the raft going and stops it; the see-saw's tilt is kept. */
export const Platforms = defineSystem(
  "Platforms",
  { reads: [og.Toggle, og.Joint], writes: [Rides, og.PathFollower], state: "session", value: "playing" },
  (_q, _t, world) => {
    const rides = must(world.resource(Rides));
    const lever = world.find("lever");
    const raft = world.find("raft");
    if (lever !== null && raft !== null) {
      const on = must(world.get(lever, og.Toggle)).on;
      if (on !== must(world.get(raft, og.PathFollower)).playing) {
        must(world.set(raft, og.PathFollower, { playing: on }));
        if (on) {
          rides.raftMoving += 1;
          og.assert.reachable("the lever sets the raft moving");
        }
      }
    }
    const seesaw = world.find("seesaw");
    if (seesaw !== null) {
      const angle = must(world.get(seesaw, og.Joint)).value;
      rides.tiltMin = Math.min(rides.tiltMin, angle);
      rides.tiltMax = Math.max(rides.tiltMax, angle);
      og.assert.always(Math.abs(angle) <= SEESAW.limit + 0.05, "the see-saw stays within its hinge's limits");
      if (Math.abs(angle) > 0.2) og.assert.reachable("a runner tips the see-saw");
    }
  },
);

export function platformFacts(world: World) {
  const r = must(world.resource(Rides));
  const raft = world.find("raft");
  return {
    raftX: raft === null ? 0 : Number(must(world.get(raft, og.Transform)).position.x.toFixed(2)),
    raftRuns: r.raftMoving,
    tilt: Number(Math.max(-r.tiltMin, r.tiltMax).toFixed(3)),
  };
}
