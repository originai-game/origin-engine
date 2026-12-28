import { defineSystem, og, type Entity, type Vector3, type World } from "@origingame/engine";
import { must } from "../lib/land.ts";

// The visitor whose eyes we see through: WASD or the left stick walks, the mouse
// or the right stick looks, Shift walks faster. `placeWalker` holds the camera
// at a fixed place instead until a movement key is pressed.
const EYE = 1.62;

export function addWalker(world: World, at: Vector3) {
  must(og.input.defineAction(world, { name: "move", kind: "axis2", bindings: [
    { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }, { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" }, { control: "pad.leftXY" },
  ] }));
  must(og.input.defineAction(world, { name: "look", kind: "axis2", bindings: [{ control: "mouse.xy" }, { control: "pad.rightXY", scale: 12 }] }));
  must(og.input.defineAction(world, { name: "hurry", bindings: [{ control: "ShiftLeft" }] }));
  const visitor = must(world.spawn({ name: "visitor", position: { x: at.x, y: at.y + 0.05, z: at.z } }));
  must(world.insert(visitor, og.Collider, { shape: "capsule", radius: 0.28, height: 1.1, offset: { x: 0, y: 0.83, z: 0 } }));
  must(world.insert(visitor, og.CharacterController, { stepHeight: 0.35, snapDistance: 0.4, maxSlope: 48 }));
  must(world.resource(og.PointerLock)).wanted = true;
  const camera = must(world.resource(og.Camera));
  camera.near = 0.12; camera.far = 12000;
  lookOut(world, visitor);
}

/** The visitor's own eyes. */
function lookOut(world: World, visitor: Entity) {
  must(world.insert(visitor, og.FirstPersonCamera, { eyeOffset: { x: 0, y: EYE, z: 0 }, lookAction: "look" }));
  must(world.resource(og.Camera)).fov = 55;
}

export function placeWalker(world: World, eye: Vector3, at: Vector3, fov: number) {
  const visitor = world.find("visitor")!;
  if (world.get(visitor, og.FirstPersonCamera).ok) must(world.remove(visitor, og.FirstPersonCamera));
  const camera = must(world.resource(og.Camera));
  camera.position = eye;
  camera.quaternion = og.transform.lookAt(eye, at);
  camera.fov = fov;
}

export const Walk = defineSystem("Walk", { reads: [og.Input], writes: [og.CharacterController, og.FirstPersonCamera, og.Camera] }, (_q, _time, world) => {
  const visitor = world.find("visitor");
  if (!visitor) return;
  const look = world.get(visitor, og.FirstPersonCamera);
  const stick = og.input.action(world, "move")?.vector ?? { x: 0, y: 0 };
  if (!look.ok && (stick.x || stick.y)) lookOut(world, visitor);
  const speed = og.input.action(world, "hurry")?.down ? 4.2 : 1.9;
  const yaw = look.ok ? look.value.yaw : 0, s = Math.sin(yaw), c = Math.cos(yaw);
  must(world.set(visitor, og.CharacterController, { move: { x: (stick.x * c - stick.y * s) * speed, y: 0, z: (-stick.x * s - stick.y * c) * speed } }));
});
