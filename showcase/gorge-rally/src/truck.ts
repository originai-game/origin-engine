// The rally truck: a chassis on four sprung wheels, driven by the player, held
// back by water, and slower to grip on grass and in the wet.
import { defineResource, defineSystem, f32, og, u32, type Entity, type World } from "@origingame/engine";
import { Course, START, headingAt, pointAt } from "./course.ts";
import { Surface } from "./ground.ts";
import { must } from "./must.ts";
import { pilot } from "./pilot.ts";
import { Rally } from "./rally.ts";

const MASS = 1950, RADIUS = 0.43, BASE = 2.62, TRACK = 1.58;
/** How the painted body sits over the chassis. */
const BODY_Y = 0.36;
/** Tyre grip on each surface, dry and soaked. */
const GRIP: Record<number, [number, number]> = {
  [Surface.Grass]: [0.72, 0.5], [Surface.Rock]: [0.95, 0.75], [Surface.Gravel]: [0.78, 0.7], [Surface.Track]: [0.98, 0.72],
};
export const WHEELS = ["front-left", "front-right", "rear-left", "rear-right"] as const;

/** How the truck stands to the ground and the water, for the camera, the effects and the dash. */
export const Ride = defineResource("Ride", { surface: u32(0), depth: f32(0), slip: f32(0), stuck: f32(0), jolt: f32(0), lastFall: f32(0) });

export function startTruck(world: World): Entity {
  for (const [name, label, kind, bindings] of [
    ["throttle", "Accelerate", "axis", [{ control: "KeyW" }, { control: "ArrowUp" }, { control: "pad.rightTrigger" }]],
    ["brake", "Brake and reverse", "axis", [{ control: "KeyS" }, { control: "ArrowDown" }, { control: "pad.leftTrigger" }]],
    ["steer", "Steer", "axis", [{ negative: "KeyA", positive: "KeyD" }, { negative: "ArrowLeft", positive: "ArrowRight" }, { control: "pad.leftX" }]],
    ["handbrake", "Handbrake", "button", [{ control: "Space" }, { control: "pad.a" }]],
    ["recover", "Back to the road", "button", [{ control: "KeyR" }, { control: "pad.y" }]],
  ] as const) must(og.input.defineAction(world, { name, label, kind, bindings, actionMap: "gameplay" } as never));

  const truck = must(world.spawn({ name: "truck" }));
  must(world.insert(truck, og.RigidBody, { mass: MASS, centerOfMass: { x: 0, y: -0.38, z: 0.05 }, angularDamping: 0.6, ccd: true, canSleep: false }));
  must(world.insert(truck, og.Collider, { shape: "box", size: { x: 1.7, y: 0.85, z: 4.1 }, offset: { x: 0, y: 0.22, z: 0 }, roundRadius: 0.08, friction: 0.35, layers: 2 }));
  must(world.insert(truck, og.Vehicle, {
    wheelBase: BASE, track: TRACK, wheelRadius: RADIUS, wheelMass: 32, mountHeight: 0.02, wheelCast: "cylinder",
    suspensionRest: 0.42, suspensionTravel: 0.24, suspensionStiffness: 34, compressionDamping: 3.2, reboundDamping: 4.4, bumpStopStiffness: 260000, antiRollStiffness: 9000,
    engineForce: 1500, maxSpeed: 41, brakeForce: 2300, brakeBias: 0.58, drive: "all", differential: "lsd", differentialStrength: 6, awdBias: 0.44,
    maxSteer: 0.6, steeringFade: 0.035, ackermann: 0.8, rollInfluence: 0.35, aeroDrag: 0.75, rollingResistance: 60, abs: 0.6, tcs: 0.35, handbrakeGrip: 0.45,
  }));
  must(world.insert(truck, og.Weathered, { mudTag: Surface.Track, mudDistance: 700, base: -0.85, height: 2.1, warmth: 0, dustTime: 90, soakTime: 25, washTime: 60 }));

  must(world.instantiate(must(og.load.gltf(world, "base/models/truck")), { name: "truck/body", parent: truck, position: { x: 0, y: BODY_Y, z: 0 } }));
  const wheel = must(og.load.gltf(world, "base/models/wheel"));
  WHEELS.forEach((name, i) => {
    const hub = must(world.spawn({ name: `truck/${name}` }));
    must(world.insert(hub, og.Weathered, { mudTag: Surface.Track, mudDistance: 300, base: -RADIUS, height: RADIUS * 2, warmth: 0, dustTime: 90 }));
    // The rim's face looks outward on both sides.
    must(world.instantiate(wheel, { name: `truck/${name}/tyre`, parent: hub, quaternion: i % 2 === 0 ? { x: 0, y: 0, z: 0, w: 1 } : { x: 0, y: 1, z: 0, w: 0 } }));
  });
  placeOnRoad(world, START - 8);
  return truck;
}

