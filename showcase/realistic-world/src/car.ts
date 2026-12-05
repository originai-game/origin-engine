// The car parked on the meadow above the south-western bay: an og.Vehicle
// (a raycast car on a box chassis) the walker can take (E, or the `drive`
// command) and drive over the island's ground, with a chase camera that
// eases after it, tyre smoke while its rear slides, skid marks (a ring of
// og.Decal), an engine hum pitched by the speed and a km/h readout.
import { og, defineComponent, defineResource, defineSystem, f32, math, u32, type Entity, type Quaternion, type Vector3, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { FIRST_PERSON } from "./player.ts";
import { groundAt, TERRAIN } from "./views.ts";
import { hud } from "./loading.tsx";

/** Where the car stands, and its heading down the terrace towards the bay. */
export const PARKED = { x: -584, z: 568, yaw: Math.PI / 4 };
/** How far the graded track runs on from where the car stands (m). */
const TRACK = 70;
/** Skid marks kept at once: the oldest is reused. */
const MARKS = 24;

/** The drive as the HUD, the camera and the playtests read it. */
export const Car = defineResource("Car", {
  driving: u32(), kmh: f32(), slip: f32(), marks: u32(), smoking: u32(), clearance: f32(99),
});
const Mark = defineComponent("Mark", { slot: u32() });

/** v turned by the unit quaternion q. */
function rotate(v: Vector3, q: Quaternion): Vector3 {
  const tx = 2 * (q.y * v.z - q.z * v.y), ty = 2 * (q.z * v.x - q.x * v.z), tz = 2 * (q.x * v.y - q.y * v.x);
  return { x: v.x + q.w * tx + (q.y * tz - q.z * ty), y: v.y + q.w * ty + (q.z * tx - q.x * tz), z: v.z + q.w * tz + (q.x * ty - q.y * tx) };
}

function mul(a: Quaternion, b: Quaternion): Quaternion {
  return {
    x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
    y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
    z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
    w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
  };
}

function car(world: World): Entity {
  return world.find("car")!;
}

/** A sine with its first overtones, one second looped: the engine's hum. */
function engineTone(world: World) {
  const rate = 48000;
  const samples = new Float32Array(rate);
  for (let i = 0; i < rate; i++) {
    const t = (i / rate) * Math.PI * 2 * 55;
    samples[i] = 0.3 * math.sin(t) + 0.15 * math.sin(2 * t) + 0.08 * math.sin(3 * t);
  }
  return must(og.audio.createSound(world, { samples, rate, channels: 1 }));
}

export function defineCarInput(world: World) {
  must(og.input.defineAction(world, { name: "car", label: "Get in or out of the car", kind: "button", bindings: [{ control: "KeyE" }, { control: "pad.b" }] }));
}

/** What spawnCar writes, for the system that calls it. */
export const CAR_WRITES = [og.Transform, og.Parent, og.RigidBody, og.Collider, og.Velocity, og.Vehicle, og.Mesh, og.AudioSource, og.ParticleSystem, og.Decal, Mark];

export function spawnCar(world: World) {
  // A graded track down the terrace in the terrain itself: its heightfield
  // carries the car and its surface takes the skid marks.
  const data = must(og.terrain.load(world, TERRAIN)).data;
  const dir = { x: Math.sin(PARKED.yaw), z: Math.cos(PARKED.yaw) };
  for (let d = -6; d <= TRACK; d += 4) {
    const x = PARKED.x + dir.x * d, z = PARKED.z + dir.z * d;
    must(og.terrain.edit(world, data, { mode: "flatten", center: { x, y: groundAt(world, x, z), z }, radius: 9, strength: 1, falloff: 0.4 }));
  }
  const y = groundAt(world, PARKED.x, PARKED.z);
  const heading = og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, PARKED.yaw);
  const body = must(world.spawn({ name: "car", position: { x: PARKED.x, y: y + 1, z: PARKED.z }, quaternion: heading }));
  must(world.insert(body, og.RigidBody, { kind: "dynamic", mass: 1000, angularDamping: 0.4, ccd: true }));
  must(world.insert(body, og.Collider, { shape: "box", size: { x: 1.7, y: 0.25, z: 4 }, friction: 0.05 }));
  must(world.insert(body, og.Velocity, {}));
  must(world.insert(body, og.Vehicle, {
    wheelBase: 2.6, track: 1.7, wheelRadius: 0.35, mountHeight: -0.3, suspensionRest: 0.3, suspensionTravel: 0.18,
    suspensionStiffness: 50, compressionDamping: 4.5, reboundDamping: 4.5, maxSteer: 0.5, rollInfluence: 0.1,
    engineForce: 2100, maxSpeed: 30, grip: 1.2,
  }));
  const box = must(og.render.boxGeometry(world, {}));
  const paint = must(og.render.standardMaterial(world, { color: { r: 0.55, g: 0.06, b: 0.05 }, metalness: 0.6, roughness: 0.3 }));
  const shell = must(world.spawn({ name: "car-body", parent: body, position: { x: 0, y: 0.25, z: 0 }, scale: { x: 1.7, y: 0.6, z: 4 } }));
  must(world.insert(shell, og.Mesh, { geometry: box, material: paint, castShadow: true }));
  const cabin = must(world.spawn({ name: "car-cabin", parent: body, position: { x: 0, y: 0.75, z: -0.3 }, scale: { x: 1.5, y: 0.45, z: 2 } }));
  must(world.insert(cabin, og.Mesh, { geometry: box, material: must(og.render.standardMaterial(world, { color: { r: 0.05, g: 0.06, b: 0.07 }, metalness: 0.2, roughness: 0.08 })), castShadow: true }));
  const tyre = must(og.render.cylinderGeometry(world, { radiusTop: 0.35, radiusBottom: 0.35, height: 0.25, radialSegments: 20 }));
  const rubber = must(og.render.standardMaterial(world, { color: { r: 0.04, g: 0.04, b: 0.04 }, roughness: 0.85 }));
  const across = og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, Math.PI / 2);
  for (const [x, z] of [[-0.85, 1.3], [0.85, 1.3], [-0.85, -1.3], [0.85, -1.3]] as const) {
    const w = must(world.spawn({ name: `wheel-${x < 0 ? "l" : "r"}${z > 0 ? "f" : "b"}`, parent: body, position: { x, y: -0.3, z }, quaternion: across }));
    must(world.insert(w, og.Mesh, { geometry: tyre, material: rubber, castShadow: true }));
  }
  must(world.insert(body, og.AudioSource, { sound: engineTone(world), bus: "sfx", loop: true, volume: 0, playbackRate: 0.6 }));
  const smoke = must(og.load.emitter(world, "base/fx/smoke"));
  for (const side of [-1, 1]) {
    const e = must(world.spawn({ name: `smoke-${side < 0 ? "l" : "r"}`, parent: body, position: { x: side * 0.85, y: -0.4, z: -1.3 } }));
    // Not emitting until a slide starts (stopTick before startTick).
    must(world.insert(e, og.ParticleSystem, { emitter: smoke, seed: side < 0 ? 11 : 12, startTick: 1, stopTick: 0 }));
  }
  for (let i = 0; i < MARKS; i++) {
    const e = must(world.spawn({ name: `mark-${i}`, position: { x: 0, y: -200, z: 0 }, scale: { x: 0.3, y: 1.2, z: 1 } }));
    must(world.insert(e, og.Decal, { color: { r: 0.04, g: 0.04, b: 0.03 }, opacity: 0, angleFade: 80 }));
    must(world.insert(e, Mark, { slot: i }));
  }
}

