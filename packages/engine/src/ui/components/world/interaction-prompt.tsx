import type { Entity } from "@origingame/engine";
import { packClass, useViewport, type UiEvent } from "@origingame/engine/ui";
import { PromptRenderer } from "./prompt-renderer";
import "./world.en.strings.ts";

export interface InteractionPromptProps {
  /** Entity bits; zero uses the world point in at. */
  entity?: number;
  /** World point, x y z. */
  at?: string;
  height?: number;
  /** Device-adaptive action; used when key is empty. */
  action?: string;
  key?: string;
  pad?: boolean;
  verb: string;
  name?: string;
  pressed?: boolean;
  /** Game-owned hold progress, 0..1; negative hides the ring. */
  hold?: number;
  disabled?: boolean;
  reason?: string;
  maxDistance?: number;
  scaleAt?: number;
  scaleMin?: number;
  scaleMax?: number;
  occlusion?: "fade" | "hide" | "none";
  /** Keep the whole prompt inside the device safe area; false lets it leave the screen. */
  clamp?: boolean;
  onPress?: (e: UiEvent) => void;
  class?: string;
}

function parsePoint(at?: string): [number, number, number] {
  const parts = (at ?? "0 0 0").trim().split(/\s+/).map(Number);
  return [Number.isFinite(parts[0]) ? parts[0]! : 0, Number.isFinite(parts[1]) ? parts[1]! : 0, Number.isFinite(parts[2]) ? parts[2]! : 0];
}

/** An anchored prompt with device glyph, object name, hold ring and disabled reason. */
export function InteractionPrompt(props: InteractionPromptProps) {
  const viewport = useViewport();
  // The shared anchor accepts one symmetric margin. Preserve its 24px
  // default gutter and include every unsafe device edge in that bound.
  const margin = () => Math.max(24, ...Object.values(viewport().safeArea));
  return <PromptRenderer world text={props.verb} name={props.name} keyLabel={props.key} action={props.action}
    pad={props.pad} pressed={props.pressed} progress={props.hold} disabled={props.disabled} reason={props.reason}
    root={{ anchor: props.entity ? props.entity as Entity : parsePoint(props.at), lift: [0, props.height ?? 0, 0],
      clamp: props.clamp === false ? "none" : "edge", clampMargin: margin(),
      style: props.clamp === false ? undefined : { maxWidth: `${Math.max(0, viewport().width - margin() * 2)}px` },
      declutter: "stack", priority: 1, maxDistance: props.maxDistance, scaleAt: props.scaleAt,
      scaleMin: props.scaleMin, scaleMax: props.scaleMax, occlusion: props.occlusion, onPress: props.onPress }}
    class={`-translate-x-1/2 -translate-y-full ${packClass("InteractionPrompt", "root")} ${props.class ?? ""}`} />;
}

export const fixtures: Record<string, Partial<InteractionPromptProps>> = {
  default: {"entity":0,"at":"0 0 0","height":1.2,"action":"","key":"E","pad":false,"verb":"Open","name":"Gilded Chest","pressed":false,"hold":-1,"disabled":false,"reason":"","maxDistance":6},
  pressed: {"pressed":true},
  hold: {"key":"F","verb":"Hold · Revive","name":"Brannoch","pressed":true,"hold":0.45},
  done: {"key":"F","verb":"Revive","name":"Brannoch","hold":1},
  disabled: {"verb":"Open","name":"Iron Door","disabled":true,"reason":"Needs the Warden’s key"},
  gamepad: {"key":"A","pad":true,"verb":"Talk","name":"Mira Ashgrove"},
  action: {"action":"interact","key":""},
  overflow: {"key":"Left Shoulder","verb":"Pick up and equip","name":"Blade of the Ninefold King’s Last Oath, Reforged in Ember"},
};
