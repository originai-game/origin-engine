// The camera boat, off the starboard quarter so that the floodlit sea ahead
// shows past the wheelhouse: it holds the rescue boat's course, not its roll, takes
// part of its heave, and never dips under a crest.
import { defineResource, defineSystem, f32, math, og, vec3, type World } from "@origingame/engine";
import { BOAT, Slam } from "./boat.ts";
import { must } from "./must.ts";
import { SEA, SEA_READS, waterAt } from "./sea.ts";

export const CAMERA_TUNING = { back: 16, side: 5.5, height: 2.7, clear: 1.1, ahead: 16, fov: 54, turn: 1.6, heave: 2.2 } as const;

export const Chase = defineResource("Chase", { yaw: f32(0), y: f32(0) });

export function startCamera(world: World): void {
  const cam = must(world.spawn({ name: "cam/chase", position: { x: 0, y: 5, z: -CAMERA_TUNING.back } }));
  must(world.insert(cam, og.VirtualCamera, { priority: 10, fov: CAMERA_TUNING.fov, blendTime: 1 }));
  // The title's: low over the water off her bow, the light on its headland behind.
  const title = must(world.spawn({ name: "cam/title" }));
  must(world.insert(title, og.VirtualCamera, { enabled: false, fov: 40, blendTime: 2.5 }));
  must(world.resource(og.Camera)).far = 6000;
}

export const ChaseCamera = defineSystem(
  "ChaseCamera",
  { reads: [...SEA_READS, Slam], writes: [Chase, og.Transform], after: ["Helm"] },
  (_q, time, world) => {
    const chase = must(world.resource(Chase));
    const boat = must(world.get(world.find(BOAT)!, og.Transform));
    const sea = world.find(SEA)!;
    const ahead = vec3.applyQuaternion({ x: 0, y: 0, z: 1 }, boat.quaternion);
    const yaw = math.atan2(ahead.x, ahead.z);
    let turn = yaw - chase.yaw;
    if (turn > Math.PI) turn -= 2 * Math.PI;
    if (turn < -Math.PI) turn += 2 * Math.PI;
    chase.yaw += turn * Math.min(1, CAMERA_TUNING.turn * time.dt);
    chase.y += (boat.position.y - chase.y) * Math.min(1, CAMERA_TUNING.heave * time.dt);
    const way = { x: math.sin(chase.yaw), y: 0, z: math.cos(chase.yaw) };
    const eye = {
      x: boat.position.x - way.x * CAMERA_TUNING.back - way.z * CAMERA_TUNING.side,
      y: chase.y + CAMERA_TUNING.height,
      z: boat.position.z - way.z * CAMERA_TUNING.back + way.x * CAMERA_TUNING.side,
    };
    eye.y = Math.max(eye.y, waterAt(world, sea, eye.x, eye.z) + CAMERA_TUNING.clear);
    const target = { x: boat.position.x + way.x * CAMERA_TUNING.ahead, y: chase.y * 0.5 + boat.position.y * 0.5 + 3.6, z: boat.position.z + way.z * CAMERA_TUNING.ahead };
    must(world.set(world.find("cam/chase")!, og.Transform, { position: eye, quaternion: og.transform.lookAt(eye, target) }));
    // The title camera floats: it rides the swell a little less than the boat does.
    const float = { x: boat.position.x - 17, y: 0, z: boat.position.z + 21 };
    float.y = Math.max(chase.y * 0.4 + 2.4, waterAt(world, sea, float.x, float.z) + 1);
    must(world.set(world.find("cam/title")!, og.Transform, { position: float, quaternion: og.transform.lookAt(float, { x: boat.position.x + 8, y: chase.y * 0.4 + 5, z: boat.position.z - 4 }) }));
    for (const slam of world.events(Slam)) must(og.camera.shake(world, Math.min(0.6, slam.speed * 0.08)));
  },
);
