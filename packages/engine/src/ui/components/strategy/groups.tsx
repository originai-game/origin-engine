import { Toolbar } from "../../controls/toolbar";
import { Button } from "../../controls/button";
import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, formatNumber, Image, packClass, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import "./strategy.en.strings.ts";

export interface StrategyGroupsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The control groups and quick picks (the idle villagers, the army) in the game's order, keyed rows of { id, label, key, icon, count, active, alert }: label for a reader (Group 1, Idle villagers); key the group's key as the game names it (1), on a key cap, empty none; icon a picture (og.load.texture) before the count, 0 none; count how many units it holds; active the group selected now, lit (aria-pressed); alert one that wants the player (idle villagers waiting), its count and edge in gold (data-alert). Empty or absent shows nothing. */
  groups?: ReadonlyArray<{ id: string; label: string; key: string; icon: Texture | 0; count: number; active: boolean; alert: boolean }>;
  /** Fires with the event and the group's id when its plate is pressed. */
  onPick?: (e: UiEvent, id: string) => void;
}

/**
 * The player's control groups and quick picks (idle villagers, the army),
 * each with its key and unit count, pressed to select one, from `groups`.
 * Over the selection: one small plate each with its key
 * cap and the units it holds, the group selected now lit; a quick pick (the
 * idle villagers) may carry a picture, its count in gold while it wants the
 * player. Reports pick (the group's id); the game owns the groups.
 *
 * Also known as: control groups, unit groups, hotkey groups, squad bar, idle villager button, army groups.
 */
export function StrategyGroups(props: StrategyGroupsProps) {
  const dock = useDockedHudSlot();
  return (
    <Toolbar class={`group/dock-strategy-groups @container/strategy-groups flex-row flex-wrap items-center w-fit max-w-full @Layout.text gap-x-1.5 gap-y-1 ${packClass("StrategyGroups", "frame")} data-compact:gap-x-1 ${packClass("Hud", "tray")} ${props.class ?? ""}`}  label={t("strategy.groups.name")} data-compact={dock?.().compact}>
      <For each={props.groups ?? []} key={(g) => g.id}>
        {(g) => (
        <Button class={`flex-row items-center justify-center gap-1 group/grp flex min-h-control-lg py-1 px-3 group-data-compact/dock-strategy-groups:py-0.5 group-data-compact/dock-strategy-groups:px-0.5 `} variant="neutral" label={t("strategy.groups.value", { label: g().label, count: g().count })} pressed={g().active} data-selected={g().active} data-alert={g().alert} onPress={(e) => props.onPick?.(e, g().id)}>
          <View class="flex-row items-center gap-x-1.5 @Layout.text">
            <Show when={g().key}>
              <Text class={`min-w-icon-sm max-w-icon-display text-center ${packClass("InputGlyph", "key")} ${packClass("StrategyGroups", "key")} whitespace-nowrap overflow-hidden`}>
                {g().key}
              </Text>
            </Show>
            <Show when={g().icon}>
              <Image class={`size-icon-xl ${packClass("StrategyGroups", "icon")}`} src={g().icon} />
            </Show>
            <Text class={`${packClass("StrategyGroups", "count")} whitespace-nowrap group-data-alert/grp:px-1.5 group-data-alert/grp:py-1`}>
              {formatNumber(g().count)}
            </Text>
          </View>
        </Button>
        )}
      </For>
    </Toolbar>
  );
}

export const fixtures: Record<string, Partial<StrategyGroupsProps>> = {
  default: {"groups":[{"id":"g1","label":"Group 1","key":"1","icon":0,"count":12,"active":true,"alert":false},{"id":"g2","label":"Group 2","key":"2","icon":0,"count":6,"active":false,"alert":false},{"id":"g3","label":"Group 3","key":"3","icon":0,"count":4,"active":false,"alert":false}]},
  idle: {"groups":[{"id":"idle","label":"Idle villagers","key":".","icon":0,"count":3,"active":false,"alert":true},{"id":"army","label":"Whole army","key":"Q","icon":0,"count":38,"active":false,"alert":false},{"id":"g1","label":"Group 1","key":"1","icon":0,"count":12,"active":false,"alert":false}]},
  overflow: {"groups":[{"id":"g1","label":"Group 1","key":"1","icon":0,"count":1240,"active":true,"alert":false},{"id":"g2","label":"Group 2","key":"2","icon":0,"count":6,"active":false,"alert":false},{"id":"g3","label":"Group 3","key":"3","icon":0,"count":4,"active":false,"alert":false},{"id":"g4","label":"Group 4","key":"4","icon":0,"count":98,"active":false,"alert":false},{"id":"g5","label":"Group 5","key":"5","icon":0,"count":15,"active":false,"alert":false},{"id":"g6","label":"Group 6","key":"6","icon":0,"count":2,"active":false,"alert":false},{"id":"g7","label":"Group 7","key":"7","icon":0,"count":7,"active":false,"alert":false},{"id":"g8","label":"Group 8","key":"8","icon":0,"count":11,"active":false,"alert":false},{"id":"g9","label":"Group 9","key":"9","icon":0,"count":3,"active":false,"alert":false},{"id":"g0","label":"Group 10","key":"Left Shoulder + 0","icon":0,"count":24,"active":false,"alert":true}]},
};
