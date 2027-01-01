// What the live actions ask of a phone's player, for whom a key is no way to
// do them: `og inspect ui` holds the controls on the screen against it.
import { og, type World } from "@origingame/engine";
import { PAUSE_ACTION } from "./screen-stack";

/** An action a phone's player needs a control for. */
export interface TouchNeed {
  action: string;
  /** What would give it: a button held or pressed, a pair of them (`value` -1 and 1), a stick, or a drag of the camera. */
  by: "button" | "pair" | "stick" | "look";
}

/** Keys no player is told of: what they do is the developer's. */
const DEVELOPERS = /^(F\d+|Backquote)$/;
/** What a mouse gives by moving or turning its wheel. */
const MOTION = /^(mouse\.[xy]|wheel\.)/;

/** The live actions with a key or a mouse button and no touch of their own, in the order they were defined. */
export function touchNeeds(world: World): TouchNeed[] {
  const live = og.input.actionMaps(world);
  const key = (c = "") => c !== "" && !c.startsWith("pad.") && !DEVELOPERS.test(c);
  const press = (c = "") => key(c) && !MOTION.test(c);
  return og.input.actions(world).flatMap((a): TouchNeed[] => {
    if ((a.locked && a.name !== PAUSE_ACTION) || a.actionMap === "ui" || (live.length > 0 && !live.includes(a.actionMap))) return [];
    const controls = a.defaults.flatMap((b) => b.control || []);
    if (controls.includes("touch")) return [];
    const need = (by: TouchNeed["by"]) => [{ action: a.name, by }];
    if (a.kind === "axis2") {
      // A camera is turned by the arrows too.
      if (controls.includes("mouse.xy")) return need("look");
      return a.defaults.some((b) => [b.up, b.down, b.left, b.right].some((c) => press(c))) ? need("stick") : [];
    }
    if (a.kind === "axis" && a.defaults.some((b) => press(b.negative) && press(b.positive))) return need("pair");
    if (a.kind === "axis") return controls.some((c) => press(c)) ? need("button") : [];
    return controls.length === 0 || controls.some((c) => key(c)) ? need("button") : [];
  });
}
