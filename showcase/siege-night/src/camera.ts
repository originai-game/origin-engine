// The shots (og.VirtualCamera under og.CameraBrain): the title's, over the
// shoulders of the host at the gate and the one man before it; play's, his orbit;
// and one from high up, by which the Three Tolls are seen. A push that
// lands stops time a beat and jolts the view, harder the more it caught.
import { defineSystem, og, type Entity, type Vector3, type World } from "@origingame/engine";
import { pass } from "../lib/ground.ts";
import { Act, Captain_ } from "./captain.ts";
import { Horde } from "./horde.ts";
import { must } from "./must.ts";
import { Tolls } from "./tolls.ts";
import { Rampart, WEAK, barred } from "./walls.ts";
import { ENTRANCE_TICKS, Warlord } from "./warlord.ts";

/** Low on the slope, the Bellbreaker coming over the brow. */
const ENTRANCE = { eye: { y: 1.7, ...pass(63, 3) }, up: 3.1 } as const;
/** The Three Tolls: before the wall and up the pass while it stands; once it is open, from the keep, past the bell to the way in. */
function tolled(world: World): { eye: Vector3; look: Vector3 } {
  if (barred(world)) return { eye: { x: 17, y: 15, z: -7 }, look: { ...pass(20, -2), y: 0 } };
  const { open } = must(world.resource(Rampart));
  const side = (WEAK.find((_, i) => (open & (1 << i)) !== 0)?.x ?? -1) < 0 ? -1 : 1;
  return { eye: { x: 4 * side, y: 14, z: 33 }, look: { x: 8 * side, y: 0, z: 6 } };
}
const TITLE = { eye: { y: 3.1, ...pass(58, 9) }, look: { x: -4, y: 6.6, z: 0 } } as const;

export function startCamera(world: World): void {
  const k = world.find("captain")!;
  // A cold rim off the moon keeps his steel apart from the fires and the crowd.
  const rim = must(world.spawn({ name: "captain/rim", parent: k, position: { x: 0.9, y: 2.3, z: -0.9 } }));
  must(world.insert(rim, og.PointLight, { color: { r: 0.5, g: 0.7, b: 1 }, intensity: 5, distance: 2.6, radius: 0.5, mobility: "movable" }));
  const title = must(world.spawn({ name: "cam/title", position: TITLE.eye, quaternion: og.transform.lookAt(TITLE.eye, TITLE.look) }));
  must(world.insert(title, og.VirtualCamera, { enabled: false, fov: 40, blendTime: 1.4 }));
  const fall = must(world.spawn({ name: "cam/fall" }));
  must(world.insert(fall, og.VirtualCamera, { enabled: false, priority: 20, fov: 50, blendTime: 0.45 }));
  const comes = must(world.spawn({ name: "cam/warlord", position: ENTRANCE.eye }));
  must(world.insert(comes, og.VirtualCamera, { enabled: false, priority: 30, fov: 34, blendTime: 0.7 }));
  const city = must(world.spawn({ name: "cam/city" }));
  must(world.insert(city, og.VirtualCamera, { enabled: false, priority: 25, fov: 58, blendTime: 0.9 }));
  const play = must(world.spawn({ name: "cam/play" }));
  must(world.insert(play, og.VirtualCamera, { priority: 10, fov: 56, blendTime: 1.1 }));
  must(world.set(k, og.OrbitCamera, { vcam: play, occludeFade: true, occludeRadius: 0.9, hideWithin: 0.6 }));
}

export const Cinematography = defineSystem(
  "Cinematography",
  { reads: [Horde, Captain_, Rampart, Warlord, Tolls, og.Damaged], writes: [og.Camera], access: { write: [og.VirtualCamera, og.Transform, og.Hurt] }, after: ["HordeMind", "Breaching", "Bellbreaker"], state: "session", value: "playing" },
  (_q, time, world) => {
    // Held by the last blow's stop, the horde still says what that blow struck.
    if (time.scaledDt === 0) return;
    const horde = must(world.resource(Horde));
    const k = world.find("captain")!;
    theFall(world, k, time.tick);
    const warlord = world.find("warlord")!;
    const { came } = must(world.get(warlord, Warlord));
    const comes = came > 0 && time.tick - came < ENTRANCE_TICKS;
    if (comes) must(world.set(k, og.Hurt, { invulnerableUntil: time.tick + 45 }));
    const entrance = world.find("cam/warlord")!;
    if (comes) {
      const { x, y, z } = must(world.get(warlord, og.Transform)).position;
      must(world.set(entrance, og.Transform, { quaternion: og.transform.lookAt(ENTRANCE.eye, { x, y: y + ENTRANCE.up, z }) }));
    }
    if (must(world.get(entrance, og.VirtualCamera)).enabled !== comes) must(world.set(entrance, og.VirtualCamera, { enabled: comes }));
    const { called } = must(world.resource(Tolls));
    const city = world.find("cam/city")!, high = called > 0 && time.tick - called > 14;
    if (must(world.get(city, og.VirtualCamera)).enabled !== high) {
      const { eye, look } = tolled(world);
      if (high) must(world.set(city, og.Transform, { position: eye, quaternion: og.transform.lookAt(eye, look) }));
      must(world.set(city, og.VirtualCamera, { enabled: high }));
    }
    const c = must(world.get(k, Captain_));
    if (horde.struck > 0 && c.pushed > 0 && time.tick - c.pushed <= 1) {
      if (c.act !== Act.Dash) must(og.time.hitStop(world, c.act === Act.Heave ? 4 : horde.struck >= 3 ? 4 : 2));
      must(og.camera.kick(world, { x: Math.sin(c.facing), y: -0.2, z: Math.cos(c.facing) }, Math.min(0.16, 0.05 + 0.02 * horde.struck)));
    }
    for (const d of world.events(og.Damaged)) if (d.target === k) must(og.camera.shake(world, 0.28));
  },
);

/** The first way in is shown as it opens, the captain out of harm's way the while. */
const FALL_TICKS = 125;
function theFall(world: World, captain: Entity, tick: number): void {
  const wall = must(world.resource(Rampart));
  const cam = world.find("cam/fall")!;
  const on = wall.fellAt > 0 && tick - wall.fellAt < FALL_TICKS && wall.breaches + (wall.gateDown ? 1 : 0) === 1;
  if (on) {
    if (tick - wall.fellAt <= 1) {
      const at = WEAK.find((_, i) => (wall.open & (1 << i)) !== 0)?.x ?? 0;
      const eye = { x: at * 0.72, y: 5.2, z: -15 };
      must(world.set(cam, og.Transform, { position: eye, quaternion: og.transform.lookAt(eye, { x: at, y: 2.6, z: 0 }) }));
    }
    must(world.set(captain, og.Hurt, { invulnerableUntil: tick + 30 }));
  }
  if (must(world.get(cam, og.VirtualCamera)).enabled !== on) must(world.set(cam, og.VirtualCamera, { enabled: on }));
}

export function cameraFacts(world: World) {
  return { liveShot: world.nameOf(must(world.resource(og.CameraBrain)).live) ?? "" };
}
