import { Show, Text, View, packClass } from "@origingame/engine/ui";
import { InputGlyph } from "../../controls/input-glyph";

export interface HudHintProps {
  class?: string;
  /** The input as the game names it (Tab, Space), on a key cap; empty is none. */
  key?: string;
  /** What it does (Target), in small tracked capitals. */
  label?: string;
}

/**
 * One input hint of a HUD, a block a hint row is built from: a key cap
 * and what it does in small tracked capitals. Read only; hidden under a
 * touch screen, where the controls on screen say it. No strings of its
 * own; the svelte file carries none either.
 */
export function HudHint(props: HudHintProps) {
  return (
    <View class={`flex-row items-center gap-1 w-fit @Layout.text max-w-full pointer-coarse:hidden ${props.class ?? ""}`}>
      <Show when={props.key}>
        <InputGlyph class="max-w-4xl" keyLabel={props.key} size="sm" />
      </Show>
      <Text class={`@Layout.text ${packClass("HudHint", "label")} whitespace-nowrap truncate ${packClass("Plate", "frame")} ${packClass("Plate", "frame", "tag")} ${packClass("HudHint", "label-ink")}`}>{props.label}</Text>
    </View>
  );
}

export const fixtures: Record<string, Partial<HudHintProps>> = {
  default: {"key":"Tab","label":"Target"},
  empty: {"key":"","label":""},
  overflow: {"key":"Left Shoulder + Right Shoulder","label":"Switch the locked target to the next enemy in sight"},
};
