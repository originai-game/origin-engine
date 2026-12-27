// The driver's three views: the chase behind where the car is going, wider with
// speed and over the ground; the bonnet; and the cockpit from the driver's eyes.
// All are shaken by what the wheels hit. The title circles the car, and a photo
// stands the camera about it.
import { defineResource, defineSystem, f32, og, quat, u32, vec3, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { Ride } from "./car.ts";
import { screens } from "./ui.tsx";

export const View = { Chase: 0, Bonnet: 1, Cockpit: 2 } as const;
/** `photo` is how far off a photo is taken from (0: none), `around` its angle from the car's nose in degrees, `over` its height. */
export const Chase = defineResource("Chase", { heading: f32(0), height: f32(0), primed: f32(0), view: u32(View.Chase), photo: f32(0), around: f32(0), over: f32(0), photoFov: f32(40) });
/** The eye in the car's own axes, how far it looks down, and its lens. */
const ABOARD = {
  [View.Bonnet]: { eye: { x: 0, y: 0.66, z: 0.62 }, down: 0.05, fov: 62 },
  [View.Cockpit]: { eye: { x: 0.342, y: 0.52, z: -0.16 }, down: 0.06, fov: 64 },
};
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

export const ChaseView = defineSystem(
  "ChaseView",
  { reads: [og.Velocity, og.Vehicle, og.Terrain, og.Input, Ride], writes: [og.Camera, og.Transform, Chase], phase: "late" },
  (_q, time, world) => {
    const car = world.find("car");
    if (car === null) return;
    const at = must(world.get(car, og.Transform)), vel = world.get(car, og.Velocity), chase = must(world.resource(Chase)), cam = must(world.resource(og.Camera));
    const v = vel.ok ? vel.value.linear : { x: 0, y: 0, z: 0 }, speed = Math.hypot(v.x, v.z), q = at.quaternion;
    const nose = Math.atan2(2 * (q.x * q.z + q.w * q.y), 1 - 2 * (q.x * q.x + q.y * q.y));
    const title = screens.top(world) === "title";
    if (og.input.isActionJustPressed(world, "view")) chase.view = (chase.view + 1) % 3;
    // From his own eyes the driver is not drawn: the view would be the inside of his helmet.
    const seen = title || chase.photo > 0 || chase.view !== View.Cockpit ? 1 : 0;
    must(world.set(world.find("car/driver")!, og.Transform, { scale: { x: seen, y: seen, z: seen } }));
    const ride = must(world.resource(Ride));
    if (ride.jolt > 1.6) must(og.camera.kick(world, { x: 0, y: -1, z: 0 }, Math.min(0.12, ride.jolt * 0.02)));
    cam.far = 24000;
    if (!title && chase.photo > 0) {
      const h = nose + chase.around * Math.PI / 180;
      cam.position = { x: at.position.x + Math.sin(h) * chase.photo, y: at.position.y + chase.over, z: at.position.z + Math.cos(h) * chase.photo };
      cam.quaternion = og.transform.lookAt(cam.position, { x: at.position.x, y: at.position.y + 0.1, z: at.position.z });
      cam.fov = chase.photoFov;
      return;
    }
    if (!title && (chase.view === View.Bonnet || chase.view === View.Cockpit)) {
      const seat = ABOARD[chase.view];
      cam.position = vec3.add(at.position, vec3.applyQuaternion(seat.eye, q));
      // The camera looks down its own -Z, the car drives along +Z.
      cam.quaternion = quat.multiply(q, quat.fromEuler({ x: -seat.down, y: Math.PI, z: 0 }));
      cam.fov = seat.fov;
      chase.primed = 0;
      return;
    }
    const forward = must(world.get(car, og.Vehicle)).speed > 3;
    const going = forward ? nose + Math.atan2(Math.sin(Math.atan2(v.x, v.z) - nose), Math.cos(Math.atan2(v.x, v.z) - nose)) * 0.45 : nose;
    const turn = Math.atan2(Math.sin(going - chase.heading), Math.cos(going - chase.heading));
    if (chase.primed === 0) { chase.primed = 1; chase.heading = nose; chase.height = at.position.y; }
    else { chase.heading += turn * Math.min(1, time.dt * 4.2); chase.height = lerp(chase.height, at.position.y, Math.min(1, time.dt * 5.5)); }
    const h = title ? nose + 2.45 + Math.sin(world.tick / 900) * 0.18 : chase.heading;
    const back = title ? 6.4 : 5.9 + speed * 0.035, over = title ? 0.75 : 1.95;
    const eye = { x: at.position.x - Math.sin(h) * back, y: chase.height + over, z: at.position.z - Math.cos(h) * back };
    const info = must(og.terrain.load(world, "base/terrain/valley"));
    const floor = og.terrain.sample(world, { data: info.data, x: eye.x, z: eye.z });
    if (floor.ok) eye.y = Math.max(eye.y, floor.value.height + 0.7);
    const target = { x: at.position.x + Math.sin(h) * (title ? 0 : 3.5), y: chase.height + (title ? 0.35 : 0.75), z: at.position.z + Math.cos(h) * (title ? 0 : 3.5) };
    cam.position = eye;
    cam.quaternion = og.transform.lookAt(eye, target);
    cam.fov = title ? 38 : lerp(cam.fov, 52 + Math.min(16, speed * 0.48), Math.min(1, time.dt * 3));
  },
);
