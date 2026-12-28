// The rally car: a chassis on four sprung wheels behind a six-speed gearbox,
// driven by the player, and slower to grip on grass and in the wet.
import { defineResource, defineSystem, f32, og, quat, u32, type Entity, type World } from "@origingame/engine";
import { Course, START, headingAt, pointAt } from "./course.ts";
import { Surface } from "./ground.ts";
import { must } from "./must.ts";
import { Rally } from "./rally.ts";

const MASS = 1390, RADIUS = 0.325, BASE = 2.4876, TRACK = 1.69;
/** The body's lowest point, the wheels' and the hubs, from the chassis' middle. */
const BODY_Y = -0.414, FOOT_Y = -0.74, STEERING = { x: 0.342, y: BODY_Y + 0.757, z: 0.205 }, RAKE = 0.32;
/** Tyre grip on each surface, dry and soaked. */
const GRIP: Record<number, [number, number]> = {
  [Surface.Grass]: [0.72, 0.5], [Surface.Rock]: [0.95, 0.75], [Surface.Gravel]: [0.78, 0.7], [Surface.Track]: [0.98, 0.72], [Surface.Mud]: [0.6, 0.5], [Surface.Snow]: [0.5, 0.46], [Surface.Slush]: [0.74, 0.64],
};
export const WHEELS = ["front-left", "front-right", "rear-left", "rear-right"] as const;

/** How the car stands to the ground and the water, for the camera, the effects and the dash. */
export const Ride = defineResource("Ride", { surface: u32(0), depth: f32(0), damp: f32(0), slip: f32(0), stuck: f32(0), jolt: f32(0), lastFall: f32(0) });

export function startCar(world: World): Entity {
  for (const [name, label, kind, bindings] of [
    ["throttle", "Accelerate", "axis", [{ control: "KeyW" }, { control: "ArrowUp" }, { control: "pad.rightTrigger" }]],
    ["brake", "Brake and reverse", "axis", [{ control: "KeyS" }, { control: "ArrowDown" }, { control: "pad.leftTrigger" }]],
    ["steer", "Steer", "axis", [{ negative: "KeyA", positive: "KeyD" }, { negative: "ArrowLeft", positive: "ArrowRight" }, { control: "pad.leftX" }]],
    ["handbrake", "Handbrake", "button", [{ control: "Space" }, { control: "pad.a" }]],
    ["recover", "Back to the road", "button", [{ control: "KeyR" }, { control: "pad.y" }]],
    ["view", "Change view", "button", [{ control: "KeyC" }, { control: "pad.back" }]],
  ] as const) must(og.input.defineAction(world, { name, label, kind, bindings, actionMap: "gameplay" } as never));

  const car = must(world.spawn({ name: "car" }));
  must(world.insert(car, og.RigidBody, { mass: MASS, centerOfMass: { x: 0, y: -0.16, z: 0.08 }, angularDamping: 0.35, ccd: true, canSleep: false }));
  must(world.insert(car, og.Collider, { shape: "box", size: { x: 1.76, y: 0.51, z: 3.5 }, offset: { x: 0, y: 0.085, z: 0.05 }, roundRadius: 0.1, friction: 0.35, layers: 2 }));
  must(world.insert(car, og.Vehicle, {
    wheelBase: BASE, track: TRACK, wheelRadius: RADIUS, wheelMass: 19, mountHeight: -0.16, wheelCast: "cylinder",
    suspensionRest: 0.42, suspensionTravel: 0.25, suspensionStiffness: 28, compressionDamping: 1.7, reboundDamping: 3.3, bumpStopStiffness: 120000, antiRollStiffness: 4200,
    model: "drivetrain", engineInertia: 0.16, clutchStrength: 900, engineBraking: 0.09, gears: [3.1, 2.25, 1.72, 1.36, 1.12, 0.95], finalDrive: 4.7, reverseRatio: 3.2,
    torqueCurve: [150, 260, 390, 450, 450, 430, 395, 330], idleRpm: 1800, maxRpm: 7600, shiftUpRpm: 7000, shiftDownRpm: 3900, clutchTime: 0.08,
    brakeForce: 2100, brakeBias: 0.56, drive: "all", differential: "lsd", differentialStrength: 7, awdBias: 0.46,
    maxSteer: 0.62, steeringFade: 0.028, ackermann: 0.6, rollInfluence: 0.42, aeroDrag: 0.62, aeroDownforce: 0.9, rollingResistance: 55, abs: 0.35, tcs: 0.2, handbrakeGrip: 0.4,
  }));
  must(world.insert(car, og.Weathered, { mudTag: Surface.Mud, mudDistance: 60, base: FOOT_Y, height: 1.55, warmth: 0, dryTime: 45, shakeTime: 90, soakTime: 25, washTime: 60 }));

  for (const part of ["body", "cabin", "driver"]) must(world.instantiate(must(og.load.gltf(world, `base/models/car-${part}`)), { name: `car/${part}`, parent: car, position: { x: 0, y: BODY_Y, z: 0 } }));
  must(world.instantiate(must(og.load.gltf(world, "base/models/car-steering")), { name: "car/steering", parent: car, position: STEERING }));
  const wheel = must(og.load.gltf(world, "base/models/wheel")), knuckle = must(og.load.gltf(world, "base/models/knuckle"));
  WHEELS.forEach((name, i) => {
    // The rim's face looks outward on both sides. The knuckle behind it steers but does not spin.
    const outward = i % 2 === 0 ? { x: 0, y: 0, z: 0, w: 1 } : { x: 0, y: 1, z: 0, w: 0 };
    for (const [part, model] of [["", wheel], ["/knuckle", knuckle]] as const) {
      const hub = must(world.spawn({ name: `car/${name}${part}` }));
      must(world.insert(hub, og.Weathered, { base: -RADIUS, height: RADIUS * 2, warmth: 0 }));
      must(world.instantiate(model, { name: `car/${name}${part}/model`, parent: hub, quaternion: outward }));
    }
  });
  placeOnRoad(world, START - 8);
  return car;
}