/** Stand the truck on the road, still and facing along it. */
export function placeOnRoad(world: World, along: number): void {
  const p = pointAt(world, along), heading = headingAt(world, along), truck = world.find("truck")!;
  const ahead = pointAt(world, along + 2), behind = pointAt(world, along - 2);
  const pitch = -Math.atan2(ahead.y - behind.y, 4);
  const sy = Math.sin(heading / 2), cy = Math.cos(heading / 2), sp = Math.sin(pitch / 2), cp = Math.cos(pitch / 2);
  must(world.set(truck, og.Transform, { position: { x: p.x, y: p.y + 0.95, z: p.z }, quaternion: { x: cy * sp, y: sy * cp, z: -sy * sp, w: cy * cp } }));
  if (world.get(truck, og.Velocity).ok) must(world.set(truck, og.Velocity, { linear: { x: 0, y: 0, z: 0 }, angular: { x: 0, y: 0, z: 0 } }));
}

export const Driving = defineSystem(
  "Driving",
  { reads: [Course, og.Input, og.Transform, og.Velocity, og.WeatherState, og.Water, og.TerrainWater, og.Terrain], writes: [og.Vehicle, og.Transform, og.Velocity, og.RigidBody, Ride, Rally], state: "session", value: "playing" },
  (_q, time, world) => {
    const truck = world.find("truck")!, rally = must(world.resource(Rally)), ride = must(world.resource(Ride));
    const v = must(world.get(truck, og.Vehicle)), at = must(world.get(truck, og.Transform)), vel = must(world.get(truck, og.Velocity)).linear;
    const racing = rally.phase === 1;
    const auto = rally.auto && racing ? pilot(world, v.speed) : null;
    const axis = (name: "throttle" | "brake" | "steer") => auto?.[name] ?? og.input.action(world, name)?.value ?? 0;
    const gas = racing ? axis("throttle") : 0, slow = racing ? axis("brake") : 1;
    const reversing = v.speed < 1.2 && slow > 0.1 && gas < 0.1 && racing;

    const wet = must(world.resource(og.WeatherState)).wetness;
    const wheels = og.physics.vehicleWheels(world, truck);
    let slip = 0;
    if (wheels.ok) for (const w of wheels.value) slip = Math.max(slip, w.contact ? w.slip : 0);
    const info = must(og.terrain.load(world, "base/terrain/gorge"));
    const under = og.terrain.sample(world, { data: info.data, x: at.position.x, z: at.position.z });
    ride.surface = under.ok ? ([1, 2, 3, 4, 1, 3, 4][under.value.layer] ?? 1) : 0;
    const [dry, soaked] = GRIP[ride.surface] ?? [0.8, 0.6];
    const steer = v.steer + Math.max(-1, Math.min(1, axis("steer") * (racing ? 1 : 0) - v.steer)) * Math.min(1, time.dt * 7);
    must(world.set(truck, og.Vehicle, { throttle: reversing ? -slow * 0.6 : gas, brake: reversing ? 0 : slow, steer, handbrake: og.input.action(world, "handbrake")?.down || !racing ? 1 : 0, grip: dry + (soaked - dry) * wet }));

    // The river: how deep the hull stands in it, and how it drags.
    const keel = { x: at.position.x, y: at.position.y - 0.85, z: at.position.z };
    const water = og.physics.water(world, keel);
    ride.depth = water.ok && water.value ? water.value.depth : 0;
    if (ride.depth > 0) {
      const drag = Math.min(1.2, ride.depth) * 900;
      must(og.physics.applyForce(world, truck, { x: -vel.x * drag, y: 0, z: -vel.z * drag }));
    }
    ride.slip = slip;
    ride.jolt = Math.max(0, vel.y - ride.lastFall);
    ride.lastFall = vel.y;

    // On its roof or wedged: the crew puts it back, for a price.
    const up = 1 - 2 * (at.quaternion.x ** 2 + at.quaternion.z ** 2);
    ride.stuck = racing && (up < 0.25 || (gas > 0.5 && Math.abs(v.speed) < 0.6)) ? ride.stuck + time.dt : 0;
    if (racing && (og.input.isActionJustPressed(world, "recover") || ride.stuck > 3.5)) {
      ride.stuck = 0;
      rally.penalty += 5;
      placeOnRoad(world, Math.max(START, rally.along - 4));
      og.assert.reachable("the truck is put back on the road");
    }
  },
);

/** Draw each wheel where its spring and its steering hold it. */
export const WheelPoses = defineSystem("WheelPoses", { reads: [og.Vehicle], writes: [og.Transform] }, (_q, _t, world) => {
  const truck = world.find("truck");
  const wheels = truck === null ? null : og.physics.vehicleWheels(world, truck);
  if (wheels?.ok) wheels.value.forEach((w, i) => must(world.set(world.find(`truck/${WHEELS[i]!}`)!, og.Transform, { position: w.position, quaternion: w.quaternion })));
});
