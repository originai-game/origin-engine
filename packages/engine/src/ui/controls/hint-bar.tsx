import { For, Show, Text, View, packClass, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";

/** One hint: an input action's glyph and the words for what it does here. */
export interface HintEntry {
  /** The input action whose binding it shows (confirm, back, tabNext, details); left out on a hint only a pointer presses (Revert). */
  action?: string | undefined;
  /** What it does here (Select, Apply). */
  label: string;
  /** Makes the hint a button a mouse or finger presses, doing what its action does (the screen answers the action itself); called with the press event. Without it the hint is words only, and hidden on touch. */
  onPress?: ((e: UiEvent) => void) | undefined;
}

export interface HintBarProps {
  /** The hints, in order. */
  hints: ReadonlyArray<HintEntry>;
  /** Set as a screen's legend along its footer band (`HintBar.stage`), not on the bar's own plate. Default false. */
  stage?: boolean | undefined;
  /** Classes after its own (its placement). */
  class?: string | undefined;
}

/**
 * Tells the player which input does what on this screen, given a list of input actions and the words for each (A Select · B Back).
 * The footer of input hints a full-screen built-in shows (A Select · B
 * Back), dressed by `HintBar.frame` and `Hint.item`. A hint with `onPress`
 * is also a button (`HintBar.action`: the same at rest, lit while hovered
 * or pressed) for a mouse or a finger alone: the keys and a pad have the
 * action itself, so it is no stop of theirs. On touch only those stay, without their glyph; a bar with
 * none hides.
 *
 * Also known as: button prompts, control hints, input prompts, legend, key hints, footer hints, controls bar.
 */
export function HintBar(props: HintBarProps) {
  const pressable = () => props.hints.some((h) => h.onPress);
  return (
    <View class={`pointer-events-none ${pressable() ? "" : "pointer-coarse:hidden"} ${props.stage ? packClass("HintBar", "stage") : `${packClass("Hint", "bar")} ${packClass("HintBar", "frame")}`} ${props.class ?? ""}`}>
      <For each={props.hints}>
        {(h) => (
          <Show
            when={h().onPress}
            fallback={
              <View class={`pointer-coarse:hidden ${packClass("Hint", "item")}`}>
                <Show when={h().action}>
                  <InputGlyph action={h().action} size="lg" />
                </Show>
                <Text class="whitespace-nowrap">{h().label}</Text>
              </View>
            }
          >
            <View
              role="button"
              tabIndex={-1}
              label={h().label}
              class={`pointer-events-auto ${packClass("Hint", "item")} ${packClass("HintBar", "action")}`}
              onPress={(e) => h().onPress?.(e)}
            >
              <Show when={h().action}>
                <InputGlyph class="pointer-coarse:hidden" action={h().action} size="lg" />
              </Show>
              <Text class="whitespace-nowrap">{h().label}</Text>
            </View>
          </Show>
        )}
      </For>
    </View>
  );
}

const press = () => {};

/** The gallery mounts it inside a panel: a window's foot band, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<HintBarProps>> = {
  default: { hints: [{ action: "confirm", label: "Select" }, { action: "back", label: "Back" }] },
  pressable: {
    hints: [
      { action: "confirm", label: "Select" },
      { action: "details", label: "Apply", onPress: press },
      { label: "Revert", onPress: press },
      { action: "back", label: "Back" },
    ],
  },
};
