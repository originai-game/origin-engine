import { Show, Text, packClass } from "@origingame/engine/ui";
import { HudPlate } from "./hud-plate";
import { InputGlyph } from "../../controls/input-glyph";

export interface HudHintProps {
  /** Extra classes on the ribbon, after its own. */
  class?: string;
  /** The input as the game names it (Tab, Space), on a key cap; empty is none. */
  key?: string;
  /** What it does (Target); absent leaves the words empty. */
  label?: string;
}

/**
 * Tells the player which key does what right now (Tab: Target), from a key
 * name and a label. One input hint of a HUD, a block a hint row is built from: a large key
 * cap and what it does in large display type on a HUD ribbon over the scene.
 * Read only; hidden under a touch screen, where the controls on screen say
 * it. No strings of its own.
 *
 * Also known as: key prompt, button prompt, input hint, interact prompt, control hint, press key prompt.
 */
export function HudHint(props: HudHintProps) {
  return (
    <HudPlate variant="ribbon" row class={`items-center gap-x-4 py-3 px-6 w-fit @Layout.text max-w-full pointer-coarse:hidden ${props.class ?? ""}`}>
      <Show when={props.key}>
        <InputGlyph class="max-w-4xl" keyLabel={props.key} size="lg" />
      </Show>
      <Text class={`@Layout.text ${packClass("HudHint", "label")} whitespace-nowrap truncate ${packClass("HudHint", "label-ink")}`}>{props.label}</Text>
    </HudPlate>
  );
}

export const fixtures: Record<string, Partial<HudHintProps>> = {
  default: {"key":"Tab","label":"Target"},
  interact: {"key":"E","label":"Open the chest"},
  empty: {"key":"","label":""},
  overflow: {"key":"Left Shoulder + Right Shoulder","label":"Switch the locked target to the next enemy in sight"},
};
