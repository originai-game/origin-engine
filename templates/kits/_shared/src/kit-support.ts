import { og } from "@origingame/engine";
import type { World, Entity, Result } from "@origingame/engine";

export function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}
export const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
export const hud = (world: World) => og.ui.scope(world, "kit").writable("status", "");
export const position = (world: World, e: Entity) => must(world.get(e, og.Transform)).position;
export function move(world: World, e: Entity, x: number, y: number) {
  must(world.set(e, og.Transform, { position: { x, y, z: 0 } }));
}
export function rect(world: World, name: string, x: number, y: number, width: number, height: number, color: { r: number; g: number; b: number }) {
  const e = must(world.spawn({ name, position: { x, y, z: 0 } }));
  must(world.insert(e, og.Sprite, { width, height, color }));
  return e;
}
export function setup(world: World) {
  // project.ts starts the checked project-owned stage and its backdrop prefab.
  const camera = must(world.resource(og.Camera));
  camera.orthographic = true;
  camera.height = 14;
  camera.position = { x: 0, y: 0, z: 20 };
  camera.background = { r: 0.025, g: 0.035, b: 0.055 };
  for (const [name, control] of [["left", "KeyA"], ["right", "KeyD"], ["up", "KeyW"], ["down", "KeyS"], ["act", "Space"], ["interact", "KeyE"]]) {
    must(og.input.defineAction(world, { name: `kit.${name}`, label: `Kit ${name}`, bindings: [{ control: control! }] }));
  }
}
export const held = (world: World, name: string) => og.input.actionValue(world, `kit.${name}`);
export const pressed = (world: World, name: string) => og.input.isActionJustPressed(world, `kit.${name}`);
export function sound(world: World) {
  // Presentation feedback only: no entity or voice survives a world restore.
  must(og.audio.playFeedback(world, must(og.load.sound(world, "base/kit/action"))));
}
export const cyan = { r: 0.15, g: 0.8, b: 0.95 };
export const red = { r: 0.95, g: 0.25, b: 0.3 };
export const gold = { r: 1, g: 0.75, b: 0.2 };
