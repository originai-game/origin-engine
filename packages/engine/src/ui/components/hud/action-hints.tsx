import { For, Show, Text, View, createSignal, packClass, t, type UiEvent } from "@origingame/engine/ui";
import "./action-hints.en.strings.ts";
import { Button } from "../../controls/button";

export interface ActionHintsProps {
  /** Extra classes on the bar, after its own. */
  class?: string;
  /** The hints, a keyed collection of { action, hint, hold }: action the og-input action whose glyph its cap shows on the device used last, hint what it does (Buy), hold true when it fires on a hold (its fill grows while the action or a press holds it). Default empty: no hints. */
  hints?: ReadonlyArray<{ action: string; hint: string; hold?: boolean }>;
  /** What a screen reader calls the bar; empty is Actions. */
  label?: string;
  /** Fires when a press hint (hold not true) is pressed, with its action. */
  onPress?: (e: UiEvent, action: string) => void;
  /** Fires when a hold hint's hold completes after 0.8 s, with its action; the hold hint's fill runs while it holds. */
  onHold?: (e: UiEvent, action: string) => void;
}

/**
 * Tells the player which inputs do what right now (Buy, Back, hold to Sell
 * all), from a list of actions and hints; reports a press or a completed
 * hold. A bar of input hints: each a key cap showing its action's binding glyph
 * and what it does, one that fires on a hold keeping the hold and running
 * its fill as it holds.
 *
 * Also known as: button prompts, input prompts, control hints, key hints, button legend, footer hints, contextual prompts.
 */
export function ActionHints(props: ActionHintsProps) {
  return (
    <View class={`flex-row flex-wrap items-center justify-end gap-4 pointer-coarse:justify-center pointer-coarse:gap-2 ${props.class ?? ""}`} role="toolbar" label={props.label || t("component.action-hints.name")}>
      <For each={props.hints ?? []} key={(h) => h.action}>
        {(h) => (
          <View class="flex-col max-w-full">
            <HintRow
              hold={h().hold === true}
              hint={h().hint}
              action={h().action}
              onPress={props.onPress}
              onHold={props.onHold}
            />
          </View>
        )}
      </For>
    </View>
  );
}

/** One hint row: a press hint or a hold one, each its own button. */
function HintRow(props: { hold?: boolean | undefined; hint: string; action: string; onPress?: ((e: UiEvent, action: string) => void) | undefined; onHold?: ((e: UiEvent, action: string) => void) | undefined }) {
  const progress = createSignal(0);
  const held = () => progress() > 0;
  return (
    <Button
      variant="ghost"
      class={`relative flex-row items-center gap-2 min-h-control max-w-full py-0.5 px-2.5 overflow-hidden ${packClass("ActionHints", "hint")} pointer-coarse:min-h-control pointer-coarse:px-3`}
      label={props.hint}
      hold={props.hold ? 0.8 : undefined}
      onHold={props.hold ? (e: UiEvent) => progress.set(e.value === "0" ? 0 : Math.min(Number(e.value), 1)) : undefined}
      onPress={(e) => {
        progress.set(0);
        (props.hold ? props.onHold : props.onPress)?.(e, props.action);
      }}
      data-action={props.action}
    >
      <Text class={`@Layout.content ${packClass("ActionHints", "glyph")}`} glyph={props.action} />
      <Text class={`@Layout.text text-start ${packClass("ActionHints", "label")} whitespace-nowrap truncate`}>{props.hint}</Text>
      <Show when={held()}>
        <View class={`absolute bottom-0 start-0 h-line-thick ${packClass("ActionHints", "hold")}`} style={{ width: `${progress() * 100}%` }} />
      </Show>
    </Button>
  );
}

export const fixtures: Record<string, Partial<ActionHintsProps>> = {
  default: {"label":"","hints":[{"action":"confirm","hint":"Buy","hold":false},{"action":"back","hint":"Back","hold":false},{"action":"details","hint":"Sell all","hold":true}]},
};
