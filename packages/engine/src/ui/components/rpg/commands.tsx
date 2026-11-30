import { Toolbar } from "../../controls/toolbar";
import { Button } from "../../controls/button";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Icon, packClass, Show, Text, View, t, type UiEvent } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgCommandsProps {
  class?: string;
  /** The commands in order, keyed rows of { id, label, icon, enabled }: label as the game words it (Attack, Skills, Spells, Items, Defend, Flee). */
  commands?: ReadonlyArray<{ id: string; label: string; icon: string; enabled: boolean }>;
  /** The command the focus rests on; it takes the primary plate. */
  selected: string;
  /** The choose event, with the command's key. */
  onChoose?: (e: UiEvent, id: string) => void;
}

/**
 * A turn's commands as a row of plates, each an icon over its label; the
 * selected one is the primary plate. Reports choose (a command's key).
 */
export function RpgCommands(props: RpgCommandsProps) {
  const dock = useDockedHudSlot();
  return (
    <View
      class={`group/dock-rpg-commands @container/commands-body @Layout.content flex-col w-full gap-y-2 ${packClass("Panel", "frame", "tight")} ${props.class ?? ""}`}
      label={t("rpg.commands.name")} data-compact={dock?.().compact}
    >
      <View class={`flex-row items-center justify-center w-full @Layout.content min-h-control-sm py-0.5 px-3 inset-shadow-underline inset-shadow-rim-soft`}>
        <Text
          role="heading"
          level={3}
          class={`text-sm font-bold text-fg whitespace-nowrap text-stroke-3 text-stroke-bg`}
        >
          {t("rpg.commands.name")}
        </Text>
      </View>
      <Toolbar class={`@Layout.grid grid-flow-col auto-cols-fr gap-1 @max-reflow/commands-body:grid-flow-row group-data-compact/dock-rpg-commands:grid-flow-row @max-reflow/commands-body:grid-cols-3 group-data-compact/dock-rpg-commands:grid-cols-3`}  label={t("rpg.commands.name")}>
        <For each={props.commands ?? []} key={(c) => c.id}>
          {(c) => (
          <Button
            class={`flex-row items-center justify-center gap-1 group/cmd flex h-xl @Layout.text p-0 hover:inset-ring-hairline hover:inset-ring-well-rim data-selected:inset-shadow-lit data-selected:inset-ring-regular data-selected:inset-ring-accent disabled:text-fg-subtle `}
            variant={c().id === props.selected ? "primary" : undefined}
            label={c().label}
            selected={c().id === props.selected}
            disabled={!c().enabled}
            data-selected={c().id === props.selected}
            onPress={(e) => props.onChoose?.(e, c().id)}
          >
            <View class={`flex-col justify-center items-center gap-1 w-full h-full`}>
              <Icon class={`size-icon-art text-fg group-disabled/cmd:text-fg-subtle`} name={c().icon} />
              <Text
                class={`max-w-full px-1 text-caption font-semibold whitespace-nowrap overflow-hidden text-ellipsis text-stroke-3 text-stroke-bg`}
              >
                {c().label}
              </Text>
            </View>
          </Button>
          )}
        </For>
      </Toolbar>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgCommandsProps>> = {
  default: {"commands":[{"id":"attack","label":"Attack","icon":"sword","enabled":true},{"id":"flee","label":"Flee","icon":"back","enabled":false}],"selected":"attack"},
};
