// The detective: walks relative to the camera, runs with Shift, opens doors,
// looks at things and speaks to people. While he speaks or reads, he stands.
import { bool, defineComponent, defineResource, defineSystem, f32, math, og, str, type World } from "@origingame/engine";
import { CHOICES, Case, THINGS, learn, type Who } from "./case.ts";
import { must } from "./must.ts";
import { POSTS, spawnPerson } from "./people.ts";
import { FRONT, LAYER_WORLD, type DoorSpec } from "./street.ts";

export const VIEW = "third-person-3d";
const WALK = 1.7, RUN = 3.6;

export const Swing = defineComponent("Swing", { yaw: f32(0), at: f32(0) });
/** Who he speaks to ("" nobody). src/talk.ts holds what is said. */
export const Speaking = defineResource("Speaking", { who: str(16, ""), indoors: bool(false) });

export function startPlayer(world: World, doors: readonly DoorSpec[]): void {
  must(og.rig.defineInput(world, VIEW));
  const action = (name: string, label: string, controls: string[]) => must(og.input.defineAction(world, { name, label, actionMap: "gameplay", bindings: controls.map((control) => ({ control })) }));
  action("use", "Use", ["KeyE", "pad.x"]);
  CHOICES.forEach((name, i) => action(name, `Question ${i + 1}`, [`Digit${i + 1}`]));
  action("run", "Run", ["ShiftLeft", "pad.leftStick"]);
  for (const d of doors) must(world.insert(d.entity, Swing, { yaw: d.yaw }));
  for (const name of Object.keys(THINGS)) must(world.insert(world.find(name)!, og.Interactable, {}));

  const e = spawnPerson(world, "detective", { x: 7.4, y: 0.02, z: 1.6 }, -Math.PI / 2);
  must(world.insert(e, og.CharacterController, { mass: 78, stepHeight: 0.24, snapDistance: 0.25 }));
  must(world.insert(e, og.Interactor, { action: "use", range: 2.1, cone: 1.1, aimMode: "entity", rule: "nearest", eye: { x: 0, y: 1.1, z: 0 }, sight: true, sightMask: LAYER_WORLD }));
  must(og.rig.attach(world, e, { view: VIEW, fov: 52, distance: 3.1, polar: 1.42, azimuth: Math.PI / 2 - 0.25, shoulder: { x: 0.5, y: 0.05 }, eyeHeight: 1.5 }));
  must(world.set(e, og.OrbitCamera, { minDistance: 1.4, maxDistance: 4.2, minPolarAngle: 0.8, maxPolarAngle: 1.8, smoothTime: 0.08, collide: true, radius: 0.18, recoverTime: 0.45, collisionMask: LAYER_WORLD, hideWithin: 0.45 }));
  must(world.resource(og.Camera)).near = 0.05;
}

export const Player = defineSystem(
  "Player",
  {
    reads: [og.Input, og.OrbitCamera, og.Interacted, og.Interactable],
    writes: [og.Transform, og.CharacterController, og.AnimationGraph, og.PointerLock, Speaking, Case, og.Interactor, og.LensRain],
    after: ["og.interact"],
    state: "session",
    value: "playing",
  },
  (_q, time, world) => {
    const me = world.find("detective");
    if (me === null) return;
    const speaking = must(world.resource(Speaking));
    og.rig.pointerLock(world, VIEW, speaking.who !== "");
    const t = must(world.get(me, og.Transform));
    const body = must(world.get(me, og.CharacterController));

    for (const { target } of world.events(og.Interacted)) {
      const name = Object.keys(THINGS).find((n) => world.find(n) === target);
      if (name) learn(world, THINGS[name]!);
      const who = (Object.keys(POSTS) as Who[]).find((n) => world.find(n) === target);
      if (who && !speaking.who) speaking.who = who;
    }
    must(world.set(me, og.Interactor, { range: speaking.who ? 0 : 2.1 }));

    let dir = { x: 0, y: 0, z: 0 };
    let facing = -1000;
    if (speaking.who) {
      const other = must(world.get(world.find(speaking.who)!, og.Transform)).position;
      facing = math.atan2(other.x - t.position.x, other.z - t.position.z);
    } else {
      dir = og.rig.move(world, me, VIEW);
      if (dir.x * dir.x + dir.z * dir.z > 0.02) facing = math.atan2(dir.x, dir.z);
    }
    const pace = og.input.isActionDown(world, "run") ? RUN : WALK;
    // He gathers way and loses it over a few steps.
    const ease = 1 - math.exp(-9 * time.scaledDt);
    const v = body.move;
    must(world.set(me, og.CharacterController, { move: { x: v.x + (dir.x * pace - v.x) * ease, y: 0, z: v.z + (dir.z * pace - v.z) * ease } }));
    if (facing > -1000) must(world.set(me, og.Transform, { quaternion: turn(t.quaternion, facing, 9 * time.scaledDt) }));
    const speed = math.sqrt(body.velocity.x ** 2 + body.velocity.z ** 2);
    must(og.anim.setParams(world, me, { speed: speed < 0.05 ? 0 : speed }));

    const indoors = Math.abs(t.position.z) > FRONT + 0.2;
    if (indoors) must(world.resource(Case)).entered = true;
    speaking.indoors = indoors;
    // The street's drops do not follow the view inside.
    must(world.resource(og.LensRain)).enabled = !indoors;

    // The one spoken to turns to him, and back when he leaves.
    for (const [who, post] of Object.entries(POSTS) as [Who, (typeof POSTS)[Who]][]) {
      const e = world.find(who);
      if (e === null) continue;
      const at = must(world.get(e, og.Transform));
      const want = speaking.who === who ? math.atan2(t.position.x - at.position.x, t.position.z - at.position.z) : post.heading;
      must(world.set(e, og.Transform, { quaternion: turn(at.quaternion, want, 4 * time.scaledDt) }));
    }
  },
);

function turn(q: { x: number; y: number; z: number; w: number }, heading: number, amount: number) {
  const now = og.transform.heading(q);
  let d = (heading - now) % (2 * Math.PI);
  if (d > Math.PI) d -= 2 * Math.PI;
  if (d < -Math.PI) d += 2 * Math.PI;
  return og.transform.fromHeading(now + d * Math.min(1, amount));
}

/** The leaves follow their og.Door, away from the street. */
export const Doors = defineSystem("Doors", { reads: [og.Door], writes: [Swing, og.Transform], after: ["og.interact"] }, (_q, time, world) => {
  for (const shop of ["pawn", "pharmacy", "noodle"]) {
    const e = world.find(`door/${shop}`);
    if (e === null) continue;
    const s = must(world.get(e, Swing));
    const want = must(world.get(e, og.Door)).open ? 1 : 0;
    if (s.at === want) continue;
    const at = want > s.at ? Math.min(want, s.at + time.scaledDt / 0.7) : Math.max(want, s.at - time.scaledDt / 0.7);
    must(world.set(e, Swing, { at }));
    must(world.set(e, og.Transform, { quaternion: og.transform.fromHeading(s.yaw + at * at * (3 - 2 * at) * 1.75) }));
  }
});
