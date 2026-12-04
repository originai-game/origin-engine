import { og, type World } from "@origingame/engine";
import { must } from "../kit-support.ts";

export interface RigBinding {
  readonly control?: string;
  readonly up?: string;
  readonly down?: string;
  readonly left?: string;
  readonly right?: string;
  readonly scale?: number;
  readonly invertY?: boolean;
  readonly deadzone?: number;
}

export interface RigActionSpec {
  readonly name: string;
  readonly label: string;
  readonly kind?: "button" | "axis" | "axis2";
  readonly bindings: readonly RigBinding[];
  readonly bufferTicks?: number;
  readonly actionMap?: string;
}

export function registerRigInput(world: World, extra: readonly RigActionSpec[] = []) {
  must(og.input.defineAction(world, {
    name: "kit.move",
    label: "Move",
    kind: "axis2",
    bindings: [
      { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" },
      { control: "pad.leftXY" },
      { control: "pad.dpad" },
    ],
  }));
  // Up-positive look vector across mouse.xy (-movementY), pad.rightXY, arrows,
  // and touch lookPad: OrbitCamera adds look.y to polar (eye.y = target + d*cos(polar),
  // so camFwd.y = -cos(polar) tilts upward), matching FirstPersonCamera's pitch += look.y.
  must(og.input.defineAction(world, {
    name: "kit.look",
    label: "Camera Look",
    kind: "axis2",
    bindings: [
      { control: "mouse.xy", scale: 1 },
      { control: "pad.rightXY", scale: 12 },
      { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", scale: 10 },
    ],
  }));
  for (const spec of extra) {
    must(og.input.defineAction(world, {
      name: spec.name,
      label: spec.label,
      kind: spec.kind ?? "button",
      bindings: [...spec.bindings],
      ...(spec.bufferTicks !== undefined ? { bufferTicks: spec.bufferTicks } : {}),
      ...(spec.actionMap !== undefined ? { actionMap: spec.actionMap } : {}),
    }));
  }
}

export function readMove(world: World) {
  return og.input.actionVector(world, "kit.move");
}

export function readLook(world: World) {
  return og.input.actionVector(world, "kit.look");
}

export const actionHeld = (world: World, name: string) => og.input.actionValue(world, name) > 0.5;
export const actionPressed = (world: World, name: string) => og.input.isActionJustPressed(world, name);
export const actionConsume = (world: World, name: string) => og.input.consume(world, name);