/** Takes the car (the walker rides in it, the chase camera follows) or leaves it, the walker by its door. */
export function toggleCar(world: World) {
  const state = must(world.resource(Car));
  const player = world.find("player");
  if (player === null) return;
  const body = car(world);
  if (state.driving === 0) {
    if (world.has(player, og.FirstPersonCamera)) must(world.remove(player, og.FirstPersonCamera));
    if (world.has(player, og.CharacterController)) must(world.remove(player, og.CharacterController));
    if (world.has(player, og.Collider)) must(world.remove(player, og.Collider));
    state.driving = 1;
    const a = must(world.get(body, og.AudioSource));
    must(world.set(body, og.AudioSource, { ...a, volume: 0.35 }));
    return;
  }
  const t = must(world.get(body, og.Transform));
  const side = rotate({ x: -2.2, y: 0, z: 0 }, t.quaternion);
  const x = t.position.x + side.x, z = t.position.z + side.z;
  must(world.set(player, og.Transform, { position: { x, y: groundAt(world, x, z) + 0.05, z } }));
  must(world.insert(player, og.Collider, { shape: "capsule", radius: 0.32, height: 1.1, offset: { x: 0, y: 0.87, z: 0 } }));
  must(world.insert(player, og.CharacterController, { maxSlope: 48, stepHeight: 0.45, snapDistance: 0.4, jumpSpeed: 5, waterSpeed: 0.55 }));
  must(world.insert(player, og.FirstPersonCamera, { ...FIRST_PERSON, yaw: 0 }));
  state.driving = 0;
  const a = must(world.get(body, og.AudioSource));
  must(world.set(body, og.AudioSource, { ...a, volume: 0 }));
}

