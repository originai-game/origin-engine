import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import "./rhythm.en.strings.ts";

export interface RhythmDifficultyProps {
  class?: string;
  /** The heading (the song's title); empty takes the kit's (Difficulty). */
  title: string;
  /** The song's charts in the game's order, keyed rows of { id, tier, label, rating, grade, score, locked }: tier the chart's family (easy, normal, hard, expert, master, special; on data-tier for the pack's colour, never alone); label its name as the game words it (Hard); rating its level number; grade the player's best grade on it (S, AA; empty unplayed); score the best score as the game formats it (981,200; empty Not played); locked it cannot be played yet (disabled). */
  levels: ReadonlyArray<{ id: string; tier: string; label: string; rating: number; grade: string; score: string; locked: boolean }>;
  /** The chart the game holds as chosen (selected, named Selected); empty is none. */
  selected: string;
  /** Choose the chart; the tile's key. A locked chart is disabled and reports nothing. */
  onChoose?: (e: UiEvent, key: string) => void;
}

/**
 * Choosing a chart: one leaning tile per difficulty with its tier's colour
 * along its top, the tier's name, its level as a large figure, the
 * player's best grade on a tag beside the best score, and Locked or
 * Selected in words. A tile reports choose with its key; a locked chart is
 * disabled and reports nothing. The game owns the charts, unlocking,
 * grades and scores.
 */
