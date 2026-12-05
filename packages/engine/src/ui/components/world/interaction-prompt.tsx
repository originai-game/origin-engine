import type { Entity } from "@origingame/engine";
import { packClass, useViewport, type UiEvent } from "@origingame/engine/ui";
import { PromptRenderer } from "./prompt-renderer";
import "./world.en.strings.ts";

export interface InteractionPromptProps {
  /** Entity bits the prompt follows; zero uses the world point in at. Default 0. */
  entity?: number;
  /** World point, x y z, in world units; a missing or unreadable part is 0. Default "0 0 0". */
  at?: string;
  /** World units above the entity or point the prompt stands. Default 0. */
  height?: number;
  /** Device-adaptive action; used when key is empty. */
  action?: string;
  /** The key cap's words (E, F, Left Shoulder); over 3 characters it is a wide cap. Empty uses action. */
  key?: string;
  /** Draws the key as a gamepad face button (a round cap); a key over 3 characters stays a wide cap. Default false. */
  pad?: boolean;
  /** What pressing does (Open, Talk, Hold · Revive); empty draws nothing at all. */
  verb: string;
  /** The object's name under the verb; empty omits it. */
  name?: string;
  /** The key is held down: the cap lights. A hold of 1 or more lights it too. Default false. */
  pressed?: boolean;
  /** Game-owned hold progress, 0..1; negative hides the ring. */
  hold?: number;
  /** The interaction is unavailable: the cap greys and the reason shows. Default false. */
  disabled?: boolean;
  /** Why it is unavailable, shown with a lock while disabled; empty omits it. */
  reason?: string;
  /** Hidden beyond this distance from the camera, in world units; zero or omitted is unlimited. */
  maxDistance?: number;
  /** Distance in world units at which it draws at its own size (nearer is larger, farther smaller); zero or omitted turns distance scaling off. */
  scaleAt?: number;
  /** Smallest distance scale when `scaleAt` is set. Default 0.5. */
  scaleMin?: number;
  /** Largest distance scale when `scaleAt` is set. Default 1.5. */
  scaleMax?: number;
  /** Behind a mesh: fade draws it faint, hide hides it, none (default) leaves it. */
  occlusion?: "fade" | "hide" | "none";
  /** Keep the whole prompt inside the device safe area; false lets it leave the screen. Default true. */
  clamp?: boolean;
  /** Fires when the player taps or clicks the prompt, with the press event; when omitted, the prompt is not pressable. Disabled prompts ignore presses. */
  onPress?: (e: UiEvent) => void;
  /** Caller classes, applied last to the root. */
  class?: string;
}

function parsePoint(at?: string): [number, number, number] {
  const parts = (at ?? "0 0 0").trim().split(/\s+/).map(Number);
  return [Number.isFinite(parts[0]) ? parts[0]! : 0, Number.isFinite(parts[1]) ? parts[1]! : 0, Number.isFinite(parts[2]) ? parts[2]! : 0];
}

/**
 * Tells the player they can interact with something in the world and how:
 * the key or button, the `verb` and the object's `name`, with a hold ring and
 * why it is unavailable. An anchored prompt with device glyph, object name,
 * hold ring and disabled reason.
 *
 * Also known as: interact prompt, press e prompt, use prompt, button prompt, context prompt, action prompt, hold to interact.
 */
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
