import { For, Icon, packClass, Scroll, Text, View } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgStatsProps {
  class?: string;
  /** The panel's heading (Stats). */
  title: string;
  /** The groups, keyed rows of { id, column }: column a or b; a rule parts one group from the next in a column. */
  groups?: ReadonlyArray<{ id: string; column: string }>;
  /** The figures, keyed rows of { id, group, icon, label, value }: group a group's id; value as the game words it. */
  rows?: ReadonlyArray<{ id: string; group: string; icon: string; label: string; value: string }>;
}

/**
 * A character's figures in two columns of grouped rows, each an icon, a
 * label and a value. Read only; fills its height and scrolls inside it.
 */
export function RpgStats(props: RpgStatsProps) {
  const column = (which: string) => (
    <View class={`flex-col @Layout.fill`} role="table">
      <For each={props.groups ?? []} key={(g) => g.id}>
        {(g) => g().column === which ? (
          <View class={`flex-col w-full pb-2`} role="group">
            <For each={props.rows ?? []} key={(r) => r.id}>
              {(r) => r().group === g().id ? (
                <View class={`flex-row items-center min-h-control-sm py-1 w-full ${packClass("RpgStats", "row")}`} role="row">
                  <Icon class={`size-icon-sm ${packClass("RpgStats", "icon")}`} name={r().icon} />
                  <Text class={`@Layout.viewport ${packClass("RpgStats", "label")}`} role="rowheader">{r().label}</Text>
                  <Text class={`whitespace-nowrap ${packClass("RpgStats", "value")}`} role="cell">{r().value}</Text>
                </View>
              ) : null}
            </For>
          </View>
        ) : null}
      </For>
    </View>
  );
  return (
    <View class={`@container/stats-body @Layout.pane flex-col size-full ${packClass("RpgStats", "frame")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title}>
      <View class={` flex-row items-center justify-center gap-3 w-full`}>
        <View class="@Layout.content w-icon-xxl h-icon-xs" />
        <Text class={`@Layout.text ${packClass("RpgStats", "title")} text-center whitespace-normal`} role="heading" level={2}>
          {props.title}
        </Text>
        <View class="@Layout.content w-icon-xxl h-icon-xs" />
      </View>
      <Scroll class="@Layout.viewport w-full" contentClass="@Layout.content w-full">
        <View class={`flex-row @max-reflow/stats-body:flex-col items-stretch gap-3 w-full px-1`}>
          {column("a")}
          <View class={`@Layout.content w-line self-stretch ${packClass("RpgStats", "divider")} @max-reflow/stats-body:hidden`} />
          {column("b")}
        </View>
      </Scroll>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgStatsProps>> = {
  default: {"title":"Stats","groups":[{"id":"res","column":"a"},{"id":"rst","column":"b"}],"rows":[{"id":"hp","group":"res","icon":"heart","label":"Health","value":"2,850"},{"id":"fire","group":"rst","icon":"fire","label":"Fire resistance","value":"72%"}]},
};
