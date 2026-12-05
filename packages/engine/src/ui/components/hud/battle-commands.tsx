import { Toolbar } from "../../controls/toolbar";
import { Button } from "../../controls/button";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Icon, packClass, Show, Text, View, t, type UiEvent } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface BattleCommandsProps {
  /** Classes after its own on the root (a placement, a width). */
  class?: string;
  /** The commands in order, keyed rows of { id, label, icon, enabled }: label as the game words it (Attack, Skills, Spells, Items, Defend, Flee); icon an atlas icon over the label; enabled false greys the plate and it cannot be pressed. */
  commands?: ReadonlyArray<{ id: string; label: string; icon: string; enabled: boolean }>;
  /** The id of the command the focus rests on; it takes the primary plate. Empty is none. */
  selected: string;
  /** The choose event, fired when the player presses a command, with the command's key. */
  onChoose?: (e: UiEvent, id: string) => void;
}

/**
 * A turn-based battle's command menu: the actions the player can take this
 * turn (Attack, Skills, Flee), one of them selected; the player picks one.
 * A row of plates, each an icon over its label; the selected one is the
 * primary plate. Narrow, the row wraps into a grid of three. Reports choose
 * (a command's key).
 *
 * Also known as: battle menu, command menu, action menu, fight menu, turn menu, jrpg commands.
 */
export function BattleCommands(props: BattleCommandsProps) {
  const dock = useDockedHudSlot();
  return (
    <View
      class={`group/dock-rpg-commands @container/commands-body @Layout.content flex-col items-center w-full gap-y-1 ${props.class ?? ""}`}
      label={t("rpg.commands.name")} data-compact={dock?.().compact}
    >
            <View class={`max-w-full ${packClass("Hud", "tray")}`}>
      <Toolbar class={`@Layout.grid grid-flow-col auto-cols-fr gap-2 @max-reflow/commands-body:grid-flow-row group-data-compact/dock-rpg-commands:grid-flow-row @max-reflow/commands-body:grid-cols-3 group-data-compact/dock-rpg-commands:grid-cols-3`}  label={t("rpg.commands.name")}>
        <For each={props.commands ?? []} key={(c) => c.id}>
          {(c) => (
          <Button
            class={`flex-row items-center justify-center gap-1 group/cmd flex h-xxl min-w-art @Layout.text px-3 py-0 ${packClass("BattleCommands", "command")}`}
            variant={c().id === props.selected ? "primary" : undefined}
            label={c().label}
            selected={c().id === props.selected}
            disabled={!c().enabled}
            data-selected={c().id === props.selected}
            onPress={(e) => props.onChoose?.(e, c().id)}
          >
            <View class={`flex-col justify-center items-center gap-1 w-full h-full`}>
              <Icon class={`size-icon-art ${packClass("BattleCommands", "icon")}`} name={c().icon} />
              <Text
                class={`max-w-full px-1 ${packClass("BattleCommands", "label")} whitespace-nowrap overflow-hidden text-ellipsis`}
              >
                {c().label}
              </Text>
            </View>
          </Button>
          )}
        </For>
      </Toolbar>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<BattleCommandsProps>> = {
  default: {"commands":[{"id":"attack","label":"Attack","icon":"sword","enabled":true},{"id":"skills","label":"Skills","icon":"star","enabled":true},{"id":"magic","label":"Magic","icon":"fire","enabled":true},{"id":"items","label":"Items","icon":"potion","enabled":true},{"id":"defend","label":"Defend","icon":"shield","enabled":true},{"id":"flee","label":"Flee","icon":"back","enabled":false}],"selected":"attack"},
  magic: {"commands":[{"id":"attack","label":"Attack","icon":"sword","enabled":true},{"id":"magic","label":"Magic","icon":"fire","enabled":true},{"id":"items","label":"Items","icon":"potion","enabled":false},{"id":"flee","label":"Flee","icon":"back","enabled":true}],"selected":"magic"},
};
