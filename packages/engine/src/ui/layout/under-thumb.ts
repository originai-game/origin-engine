// What a `Hud` puts under the thumb by itself: the actions the game defined
// that a finger has no other way to press.
import { og, type World } from "@origingame/engine";
import { createContext } from "@origingame/engine/ui";
import type { AbilitySlotProps } from "../controls/ability-slot";

/** The thumb's corner and the two arcs round it: what a hand reaches without letting go of the phone. */
export const THUMB_MOST = 8;

/** A `Hud` that lays out the thumb's actions itself, to the sockets drawn in its places. */
export interface UnderThumb {
  /** Whether `action` has its button under the thumb now: its socket stands there and not in its place. */
  has(action: string): boolean;
  /** A socket drawn in the HUD, which its action's button is drawn as; answers how to take it back. */
  socket(action: string, props: AbilitySlotProps): () => void;
}

export const UnderThumbContext = createContext<UnderThumb | null>(null);

/** Keys no player is told of: what they do is the developer's. */
const DEVELOPERS = /^(F\d+|Backquote)$/;

/** The button actions live now that have a key and no touch, in the order they were defined, with their labels. */
export function keyedActions(world: World): { action: string; label: string }[] {
  const live = og.input.actionMaps(world);
  return og.input.actions(world).filter((a) => {
    if (a.kind !== "button" || a.locked || a.actionMap === "ui" || (live.length > 0 && !live.includes(a.actionMap))) return false;
    const controls = a.defaults.flatMap((b) => b.control || []);
    return !controls.includes("touch") && (controls.length === 0 || controls.some((c) => !c.startsWith("pad.") && !DEVELOPERS.test(c)));
  }).map((a) => ({ action: a.name, label: a.label }));
}