export function RhythmDifficulty(props: RhythmDifficultyProps) {
  return (
    <View class={`@container/difficulty-body @Layout.content max-w-full flex-col gap-1 w-full text-fg ${props.class ?? ""}`} label={props.title !== "" ? props.title : t("rhythm.difficulty.title")}>
      <View class={`flex-row @Layout.pane w-full`}>
        <Text class={`text-xs font-semibold tracking-label uppercase @Layout.text whitespace-nowrap text-fg ${packClass("Hud", "text")} overflow-hidden`}>
          {props.title !== "" ? props.title : t("rhythm.difficulty.title")}
        </Text>
      </View>
      <Show when={(props.levels ?? []).length} fallback={
        <EmptyState icon="music" title={t("rhythm.difficulty.empty")} />
      }>
        <Scroll class="mask-scroll-y">
          <View role="listbox" label={t("rhythm.difficulty.list")} class={`flex flex-row flex-wrap gap-2 py-0.5 px-0.5 pt-2 w-full ${packClass("List", "cascade")}`}>
            <For each={props.levels ?? []} key={(l) => l.id}>
              {(l) => (
                <View
                  class={`group/difficulty relative overflow-hidden @Layout.viewport w-tile max-w-full min-h-xl flex-col items-stretch justify-start pt-3.25 @max-reflow/difficulty-body:pt-1.75 px-4.5 @max-reflow/difficulty-body:px-2.5 pb-sm transition duration-control hover:bg-surface-hover data-selected:-translate-y-xs @max-reflow/difficulty-body:data-selected:translate-y-0 ${l().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")}`}
                  role="option"
                  label={t("rhythm.difficulty.ratingName", { label: l().label, rating: l().rating })}
                  selected={l().id === props.selected}
                  disabled={l().locked}
                  onPress={(e) => props.onChoose?.(e, l().id)}
                  data-tier-easy={l().tier === "easy"}
                  data-tier-hard={l().tier === "hard"}
                  data-tier-expert={l().tier === "expert"}
                  data-tier-master={l().tier === "master"}
                  data-tier-special={l().tier === "special"}
                  data-selected={l().id === props.selected}
                >
                  <View class={`absolute left-0 right-0 top-0 h-meter-thin bg-info group-data-tier-easy/difficulty:bg-success group-data-tier-hard/difficulty:bg-warn group-data-tier-expert/difficulty:bg-danger group-data-tier-master/difficulty:bg-epic group-data-tier-special/difficulty:bg-gold`} />
                  <View class={`flex-col items-start @Layout.viewport gap-0.5 @max-reflow/difficulty-body:flex-row @max-reflow/difficulty-body:flex-wrap @max-reflow/difficulty-body:items-center @max-reflow/difficulty-body:gap-x-1`}>
                    <View class={`flex-row items-center flex-wrap gap-y-0.5 gap-x-1 max-w-full @Layout.text @max-reflow/difficulty-body:@Layout.fill @max-reflow/difficulty-body:@Layout.break`}>
                      <Text class={`text-xs font-bold tracking-label uppercase @Layout.text max-w-full whitespace-nowrap text-ellipsis overflow-hidden ${l().locked ? "text-fg-muted" : "text-info group-data-tier-easy/difficulty:text-success group-data-tier-hard/difficulty:text-warn group-data-tier-expert/difficulty:text-danger group-data-tier-master/difficulty:text-epic group-data-tier-special/difficulty:text-gold group-data-selected/difficulty:text-fg"}`}>
                        {l().label}
                      </Text>
                      <Show when={l().locked}>
                        <Badge tone="neutral" variant="soft" class="gap-0.5">
                          <Icon class="size-icon-xs" name="lock" />
                          <Text class="whitespace-nowrap">{t("rhythm.difficulty.locked")}</Text>
                        </Badge>
                      </Show>
                      <Show when={l().id === props.selected}>
                        <Badge tone="accent" variant="soft">{t("rhythm.difficulty.selected")}</Badge>
                      </Show>
                    </View>
                    <View class={`self-start @max-reflow/difficulty-body:self-center`}>
                      <Text class={`text-7xl @max-reflow/difficulty-body:text-3xl leading-none font-bold tabular-nums whitespace-nowrap ${l().locked ? "text-fg-muted" : "text-fg"}`}>
                        {t("rhythm.difficulty.rating", { rating: l().rating })}
                      </Text>
                    </View>
                    <View class={`flex-row items-center gap-1.5 max-w-full @Layout.text @max-reflow/difficulty-body:@Layout.content`}>
                      <Show when={l().grade !== ""}>
                        <Badge tone="gold" variant="solid">{l().grade}</Badge>
                      </Show>
                      <Text class={`@Layout.text text-base font-bold tabular-nums whitespace-nowrap text-ellipsis overflow-hidden text-fg-muted`}>
                        {l().score !== "" ? l().score : t("rhythm.difficulty.unplayed")}
                      </Text>
                    </View>
                  </View>
                </View>
              )}
            </For>
          </View>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmDifficultyProps>> = {
  default: {"title":"","selected":"hard","levels":[{"id":"easy","tier":"easy","label":"Easy","rating":3,"grade":"S","score":"995,120","locked":false},{"id":"normal","tier":"normal","label":"Normal","rating":6,"grade":"A","score":"912,400","locked":false},{"id":"hard","tier":"hard","label":"Hard","rating":9,"grade":"","score":"","locked":false},{"id":"expert","tier":"expert","label":"Expert","rating":12,"grade":"","score":"","locked":true}]},
  selected: {"title":"Skyline Drive","selected":"easy","levels":[{"id":"easy","tier":"easy","label":"Easy","rating":3,"grade":"S","score":"995,120","locked":false},{"id":"normal","tier":"normal","label":"Normal","rating":6,"grade":"A","score":"912,400","locked":false}]},
  disabled: {"title":"","selected":"","levels":[{"id":"expert","tier":"expert","label":"Expert","rating":12,"grade":"","score":"","locked":true},{"id":"master","tier":"master","label":"Master","rating":14,"grade":"","score":"","locked":true}]},
  empty: {"title":"","selected":"","levels":[]},
  overflow: {"title":"The Unbearably Long Extended Twelve-Minute Midnight Orchestral Remix of a Song","selected":"special","levels":[{"id":"beginner","tier":"easy","label":"Beginner","rating":1,"grade":"SSS+","score":"1,000,000","locked":false},{"id":"easy","tier":"easy","label":"Easy","rating":4,"grade":"SS","score":"998,870","locked":false},{"id":"normal","tier":"normal","label":"Normal","rating":7,"grade":"S","score":"975,010","locked":false},{"id":"hard","tier":"hard","label":"Hard","rating":10,"grade":"AA","score":"931,445","locked":false},{"id":"expert","tier":"expert","label":"Expert","rating":13,"grade":"B","score":"801,992","locked":false},{"id":"master","tier":"master","label":"Master","rating":15,"grade":"","score":"","locked":false},{"id":"special","tier":"special","label":"Remaster Ultimate Challenge","rating":16.5,"grade":"","score":"","locked":false},{"id":"world","tier":"special","label":"Final Ascent","rating":99,"grade":"","score":"","locked":true}]},
};
