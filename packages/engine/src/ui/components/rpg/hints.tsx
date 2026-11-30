import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, packClass, Show, Text, View, t } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgHintsProps {
  class?: string;
  /** The inputs worth a reminder, keyed rows of { id, key, label }: key the input as the game names it (Tab, Space) on a key cap, label what it does (Target). Under a touch screen the hints are hidden: the controls on screen say it. */
  hints?: ReadonlyArray<{ id: string; key: string; label: string }>;
}

/**
 * Input hints at the screen's foot: a row of key caps, each with what it
 * does in small tracked capitals. The row only spaces them; a game lays
 * a hint out anywhere else itself. Read only; hidden under a touch
 * screen.
 */
export function RpgHints(props: RpgHintsProps) {
  const dock = useDockedHudSlot();
  return (
    <View
      class={`group/dock-rpg-hints @Layout.content flex-row flex-wrap justify-end max-w-full gap-x-4 gap-y-1 pointer-coarse:hidden ${packClass("Plate", "frame")} ${props.class ?? ""}`}
      role="list"
      label={t("rpg.hints.name")} data-compact={dock?.().compact}
    >
      <For each={props.hints ?? []} key={(h) => h.id}>
        {(h) => (
        <View class={`flex-row items-center @Layout.text max-w-full gap-1`} role="listitem">
          <Show when={h().key}>
            <Text
              class={` min-w-icon max-w-xxl px-1 text-xs leading-loose font-bold text-center text-key-fg bg-linear-to-b from-key-hi to-key-lo rounded-control shadow-key whitespace-nowrap overflow-hidden text-ellipsis`}
            >
              {h().key}
            </Text>
          </Show>
          <Text
            class={`@Layout.text text-xs font-semibold tracking-label uppercase opacity-quiet whitespace-nowrap overflow-hidden text-ellipsis text-stroke-3 text-stroke-bg`}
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
