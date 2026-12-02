import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatCompact, formatNumber, t} from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { Progress } from "../../controls/progress";
import "./idle.en.strings.ts";

export interface IdleGeneratorsProps {
  class?: string;
  /** The list's heading; empty takes the group's (Generators). */
  title: string;
  /** The producers in the game's order, keyed rows of { id, icon, name, owned, rate, cycle, cycleText, level, boost, auto, locked }: owned how many the player has (a number, compacted; 0 hides it); rate what it yields as the game words it (+1.2K/s; on a locked row what unlocks it); cycle the running cycle 0 to 1 (negative hides the bar); cycleText the time left as the game words it (empty shows the percent); level its level (0 hides it); boost a multiplier as the game words it (×2; empty hides it); auto it runs by itself (named Auto); locked not yet available (named Locked, disabled). */
  generators?: ReadonlyArray<{ id: string; icon: string; name: string; owned: number; rate: string; cycle: number; cycleText: string; level: number; boost: string; auto: boolean; locked: boolean }>;
  /** The generator the player last chose, selected; empty is none. */
  selected: string;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
}

/**
 * The generator list of an idle game: one cut row per producer with its art
 * in a socket and its level on a hexagon at the socket's foot, its name and
 * how many are owned, its yield in green, its running cycle as a leaning
 * bar with the time left, and its Auto and boost tags. The game runs the
 * cycles and owns every number; the list reports choose (a row's key) and
 * the chosen row is washed in the accent. A locked row is disabled and
 * greyed, and says Locked with what unlocks it. It fills its height and
 * scrolls, its foot fading while there is more.
 */
