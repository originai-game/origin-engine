// The chase view: behind where the truck is going, wider with speed, over the
// ground, and shaken by what the wheels hit. The title circles the truck.
import { defineResource, defineSystem, f32, og, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { Ride } from "./truck.ts";
import { screens } from "./ui.tsx";

export const Chase = defineResource("Chase", { heading: f32(0), height: f32(0), primed: f32(0) });
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

export const ChaseView = defineSystem(
  "ChaseView",
  { reads: [og.Transform, og.Velocity, og.Vehicle, og.Terrain, Ride], writes: [og.Camera, Chase], after: ["Timing"] },
  (_q, time, world) => {
    const truck = world.find("truck");
    if (truck === null) return;
    const at = must(world.get(truck, og.Transform)), vel = world.get(truck, og.Velocity), chase = must(world.resource(Chase)), cam = must(world.resource(og.Camera));
    const v = vel.ok ? vel.value.linear : { x: 0, y: 0, z: 0 }, speed = Math.hypot(v.x, v.z), q = at.quaternion;
    const nose = Math.atan2(2 * (q.x * q.z + q.w * q.y), 1 - 2 * (q.x * q.x + q.y * q.y));
    const title = screens.top(world) === "title";
    const forward = must(world.get(truck, og.Vehicle)).speed > 3;
    const going = forward ? nose + Math.atan2(Math.sin(Math.atan2(v.x, v.z) - nose), Math.cos(Math.atan2(v.x, v.z) - nose)) * 0.45 : nose;
    const turn = Math.atan2(Math.sin(going - chase.heading), Math.cos(going - chase.heading));
    if (chase.primed === 0) { chase.primed = 1; chase.heading = nose; chase.height = at.position.y; }
    else { chase.heading += turn * Math.min(1, time.dt * 4.2); chase.height = lerp(chase.height, at.position.y, Math.min(1, time.dt * 9)); }
    const h = title ? nose + 2.45 + Math.sin(world.tick / 900) * 0.18 : chase.heading;
    const back = title ? 6.4 : 5.9 + speed * 0.035, over = title ? 0.75 : 1.95;
    const eye = { x: at.position.x - Math.sin(h) * back, y: chase.height + over, z: at.position.z - Math.cos(h) * back };
    const info = must(og.terrain.load(world, "base/terrain/gorge"));
    const floor = og.terrain.sample(world, { data: info.data, x: eye.x, z: eye.z });
    if (floor.ok) eye.y = Math.max(eye.y, floor.value.height + 0.7);
    const target = { x: at.position.x + Math.sin(h) * (title ? 0 : 3.5), y: chase.height + (title ? 0.35 : 0.75), z: at.position.z + Math.cos(h) * (title ? 0 : 3.5) };
    cam.position = eye;
    cam.quaternion = og.transform.lookAt(eye, target);
    cam.fov = title ? 38 : lerp(cam.fov, 52 + Math.min(16, speed * 0.48), Math.min(1, time.dt * 3));
    cam.far = 4000;
    const ride = must(world.resource(Ride));
    if (ride.jolt > 1.6) must(og.camera.kick(world, { x: 0, y: -1, z: 0 }, Math.min(0.12, ride.jolt * 0.02)));
  },
);