/** Stand the car on the road, still and facing along it. */
export function placeOnRoad(world: World, along: number): void {
  const p = pointAt(world, along), heading = headingAt(world, along), car = world.find("car")!;
  const ahead = pointAt(world, along + 2), behind = pointAt(world, along - 2);
  const pitch = -Math.atan2(ahead.y - behind.y, 4);
  const sy = Math.sin(heading / 2), cy = Math.cos(heading / 2), sp = Math.sin(pitch / 2), cp = Math.cos(pitch / 2);
  must(world.set(car, og.Transform, { position: { x: p.x, y: p.y + 0.95, z: p.z }, quaternion: { x: cy * sp, y: sy * cp, z: -sy * sp, w: cy * cp } }));
  if (world.get(car, og.Velocity).ok) must(world.set(car, og.Velocity, { linear: { x: 0, y: 0, z: 0 }, angular: { x: 0, y: 0, z: 0 } }));
}

export const Driving = defineSystem(
  "Driving",
  { reads: [Course, og.Input, og.Transform, og.Velocity, og.WeatherState, og.Water, og.Lake, og.River, og.Terrain], writes: [og.Vehicle, og.Weathered, og.Transform, og.Velocity, og.RigidBody, Ride, Rally], state: "session", value: "playing" },
  (_q, time, world) => {
    const car = world.find("car")!, rally = must(world.resource(Rally)), ride = must(world.resource(Ride));
    const v = must(world.get(car, og.Vehicle)), at = must(world.get(car, og.Transform)), vel = must(world.get(car, og.Velocity)).linear;
    const racing = rally.phase === 1;
    const axis = (name: "throttle" | "brake" | "steer") => og.input.action(world, name)?.value ?? 0;
    const gas = racing ? axis("throttle") : 0, slow = racing ? axis("brake") : 1;
    const reversing = v.speed < 1.2 && slow > 0.1 && gas < 0.1 && racing;

    const wet = must(world.resource(og.WeatherState)).wetness;
    const wheels = og.physics.vehicleWheels(world, car);
    let slip = 0;
    if (wheels.ok) for (const w of wheels.value) slip = Math.max(slip, w.contact ? w.slip : 0);
    const info = must(og.terrain.load(world, "base/terrain/valley"));
    const under = og.terrain.sample(world, { data: info.data, x: at.position.x, z: at.position.z });
    ride.surface = under.ok ? ([1, 2, 3, 4, 1, 3, 4, 5, 4, 6, 6, 7, 7, 6, 4, 4][under.value.layer] ?? 1) : 0;
    const [dry, soaked] = GRIP[ride.surface] ?? [0.8, 0.6];
    const steer = v.steer + Math.max(-1, Math.min(1, axis("steer") * (racing ? 1 : 0) - v.steer)) * Math.min(1, time.dt * 7);
    // Left alone on a hill it holds; on loose ground the throttle eases before the wheels spin their grip away.
    const held = racing && Math.abs(v.speed) < 0.8 && gas < 0.05 && slow < 0.05 ? 1 : 0, tcs = dry < 0.76 ? 0.75 : 0.2;
    must(world.set(car, og.Vehicle, { throttle: reversing ? -slow * 0.6 : gas, brake: reversing ? 0 : Math.max(slow, held), tcs, steer, handbrake: og.input.action(world, "handbrake")?.down || !racing ? 1 : 0, grip: dry + (soaked - dry) * wet }));

    // How deep it stands in the stream.
    ride.depth = must(og.physics.water(world, { x: at.position.x, y: at.position.y - 0.7, z: at.position.z }))?.depth ?? 0;
    if (ride.depth > 0.1) og.assert.reachable("the car fords the stream");
    // What the wheels throw up in it rinses the car's sides, and leaves the seams their mud.
    const worn = must(world.get(car, og.Weathered));
    if (ride.depth > 0.1 && ride.surface !== Surface.Mud && v.speed > 4) must(world.set(car, og.Weathered, { mud: Math.max(Math.min(worn.mud, 0.3), worn.mud - time.dt * 0.4), dipped: 1, line: 0.3 }));
    // Slush spatters it too, though never as thick as the bog's mud.
    if (ride.surface === Surface.Slush && v.speed > 4) must(world.set(car, og.Weathered, { mud: Math.max(worn.mud, Math.min(0.6, worn.mud + time.dt * v.speed / 420)), mudLine: Math.max(worn.mudLine, 0), mudWet: 1 }));
    // A wheel is as muddy as the car it carries, and sooner.
    for (const name of WHEELS) for (const part of ["", "/knuckle"]) must(world.set(world.find(`car/${name}${part}`)!, og.Weathered, { mud: Math.min(1, worn.mud * 1.6), mudLine: RADIUS, mudWet: worn.mudWet, dust: worn.dust }));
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
      og.assert.reachable("the car is put back on the road");
    }
  },
);

/** Draw each wheel where its spring and its steering hold it, and turn the driver's wheel. */
export const WheelPoses = defineSystem("WheelPoses", { reads: [og.Vehicle], writes: [og.Transform], phase: "late" }, (_q, _t, world) => {
  const car = world.find("car");
  const wheels = car === null ? null : og.physics.vehicleWheels(world, car);
  if (car === null || !wheels?.ok) return;
  const body = must(world.get(car, og.Transform)).quaternion;
  wheels.value.forEach((w, i) => {
    must(world.set(world.find(`car/${WHEELS[i]!}`)!, og.Transform, { position: w.position, quaternion: w.quaternion }));
    must(world.set(world.find(`car/${WHEELS[i]!}/knuckle`)!, og.Transform, { position: w.position, quaternion: quat.multiply(body, quat.fromEuler({ x: 0, y: w.steering, z: 0 })) }));
  });
  const turn = -must(world.get(car, og.Vehicle)).steer * 1.9;
  must(world.set(world.find("car/steering")!, og.Transform, { quaternion: quat.fromEuler({ x: RAKE, y: 0, z: turn }) }));
});
