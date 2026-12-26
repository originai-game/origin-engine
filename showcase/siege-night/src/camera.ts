// The shots (og.VirtualCamera under og.CameraBrain): the title's, over the
// shoulders of the host at the gate and the one man before it, and play's, his orbit. A blow that
// lands stops time a beat and jolts the view, harder the more it caught.
import { defineSystem, og, type Entity, type World } from "@origingame/engine";
import { Captain_ } from "./captain.ts";
import { Horde } from "./horde.ts";
import { must } from "./must.ts";
import { Rampart, WEAK } from "./walls.ts";

const TITLE = { eye: { x: -8.5, y: 2.75, z: -61 }, look: { x: -5.5, y: 7.6, z: 0 } } as const;

export function startCamera(world: World): void {
  const k = world.find("captain")!;
  // A cold rim off the moon keeps his steel apart from the fires and the crowd.
  const rim = must(world.spawn({ name: "captain/rim", parent: k, position: { x: 0.9, y: 2.3, z: -0.9 } }));
  must(world.insert(rim, og.PointLight, { color: { r: 0.5, g: 0.7, b: 1 }, intensity: 2.5, distance: 2.6, radius: 0.5, mobility: "movable" }));
  const title = must(world.spawn({ name: "cam/title", position: TITLE.eye, quaternion: og.transform.lookAt(TITLE.eye, TITLE.look) }));
  must(world.insert(title, og.VirtualCamera, { enabled: false, fov: 40, blendTime: 1.4 }));
  const fall = must(world.spawn({ name: "cam/fall" }));
  must(world.insert(fall, og.VirtualCamera, { enabled: false, priority: 20, fov: 50, blendTime: 0.45 }));
  const play = must(world.spawn({ name: "cam/play" }));
  must(world.insert(play, og.VirtualCamera, { priority: 10, fov: 58, blendTime: 1.1 }));
  must(world.set(k, og.OrbitCamera, { vcam: play, occludeFade: true, occludeRadius: 2.4, hideWithin: 0.6 }));
}

export const Cinematography = defineSystem(
  "Cinematography",
  { reads: [Horde, Captain_, Rampart, og.Attack, og.Damaged], writes: [og.Camera], access: { write: [og.VirtualCamera, og.Transform, og.Hurt] }, after: ["HordeMind", "Breaching"], state: "session", value: "playing" },
  (_q, time, world) => {
    // Held by the last blow's stop, the horde still says what that blow struck.
    if (time.scaledDt === 0) return;
    const horde = must(world.resource(Horde));
    const k = world.find("captain")!;
    theFall(world, k, time.tick);
    const near = must(world.get(k, og.Attack)).phase === "active";
    if (horde.struck > 0 && near) {
      must(og.time.hitStop(world, horde.struck >= 4 ? 5 : 3));
      const f = must(world.get(k, Captain_)).facing;
      must(og.camera.kick(world, { x: Math.sin(f), y: -0.2, z: Math.cos(f) }, Math.min(0.16, 0.05 + 0.02 * horde.struck)));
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