/** W/S throttle and brake, A/D steer, Space the handbrake; E gets in or out within a few metres. */
export const Drive = defineSystem("Drive", {
  reads: [og.Input], writes: [Car, og.Vehicle, og.Transform, og.FirstPersonCamera, og.CharacterController, og.Collider, og.AudioSource],
}, (_q, _t, world) => {
  const body = world.find("car");
  const player = world.find("player");
  if (body === null || player === null) return;
  const state = must(world.resource(Car));
  if (og.input.isActionJustPressed(world, "car")) {
    const c = must(world.get(body, og.Transform)).position;
    const p = must(world.get(player, og.Transform)).position;
    if (state.driving === 1 || Math.hypot(c.x - p.x, c.z - p.z) < 5) toggleCar(world);
  }
  const input = must(world.resource(og.Input));
  const on = state.driving === 1;
  const steer = on ? (input.down("KeyD") ? 1 : 0) - (input.down("KeyA") ? 1 : 0) : 0;
  must(world.set(body, og.Vehicle, {
    throttle: on && input.down("KeyW") ? 1 : 0,
    brake: on ? (input.down("KeyS") ? 1 : 0) : 1,
    handbrake: on && input.down("Space") ? 1 : 0,
    steer,
  }));
  const v = must(world.get(body, og.Vehicle));
  state.kmh = Math.abs(v.speed) * 3.6;
  state.slip = v.slip;
  const t = must(world.get(body, og.Transform));
  // The walker rides in the driver's seat.
  if (on) must(world.set(player, og.Transform, { position: t.position }));
  state.clearance = t.position.y - groundAt(world, t.position.x, t.position.z);
  og.assert.always(Number.isFinite(state.kmh) && state.kmh < 250, "vehicle-terrain: the car's speed stays finite and plausible", { kmh: state.kmh });
  og.assert.always(state.clearance > -0.5, "vehicle-terrain: the car never falls through the terrain", { clearance: state.clearance });
  if (on) og.assert.sometimes(state.kmh > 20, "vehicle-terrain: the car drives over 20 km/h");
});

/** Smoke while the rear slides; the engine's pitch follows the speed. */
export const Effects = defineSystem("CarEffects", { writes: [Car, og.ParticleSystem, og.AudioSource], after: ["Drive"] }, (_q, time, world) => {
  const body = world.find("car");
  if (body === null) return;
  const state = must(world.resource(Car));
  const sliding = Math.abs(state.slip) > 0.15 && state.kmh > 10;
  for (const name of ["smoke-l", "smoke-r"]) {
    const e = world.find(name)!;
    const ps = must(world.get(e, og.ParticleSystem));
    const emitting = ps.startTick > ps.stopTick;
    if (sliding && !emitting) must(world.set(e, og.ParticleSystem, { startTick: time.tick, stopTick: 0 }));
    if (!sliding && emitting) must(world.set(e, og.ParticleSystem, { stopTick: time.tick }));
  }
  if (sliding) {
    state.smoking += 1;
    og.assert.reachable("vehicle-terrain: the rear slides");
  }
  const a = must(world.get(body, og.AudioSource));
  must(world.set(body, og.AudioSource, { ...a, playbackRate: 0.6 + Math.min(1.4, state.kmh / 60) }));
});

/** A skid mark every sixth tick of a slide, under the car's rear, along its heading. */
export const Marks = defineSystem("Marks", { writes: [Car, Mark, og.Decal, og.Transform], after: ["CarEffects"] }, (q, time, world) => {
  const state = must(world.resource(Car));
  if (!(Math.abs(state.slip) > 0.15 && state.kmh > 10) || time.tick % 6 !== 0) return;
  const t = must(world.get(car(world), og.Transform));
  const slot = state.marks % MARKS;
  state.marks += 1;
  const back = rotate({ x: 0, y: -0.3, z: -1.3 }, t.quaternion);
  // The decal projects along its local -z: turned to face down, its length along the car.
  const down = mul(t.quaternion, og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2));
  for (const arch of q.archetypes()) {
    const m = arch.column(Mark).slot;
    const p = arch.column(og.Transform).position;
    const r = arch.column(og.Transform).quaternion;
    const decal = arch.column(og.Decal).opacity;
    for (let i = 0; i < arch.count; i++) {
      if (m[i] !== slot) continue;
      p[i * 3] = t.position.x + back.x;
      p[i * 3 + 1] = t.position.y + back.y;
      p[i * 3 + 2] = t.position.z + back.z;
      r.set([down.x, down.y, down.z, down.w], i * 4);
      decal[i] = 0.8;
    }
  }
});

/** The chase camera: 8 m behind and 3.5 m over the car, easing there. */
export const Chase = defineSystem("Chase", { reads: [og.Transform, Car], writes: [og.Camera], after: ["Marks"] }, (_q, time, world) => {
  const state = must(world.resource(Car));
  if (state.driving === 0) return;
  const t = must(world.get(car(world), og.Transform));
  const behind = rotate({ x: 0, y: 3.5, z: -8 }, t.quaternion);
  const goal = { x: t.position.x + behind.x, y: t.position.y + behind.y, z: t.position.z + behind.z };
  goal.y = Math.max(goal.y, groundAt(world, goal.x, goal.z) + 1.5);
  const cam = must(world.resource(og.Camera));
  const k = 1 - math.exp(-4 * time.dt);
  const p = cam.position;
  cam.position = { x: p.x + (goal.x - p.x) * k, y: p.y + (goal.y - p.y) * k, z: p.z + (goal.z - p.z) * k };
  cam.quaternion = og.transform.lookAt(cam.position, { x: t.position.x, y: t.position.y + 1, z: t.position.z });
});

/** The HUD's speed. */
export const Speedo = defineSystem("Speedo", { reads: [Car] }, (_q, _t, world) => {
  const state = must(world.resource(Car));
  must(hud(world).set({ driving: state.driving === 1, kmh: Math.round(state.kmh) }));
});
