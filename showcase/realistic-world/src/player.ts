// The walker: a first-person character on the island's ground, who wades
// and swims in its water and parts the grass as they pass.
import { og, defineSystem, math, type Entity, type World } from "@origingame/engine";
import { must } from "./must.ts";

export const WALK = 3.4;
export const RUN = 7.5;
/** Where a new game starts: a beach of the south-western bay, facing the massif. */
export const START = { x: -616, z: 568, yaw: -1.0 };

export function definePlayerInput(world: World) {
  must(og.input.defineAction(world, { name: "move", label: "Move", kind: "axis2", bindings: [
    { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }, { control: "pad.leftXY" },
  ] }));
  must(og.input.defineAction(world, { name: "look", label: "Look", kind: "axis2", bindings: [
    { control: "mouse.xy", scale: 1 }, { control: "pad.rightXY", scale: 12 },
    { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", scale: 10 },
  ] }));
  must(og.input.defineAction(world, { name: "run", label: "Run", kind: "button", bindings: [{ control: "ShiftLeft" }, { control: "pad.leftStick" }] }));
  must(og.input.defineAction(world, { name: "jump", label: "Jump", kind: "button", bindings: [{ control: "Space" }, { control: "pad.a" }] }));
}

export function spawnPlayer(world: World, at: { x: number; y: number; z: number }, yaw: number): Entity {
  const player = must(world.spawn({ name: "player", position: at }));
  must(world.insert(player, og.Collider, { shape: "capsule", radius: 0.32, height: 1.1, offset: { x: 0, y: 0.87, z: 0 } }));
  must(world.insert(player, og.CharacterController, { maxSlope: 48, stepHeight: 0.45, snapDistance: 0.4, jumpSpeed: 5, waterSpeed: 0.55 }));
  must(world.insert(player, og.Buoyancy, { waterDensity: 1.1 }));
  must(world.insert(player, og.CoverPusher, { radius: 0.45, height: 1.7, strength: 0.8 }));
  must(world.insert(player, og.FirstPersonCamera, { ...FIRST_PERSON, yaw }));
  return player;
}

/** The walker's eyes (an aerial view lifts them off; src/views.ts). */
export const FIRST_PERSON = {
  eyeOffset: { x: 0, y: 1.65, z: 0 }, lookAction: "look", pitch: 0, minPitch: -1.35, maxPitch: 1.35, sensitivity: 0.0028,
} as const;

/** WASD moves along the camera's heading; Shift runs; Space jumps (and strokes up in water). */
export const Walk = defineSystem("Walk", {
  reads: [og.FirstPersonCamera], writes: [og.CharacterController, og.PointerLock],
}, (_q, _time, world) => {
  const player = world.find("player");
  if (player === null) return;
  // Looking from the air (src/views.ts AERIALS): the walker stands still.
  const eyes = world.get(player, og.FirstPersonCamera);
  if (!eyes.ok) return;
  const fp = eyes.value;
  const m = og.input.actionVector(world, "move");
  const speed = og.input.actionValue(world, "run") > 0.5 ? RUN : WALK;
  const sy = math.sin(fp.yaw), cy = math.cos(fp.yaw);
  let x = cy * m.x - sy * m.y, z = -sy * m.x - cy * m.y;
  const len = math.sqrt(x * x + z * z);
  if (len > 1) { x /= len; z /= len; }
  const jump = og.input.actionValue(world, "jump") > 0.5;
  must(world.set(player, og.CharacterController, { move: { x: x * speed, y: jump ? speed : 0, z: z * speed }, jump }));
  const lock = world.resource(og.PointerLock);
  if (lock.ok && !lock.value.wanted && og.input.device(world) !== "touch") lock.value.wanted = true;
});
