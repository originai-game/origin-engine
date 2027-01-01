// What a `Hud` puts under the thumbs by itself: the actions the game defined
// that a finger has no other way to give.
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

/** A button a thumb holds: an action, and which way it drives one that goes two ways. */
export interface ThumbButton {
  action: string;
  label: string;
  value?: number | undefined;
  /** Shown with the label of one of a pair: which way it goes. */
  way?: string | undefined;
}

/** What the live actions ask of the thumbs, in the order they were defined. */
export interface ThumbNeeds {
  buttons: ThumbButton[];
  /** The first two-axis action on keys that the mouse's movement does not drive. */
  move: string | undefined;
  /** The first two-axis action on the mouse's movement. */
  look: string | undefined;
}

/** Keys no player is told of: what they do is the developer's. */
const DEVELOPERS = /^(F\d+|Backquote)$/;
/** What a mouse gives by moving or turning its wheel, which no button stands for. */
const MOTION = /^(mouse\.[xy]|wheel\.)/;
/** Keys that lie under or behind the other of their pair: an axis that goes up and down. */
const UNDER = /^(KeyS|ArrowDown|PageDown)$/;

export function thumbNeeds(world: World): ThumbNeeds {
  const live = og.input.actionMaps(world);
  const needs: ThumbNeeds = { buttons: [], move: undefined, look: undefined };
  const key = (c = "") => c !== "" && !c.startsWith("pad.") && !DEVELOPERS.test(c);
  const press = (c = "") => key(c) && !MOTION.test(c);
  for (const a of og.input.actions(world)) {
    if (a.locked || a.actionMap === "ui" || (live.length > 0 && !live.includes(a.actionMap))) continue;
    const controls = a.defaults.flatMap((b) => b.control || []);
    if (controls.includes("touch")) continue;
    if (a.kind === "axis2") {
      // A camera is turned by the arrows too.
      if (controls.includes("mouse.xy")) needs.look ??= a.name;
      else if (a.defaults.some((b) => [b.up, b.down, b.left, b.right].some((c) => press(c)))) needs.move ??= a.name;
    } else if (a.kind === "axis") {
      const pair = a.defaults.find((b) => press(b.negative) && press(b.positive));
      if (pair) {
        const [less, more] = UNDER.test(pair.negative ?? "") ? ["\u2193", "\u2191"] : ["\u2190", "\u2192"];
        needs.buttons.push({ action: a.name, label: a.label, value: -1, way: less }, { action: a.name, label: a.label, value: 1, way: more });
      } else if (controls.some((c) => press(c))) needs.buttons.push({ action: a.name, label: a.label });
    } else if (controls.length === 0 || controls.some((c) => key(c))) needs.buttons.push({ action: a.name, label: a.label });
  }
  return needs;
}