export function IdleGenerators(props: IdleGeneratorsProps) {
  return (
    <View class={`@container/generators-body @Layout.fill w-full max-w-full gap-3 ${packClass("IdleGenerators", "frame")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title !== '' ? props.title : t("idle.generators.name")}>
      <View class={`absolute left-lg right-3/10 top-0 h-line ${packClass("IdleGenerators", "sheen")} pointer-events-none`} />
      <View class={`min-h-header ${packClass("IdleGenerators", "header")} w-full items-start py-1 px-4 gap-0`}>
        <Text class={`whitespace-nowrap text-ellipsis ${packClass("IdleGenerators", "kicker")} overflow-hidden`}>
          {t("idle.generators.kicker")}
        </Text>
        <Text class={`${packClass("IdleGenerators", "title")} max-w-full whitespace-nowrap text-ellipsis overflow-hidden`}>
          {props.title !== '' ? props.title : t("idle.generators.name")}
        </Text>
      </View>
      <Show when={(props.generators ?? []).length} fallback={
          <EmptyState icon="gear" title={t("idle.generators.empty")} />
      }>
        <Scroll class="@Layout.fill mask-scroll-y" contentClass={`pt-0.5 pb-2 px-0.5 gap-1.5 ${packClass("List", "cascade")}`} role="listbox" label={props.title !== '' ? props.title : t("idle.generators.name")}>
          <For each={props.generators}>
            {(g) => (
            <View class={`group/row flex-row items-center justify-center gap-1 ${packClass("IdleGenerators", "row")} w-full min-h-control py-1.5 px-2 @max-reflow/generators-body:p-1 ${g().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")}`} role="option" selected={g().id === props.selected} label={g().locked ? t("idle.generators.lockedName", { name: g().name, what: g().rate }) : g().level > 0 ? t("idle.generators.levelName", { name: g().name, level: formatNumber(g().level) }) : g().name} disabled={g().locked} onPress={(e) => props.onChoose?.(e, g().id)} data-locked={g().locked}>
              <View class="flex-row items-center w-full gap-3 @max-reflow/generators-body:gap-1.5">
                <View class={`relative size-lg ${packClass("IdleGenerators", "tile")} @max-reflow/generators-body:size-md`}>
                  <View class={`@Layout.fill justify-center items-center absolute inset-0 gap-2 ${packClass("Tile", "frame")}`}>
                    <Icon class={`size-19/25 ${packClass("IdleGenerators", "icon")}`} name={g().icon} />
                  </View>
                  <Show when={!g().locked && g().level > 0}>
                    <Badge tone="accent" variant="solid" class={`absolute -start-xxs -bottom-xs min-w-xs justify-center ${packClass("IdleGenerators", "level")}`}>
                      {formatNumber(g().level)}
                    </Badge>
                  </Show>
                </View>
                <View class="@Layout.fill gap-0.5">
                  <View class="flex-row items-center w-full gap-1">
                    <Text class={`text-start whitespace-nowrap text-ellipsis overflow-hidden ${packClass("IdleGenerators", "name", g().locked ? "locked" : "open")}`}>
                      {g().name}
                    </Text>
                    <Show when={!g().locked && g().owned > 0}>
                      <Text class={`whitespace-nowrap ${packClass("IdleGenerators", "owned")}`}>
                        {t("idle.generators.owned", { owned: formatCompact(g().owned) })}
                      </Text>
                    </Show>
                    <Text class="@Layout.fill" />
                    <Show when={!g().locked}>
                      <Text class={`max-w-1/2 whitespace-nowrap text-ellipsis ${packClass("IdleGenerators", "rate")} overflow-hidden`}>
                        {g().rate}
                      </Text>
                    </Show>
                  </View>
                  <View class="flex-row items-center w-full gap-1.5">
                    <Show when={!g().locked && g().cycle >= 0} fallback={
                        <Text class="@Layout.fill" />
                    }>
                      <Progress
                        size="sm"
                        class="@Layout.fill min-w-lg"
                        value={g().cycle > 1 ? 1 : g().cycle}
                        label={t("idle.generators.cycle")}
                      />
                      <Text class={`whitespace-nowrap ${packClass("IdleGenerators", "cycle")}`}>
                        {g().cycleText ? g().cycleText : `${formatNumber((g().cycle) * 100, { decimals: 0 })}%`}
                      </Text>
                    </Show>
                    <Show when={!g().locked && g().boost}>
                      <Badge tone="gold" variant="soft">
                        {g().boost}
                      </Badge>
                    </Show>
                    <Show when={!g().locked && g().auto}>
                      <Badge tone="success" variant="soft">
                        {t("idle.generators.auto")}
                      </Badge>
                    </Show>
                    <Show when={g().locked}>
                      <Badge tone="neutral" variant="soft" class="gap-1 max-w-full">
                        <Text class="whitespace-nowrap">{t("idle.generators.locked")}</Text>
                        <Text class="whitespace-nowrap text-ellipsis overflow-hidden">{g().rate}</Text>
                      </Badge>
                    </Show>
                  </View>
                </View>
              </View>
            </View>
            )}
          </For>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<IdleGeneratorsProps>> = {
  default: {"title":"","generators":[{"id":"farm","icon":"wheat","name":"Farm","owned":25,"rate":"+48/s","cycle":0.62,"cycleText":"0.4s","level":3,"boost":"","auto":true,"locked":false},{"id":"mine","icon":"gem","name":"Gem Mine","owned":4,"rate":"+1.2K/s","cycle":0.18,"cycleText":"8.2s","level":1,"boost":"×2","auto":false,"locked":false},{"id":"forge","icon":"fire","name":"Forge","owned":0,"rate":"10K gold","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true}],"selected":"mine"},
  empty: {"title":"","generators":[],"selected":""},
  disabled: {"title":"","generators":[{"id":"forge","icon":"fire","name":"Forge","owned":0,"rate":"Reach 1M gold","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true},{"id":"tower","icon":"crown","name":"Mage Tower","owned":0,"rate":"Reach 1B gold","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true}],"selected":""},
  selected: {"title":"","generators":[{"id":"farm","icon":"wheat","name":"Farm","owned":25,"rate":"+48/s","cycle":1,"cycleText":"","level":3,"boost":"","auto":false,"locked":false},{"id":"mine","icon":"gem","name":"Gem Mine","owned":4,"rate":"+1.2K/s","cycle":0,"cycleText":"","level":1,"boost":"","auto":false,"locked":false}],"selected":"farm"},
  overflow: {"title":"Generators of the Sprawling Clockwork Empire","generators":[{"id":"g1","icon":"leaf","name":"Overgrown Terraced Hydroponic Garden Complex","owned":1250000000000000,"rate":"+4.56 quintillion per second","cycle":0.5,"cycleText":"1h 22m 10s","level":999,"boost":"×1,024","auto":true,"locked":false},{"id":"g2","icon":"gem","name":"Mine","owned":12,"rate":"+1.2K/s","cycle":0.1,"cycleText":"3s","level":2,"boost":"","auto":false,"locked":false},{"id":"g3","icon":"fire","name":"Forge","owned":3,"rate":"+30K/s","cycle":0.9,"cycleText":"0.1s","level":1,"boost":"×3","auto":true,"locked":false},{"id":"g4","icon":"bolt","name":"Dynamo","owned":1,"rate":"+400K/s","cycle":0.33,"cycleText":"20s","level":1,"boost":"","auto":false,"locked":false},{"id":"g5","icon":"crown","name":"Mage Tower","owned":0,"rate":"+9M/s","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true},{"id":"g6","icon":"star","name":"Star Engine","owned":0,"rate":"+1B/s","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true},{"id":"g7","icon":"skull","name":"Necropolis","owned":0,"rate":"+80B/s","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true}],"selected":"g1"},
};
