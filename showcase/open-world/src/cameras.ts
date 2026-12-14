import { defineResource, defineSystem, Entity, og, u32, type World } from "@origingame/engine";
import { Explorer } from "./explorer.ts";
import { ShrineKindled } from "./shrines.ts";

/** Seconds the camera holds on a wayshrine as it is kindled. */
const KINDLE_SHOT = 2.4;

/** The shots og.CameraBrain picks between: the explorer's orbit, the glide chase and the kindling close-up, and the close-up's clock. */
export const Shots = defineResource("Shots", { orbit: Entity(), glide: Entity(), shrine: Entity(), subject: Entity(), shrineTicks: u32(0), kindleShots: u32(0) });

/**
 * The explorer's camera rig: its og.OrbitCamera and an og.FollowCamera chase each pose a virtual camera,
 * the brain blending to the chase while the explorer glides; a kindled wayshrine is framed by og.FramingCamera.
 */
export function startCameras(world: World): void {
  const explorer = world.find("explorer");
  if (explorer === null) return;
  const orbit = world.spawn({ name: "cam/orbit" });
  const glide = world.spawn({ name: "cam/glide" });
  const shrine = world.spawn({ name: "cam/shrine" });
  if (!orbit.ok || !glide.ok || !shrine.ok) return;
  world.insert(orbit.value, og.VirtualCamera, { priority: 10, fov: 58, blendTime: 0.6 });
  world.insert(glide.value, og.VirtualCamera, { priority: 20, enabled: false, fov: 66, blendTime: 0.8, blendEase: "power2.inOut" });
  world.insert(shrine.value, og.VirtualCamera, { priority: 0, fov: 45, blendTime: 0.9 });
  world.set(explorer, og.OrbitCamera, { vcam: orbit.value });
  world.insert(explorer, og.FollowCamera, {
    offset: { x: 0, y: 2.4, z: -7.5 },
    lookOffset: { x: 0, y: 1.2, z: 0 },
    followRotation: true,
    smoothTime: 0.35,
    collide: true,
    radius: 0.3,
    collisionMask: 1,
    vcam: glide.value,
  });
  const brain = world.resource(og.CameraBrain);
  if (brain.ok) Object.assign(brain.value, { enabled: true, blendTime: 0.6 });
  const shots = world.resource(Shots);
  if (shots.ok) Object.assign(shots.value, { orbit: orbit.value, glide: glide.value, shrine: shrine.value });
}

/** Gliding goes live on the chase camera; a kindling is held in a close-up framed round the wayshrine. */
export const CameraDirector = defineSystem(
  "CameraDirector",
  { reads: [Explorer, ShrineKindled], writes: [Shots, og.CameraBrain, og.VirtualCamera, og.FramingCamera] },
  (_q, _time, world) => {
    const shots = world.resource(Shots);
    const brain = world.resource(og.CameraBrain);
    const explorer = world.find("explorer");
    const ex = explorer === null ? null : world.get(explorer, Explorer);
    if (!shots.ok || !brain.ok || !ex?.ok) return;
    const s = shots.value;
    world.set(s.glide, og.VirtualCamera, { enabled: ex.value.gliding });
    for (const kindled of world.events(ShrineKindled)) {
      if (s.subject && s.subject !== kindled.shrine) world.remove(s.subject, og.FramingCamera);
      s.subject = kindled.shrine;
      // Hold the approach heading while the front crosses the meadow, then arc around the flame.
      world.insert(kindled.shrine, og.FramingCamera, {
        height: 4.2,
        centre: { x: 0, y: 2.2, z: 0 },
        beats: [0, 0.45, 0.5, 0.45, 180, -19, 1.1, 0.42, 0.5, 0.44, 185, -24, KINDLE_SHOT, 0.51, 0.5, 0.5, 210, -11],
        vcam: s.shrine,
      });
      brain.value.solo = s.shrine;
      s.shrineTicks = 0;
      s.kindleShots += 1;
      og.assert.reachable("the camera frames a kindled wayshrine");
    }
    if (brain.value.solo === s.shrine && ++s.shrineTicks > KINDLE_SHOT * 60) brain.value.solo = 0 as Entity;
  },
);

export function cameraFacts(world: World) {
  const brain = world.resource(og.CameraBrain);
  const shots = world.resource(Shots);
  const live = brain.ok && shots.ok ? brain.value.live : 0;
  return {
    liveShot: !shots.ok || live === 0 ? "" : live === shots.value.orbit ? "orbit" : live === shots.value.glide ? "glide" : live === shots.value.shrine ? "shrine" : "",
    kindleShots: shots.ok ? shots.value.kindleShots : 0,
  };
}
