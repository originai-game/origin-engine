// The camera boat, off the starboard quarter so that the floodlit sea ahead
// shows past the wheelhouse: it holds the rescue boat's course, not its roll, and
// rides the seas itself, so that crests come between them and never over it.
import { defineResource, defineSystem, f32, math, og, vec3, type World } from "@origingame/engine";
import { BOAT, Slam } from "./boat.ts";
import { must } from "./must.ts";
import { SEA, SEA_READS, waterAt } from "./sea.ts";

export const CAMERA_TUNING = { back: 16, side: 5.5, height: 2.3, clear: 0.9, ahead: 16, fov: 54, turn: 1.6, heave: 1.1 } as const;

/** On an upright screen it stands nearly astern, farther back, through a wider lens: the boat is whole and what she heads for shows past her. */
const UPRIGHT = { back: 20, side: 2.2, fov: 76 } as const;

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
  { reads: [...SEA_READS, Slam], writes: [Chase, og.Transform, og.VirtualCamera], after: ["Helm"] },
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
    const way = { x: math.sin(chase.yaw), y: 0, z: math.cos(chase.yaw) };
    const screen = og.ui.viewport(world);
    const { back, side, fov } = screen.width < screen.height ? UPRIGHT : CAMERA_TUNING;
    const eye = {
      x: boat.position.x - way.x * back - way.z * side,
      y: 0,
      z: boat.position.z - way.z * back + way.x * side,
    };
    const swell = waterAt(world, sea, eye.x, eye.z);
    chase.y += (swell - chase.y) * Math.min(1, CAMERA_TUNING.heave * time.dt);
    eye.y = Math.max(chase.y + CAMERA_TUNING.height, swell + CAMERA_TUNING.clear);
    const target = { x: boat.position.x + way.x * CAMERA_TUNING.ahead, y: chase.y * 0.2 + boat.position.y * 0.8 + 2.6, z: boat.position.z + way.z * CAMERA_TUNING.ahead };
    must(world.set(world.find("cam/chase")!, og.Transform, { position: eye, quaternion: og.transform.lookAt(eye, target) }));
    must(world.set(world.find("cam/chase")!, og.VirtualCamera, { fov }));
    // The title camera floats: it rides the swell a little less than the boat does.
    const float = { x: boat.position.x - 17, y: 0, z: boat.position.z + 21 };
    float.y = Math.max(chase.y * 0.4 + 2.4, waterAt(world, sea, float.x, float.z) + 1);
    must(world.set(world.find("cam/title")!, og.Transform, { position: float, quaternion: og.transform.lookAt(float, { x: boat.position.x + 8, y: chase.y * 0.4 + 5, z: boat.position.z - 4 }) }));
    for (const slam of world.events(Slam)) must(og.camera.shake(world, Math.min(0.6, slam.speed * 0.08)));
  },
);
