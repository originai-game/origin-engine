// The duel's shots (og.VirtualCamera under og.CameraBrain): the knight's
// orbit writes the play shot; the revenant's roar cuts to a wide two-shot; its
// death is a slow-motion finisher held solo. Lock-on turns the orbit towards
// the revenant while the knight can see it, and blows kick and shake the view.
// Backed against a wall, the orbit's eye is pulled into the knight: he is not
// drawn while it is inside him, so the shot never looks out through his body.
import { defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { LAYER_WORLD } from "./courtyard.ts";
import { VIEW } from "./hero.ts";
import { must } from "./must.ts";
import { Act, Revenant } from "./revenant.ts";
import { Sighted } from "./sight.ts";
import { screens } from "./screens.ts";

export const Shots = defineResource("Shots", { cuts: u32(0), finisherTicks: u32(0), locked: u32(0) });

const FINISHER_TICKS = 150;
const CAUSEWAY_EYE = { x: 1.7, y: 1.7, z: -13.6 };
const TITLE_EYE = { x: 1.9, y: 1.35, z: 8.6 };

export function startCamera(world: World): void {
  must(og.input.defineAction(world, { name: "lock", label: "Lock on", actionMap: "gameplay", bindings: [{ control: "KeyT" }, { control: "mouse.middle" }, { control: "pad.rightStick" }] }));
  const k = world.find("knight")!;
  const foe = world.find("revenant-0")!;
  // Separate steel and bone against the torch-lit stone, even at melee range.
  const steel = must(world.spawn({ name: "knight/rim", parent: k, position: { x: 0.85, y: 2.2, z: -0.65 } }));
  must(world.insert(steel, og.PointLight, { color: { r: 0.45, g: 0.7, b: 1 }, intensity: 4, distance: 2.6, radius: 0.55, mobility: "movable" }));
  const ember = must(world.spawn({ name: "revenant-0/rim", parent: foe, position: { x: 0.8, y: 2.45, z: 0.65 } }));
  must(world.insert(ember, og.PointLight, { color: { r: 1, g: 0.34, b: 0.12 }, intensity: 3, distance: 2.8, radius: 0.55, mobility: "movable" }));
  // The title's: low behind the knight at the sealed gate, room for the banner on the right.
  const title = must(world.spawn({ name: "cam/title", position: TITLE_EYE, quaternion: og.transform.lookAt(TITLE_EYE, { x: 0.9, y: 2.35, z: 0 }) }));
  must(world.insert(title, og.VirtualCamera, { enabled: false, fov: 46, blendTime: 1.2 }));
  // The reckoning's: along the causeway to the inner keep.
  const causeway = must(world.spawn({ name: "cam/causeway", position: CAUSEWAY_EYE, quaternion: og.transform.lookAt(CAUSEWAY_EYE, { x: 0, y: 5.5, z: -40 }) }));
  must(world.insert(causeway, og.VirtualCamera, { enabled: false, fov: 48, blendTime: 0 }));
  const play = must(world.spawn({ name: "cam/play" }));
  must(world.insert(play, og.VirtualCamera, { priority: 10, fov: 55, blendTime: 0.6 }));
  must(world.set(k, og.OrbitCamera, { vcam: play, occludeFade: true, occludeRadius: 2.4, hideWithin: 0.6 }));
  const roar = must(world.spawn({ name: "cam/roar" }));
  must(world.insert(roar, og.VirtualCamera, {
    priority: 20,
    enabled: false,
    follow: k,
    followOffset: { x: 4.2, y: 2.15, z: 3.6 },
    lookAt: k,
    fov: 46,
    blendTime: 0.35,
    collide: true,
    collisionMask: LAYER_WORLD,
  }));
  const finisher = must(world.spawn({ name: "cam/finisher" }));
  must(world.insert(finisher, og.VirtualCamera, {
    enabled: false,
    follow: k,
    followOffset: { x: 2.4, y: 1.4, z: 2.2 },
    followRotation: true,
    lookAt: foe,
    lookOffset: { x: 0, y: 0.9, z: 0 },
    fov: 42,
    focus: 3,
    focusRange: 1.5,
    blendTime: 0.25,
    collide: true,
    collisionMask: LAYER_WORLD,
  }));
}

export const Cinematography = defineSystem(
  "Cinematography",
  {
    reads: [og.CameraCut, og.Damaged, og.Parried, og.Died, Revenant, Sighted, og.Input, og.Transform],
    writes: [Shots, og.VirtualCamera, og.CameraBrain, og.OrbitCamera],
    after: ["Duel", "Sightlines"],
    state: "session",
    value: "playing",
  },
  (_q, time, world) => {
    const shots = must(world.resource(Shots));
    const k = world.find("knight")!;
    const foe = world.find("revenant-0")!;
    const brain = must(world.resource(og.CameraBrain));
    for (const cut of world.events(og.CameraCut)) {
      shots.cuts += 1;
      if (cut.to === world.find("cam/roar")) og.assert.reachable("the camera cuts to the roar");
      if (cut.to === world.find("cam/finisher")) og.assert.reachable("the finisher shot goes live");
    }
    for (const d of world.events(og.Damaged)) {
      if (d.target === k) {
        og.camera.shake(world, 0.3);
        continue;
      }
      const heavy = d.amount >= 35;
      og.camera.shake(world, heavy ? 0.45 : 0.22);
      if (heavy) must(og.camera.punch(world, 0.6));
      must(og.camera.kick(world, { x: -d.knockback.x, y: 0, z: -d.knockback.z }, heavy ? 0.12 : 0.05));
    }
    for (const _ of world.events(og.Parried)) og.camera.shake(world, 0.35);

    // Hold the two-shot while the revenant screams.
    const r = must(world.get(foe, Revenant));
    const roaring = r.action === Act.Scream && r.actionTicks > 0;
    const roarCam = world.find("cam/roar")!;
    if (roaring) {
      // The knight can already run or roll. Keep his feet clear of the lower HUD.
      const a = must(world.get(k, og.Transform)).position;
      const b = must(world.get(foe, og.Transform)).position;
      const weight = Math.min(0.4, 2.1 / Math.max(1, Math.hypot(b.x - a.x, b.z - a.z)));
      must(world.set(roarCam, og.VirtualCamera, {
        enabled: true,
        lookOffset: { x: (b.x - a.x) * weight, y: 1.35, z: (b.z - a.z) * weight },
      }));
    } else if (must(world.get(roarCam, og.VirtualCamera)).enabled) {
      must(world.set(roarCam, og.VirtualCamera, { enabled: false }));
    }

    // The killing blow: slow motion under a solo shot, then back to play.
    for (const died of world.events(og.Died)) {
      if (died.entity !== foe) continue;
      brain.solo = world.find("cam/finisher")!;
      brain.soloBlend = 0.25;
      shots.finisherTicks = FINISHER_TICKS;
      screens.setRunScale(world, 0.35);
      og.rig.setEnabled(world, k, VIEW, false);
    }
    if (shots.finisherTicks > 0 && time.dt > 0) {
      shots.finisherTicks -= 1;
      if (shots.finisherTicks === 0) {
        brain.solo = 0 as typeof brain.solo;
        screens.setRunScale(world, 1);
        og.rig.setEnabled(world, k, VIEW, true);
      }
    }

    // Lock-on holds the orbit between the knight and the revenant while he can see it.
    const orbit = must(world.get(k, og.OrbitCamera));
    const seen = !r.dead && must(world.resource(Sighted)).foeVisible;
    let target = orbit.lockTarget;
    if (og.input.isActionJustPressed(world, "lock")) target = target === 0 && seen ? foe : (0 as typeof target);
    if (target !== 0 && !seen) target = 0 as typeof target;
    if (target !== orbit.lockTarget) {
      must(world.set(k, og.OrbitCamera, { lockTarget: target }));
      if (target !== 0) {
        shots.locked += 1;
        og.assert.reachable("the camera locks on to the revenant");
      }
    }
  },
);

export function cameraFacts(world: World) {
  const shots = must(world.resource(Shots));
  const brain = must(world.resource(og.CameraBrain));
  const k = world.find("knight");
  return {
    liveShot: world.nameOf(brain.live) ?? "",
    cuts: shots.cuts,
    timeScale: must(world.resource(og.Time)).scale,
    lockedOn: k !== null && must(world.get(k, og.OrbitCamera)).lockTarget !== 0 ? 1 : 0,
  };
}
