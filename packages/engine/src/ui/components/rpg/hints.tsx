import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, packClass, Show, Text, View, t } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgHintsProps {
  /** Classes after its own on the row (a placement, a width). */
  class?: string;
  /** The inputs worth a reminder, keyed rows of { id, key, label }: key the input as the game names it (Tab, Space) on a key cap, empty for no cap; label what it does (Target). Under a touch screen the hints are hidden: the controls on screen say it. */
  hints?: ReadonlyArray<{ id: string; key: string; label: string }>;
}

/**
 * Reminds the player which input does what (Tab Target, Space Dodge), from
 * one row per hint. Input hints at the screen's foot: a row of key caps,
 * each with what it does in small tracked capitals. The row only spaces
 * them; a game lays a hint out anywhere else itself. Read only; hidden
 * under a touch screen.
 *
 * Also known as: control hints, key hints, button prompts, input legend, controls bar, keybind hints.
 */
export function RpgHints(props: RpgHintsProps) {
  const dock = useDockedHudSlot();
  return (
    <View
      class={`group/dock-rpg-hints @Layout.content flex-row flex-wrap justify-end max-w-full gap-x-4 gap-y-1 pointer-coarse:hidden ${packClass("Hint", "bar")} ${props.class ?? ""}`}
      role="list"
      label={t("rpg.hints.name")} data-compact={dock?.().compact}
    >
      <For each={props.hints ?? []} key={(h) => h.id}>
        {(h) => (
        <View class={`@Layout.text max-w-full ${packClass("Hint", "item")}`} role="listitem">
          <Show when={h().key}>
            <Text
              class={`min-w-md max-w-xxl ${packClass("RpgHints", "key")} text-center whitespace-nowrap overflow-hidden text-ellipsis ${packClass("InputGlyph", "key")}`}
            >
              {h().key}
            </Text>
          </Show>
          <Text
            class={`@Layout.text ${packClass("RpgHints", "label")} whitespace-nowrap overflow-hidden text-ellipsis`}
          >
            {h().label}
          </Text>
        </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgHintsProps>> = {
  default: {"hints":[{"id":"target","key":"Tab","label":"Target"},{"id":"dodge","key":"Space","label":"Dodge"}]},
  overflow: {"hints":[{"id":"a","key":"Left Shoulder + Right Shoulder","label":"Switch the locked target to the next enemy in sight"},{"id":"b","key":"B","label":"Dodge"}]},
};
