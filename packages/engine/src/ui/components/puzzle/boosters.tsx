import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatNumber, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { HudPlate } from "../hud/hud-plate";
import "./puzzle.en.strings.ts";

export interface PuzzleBoostersProps {
  /** Classes after the tray's own (a placement, a width): it spans the width it is given by default. */
  class?: string;
  /** The boosters in tray order, keyed rows of { id, icon, name, count, available }: count how many the player holds (0 displays a clickable gold + that reports buy, whatever available says); available false with count > 0 disables the booster, tagged Unavailable. Empty or omitted says No boosters. */
  boosters?: ReadonlyArray<{ id: string; icon: string; name: string; count: number; available: boolean }>;
  /** The id of the booster the game has armed (waiting for its target on the board); empty is none. Shown pressed and worded Armed, unless its count is 0 or it is not available. */
  armed: string;
  /** Fires when the player presses an available booster they hold (tap, click, Enter, pad A), and one they hold none of when there is no onBuy; key is the booster's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a booster they hold none of (count 0), to get more; key is the booster's id. Omitted, onChoose fires instead. */
  onBuy?: (e: UiEvent, key?: string) => void;
}

/**
 * The player's boosters for a puzzle level, each with how many they hold, to
 * use one or get more of one they have run out of.
 * The booster tray: each booster a round socket with its art, how many the
 * player holds on a tag at its foot and its name under it. The one the
 * game has armed is lifted, ringed and tagged Armed; one the game will not
 * take is disabled, its art dimmed, tagged in words (Unavailable), and one
 * the player has none of shows a gold + where its count was. Reports
 * choose (a booster's key; tap, click, Enter or pad A); the game decides
 * whether it applies, spends it and arms or fires it. Many boosters scroll
 * across the tray; a narrow tray wraps them onto more rows.
 *
 * Also known as: power-ups, booster bar, item tray, consumables, helpers, puzzle tools.
 */
export function PuzzleBoosters(props: PuzzleBoostersProps) {
  const slot = useDockedHudSlot();
  return (
    <View class={`@container/boosters-body group/boosters @Layout.content w-full max-w-full items-center gap-2 ${packClass("PuzzleBoosters", "root")} ${props.class ?? ""}`} label={t("puzzle.boosters.name")} data-compact={slot?.().compact}>
      <Show when={(props.boosters ?? []).length} fallback={
          <HudPlate variant="tactical" class="w-full">
            <EmptyState icon="bolt" title={t("puzzle.boosters.empty")} />
          </HudPlate>
      }>
        <View class={`max-w-full ${packClass("Hud", "tray")}`}>
        <Scroll class="mask-scroll-x max-w-full">
          <Toolbar class={`flex-row flex-wrap items-center justify-center pt-1 pb-0.5 px-1 gap-3 ${packClass("List", "cascade")}`} label={t("puzzle.boosters.name")}>
            <For each={props.boosters}>
              {(b) => {
                const isBuy = () => b().count === 0;
                const armed = () => b().available && !isBuy() && b().id === props.armed;
                const isDisabled = () => !b().available && !isBuy();
                return (
                <Button
                  variant="ghost"
                  class={`flex-row items-center justify-center gap-1 group/booster @Layout.text max-w-4xl min-h-control py-0.5 px-1 ${packClass("List", "item")}`}
                  pressed={armed()}
                  disabled={isDisabled()}
                  label={isBuy() ? t("puzzle.boosters.buy", { name: b().name }) : isDisabled() ? t("puzzle.boosters.unavailable", { name: b().name }) : armed() ? t("puzzle.boosters.armedName", { name: b().name, count: b().count }) : t("puzzle.boosters.count", { name: b().name, count: b().count })}
                  onPress={(e) => (isBuy() ? (props.onBuy ?? props.onChoose) : props.onChoose)?.(e, b().id)}
                  data-armed={armed()}
                  cue={armed() ? "pop" : undefined}
                  cueKey={armed() ? 1 : 0}
                  data-not-available={isDisabled()}
                >
                  <View class="items-center gap-0.5">
                    <Show when={isDisabled() || armed()} fallback={
                        <View class="h-xs mb-0.5" />
                    }>
                      <Badge tone={armed() ? "accent" : "neutral"} variant={armed() ? "solid" : "soft"} class="mb-0.5">
                        {armed() ? t("puzzle.boosters.armed") : t("puzzle.boosters.locked")}
                      </Badge>
                    </Show>
                    <View class="relative size-art @max-reflow/boosters-body:size-xl group-data-compact/boosters:size-xl">
                      <View class={`@Layout.fill justify-center items-center absolute inset-0 gap-2 ${packClass("PuzzleBoosters", "socket")}`}>
                        <Icon class={`size-icon-display @max-reflow/boosters-body:size-icon-xxl ${packClass("PuzzleBoosters", "art")}`} name={b().icon} />
                      </View>
                      <Badge tone={isBuy() ? "gold" : "neutral"} variant="solid" class={`absolute -end-xs -bottom-xxs min-w-md justify-center ${packClass("PuzzleBoosters", "count")}`}>
                        {isBuy() ? "+" : t("puzzle.boosters.times", { count: formatNumber(b().count) })}
                      </Badge>
                    </View>
                    <Text class={`max-w-4xl text-center line-clamp-2 overflow-hidden ${packClass("PuzzleBoosters", "name")}`}>
                      {b().name}
                    </Text>
                  </View>
                </Button>
                );
              }}
            </For>
          </Toolbar>
        </Scroll>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<PuzzleBoostersProps>> = {
  default: {"armed":"","boosters":[{"id":"hammer","icon":"bomb","name":"Hammer","count":3,"available":true},{"id":"shuffle","icon":"bolt","name":"Shuffle","count":1,"available":true},{"id":"moves","icon":"plus","name":"Extra moves","count":5,"available":true},{"id":"burst","icon":"fire","name":"Colour burst","count":0,"available":false}]},
  selected: {"armed":"hammer","boosters":[{"id":"hammer","icon":"bomb","name":"Hammer","count":3,"available":true},{"id":"shuffle","icon":"bolt","name":"Shuffle","count":1,"available":true},{"id":"moves","icon":"plus","name":"Extra moves","count":5,"available":true}]},
  disabled: {"armed":"","boosters":[{"id":"hammer","icon":"bomb","name":"Hammer","count":3,"available":false},{"id":"shuffle","icon":"bolt","name":"Shuffle","count":0,"available":false},{"id":"moves","icon":"plus","name":"Extra moves","count":2,"available":false}]},
  empty: {"armed":"","boosters":[]},
  overflow: {"armed":"b4","boosters":[{"id":"b1","icon":"bomb","name":"Hammer","count":999,"available":true},{"id":"b2","icon":"bolt","name":"Shuffle","count":12,"available":true},{"id":"b3","icon":"plus","name":"Extra moves","count":1250,"available":true},{"id":"b4","icon":"fire","name":"Colour burst of the Whispering Lemonade Falls","count":7,"available":true},{"id":"b5","icon":"star","name":"Lucky star","count":0,"available":false},{"id":"b6","icon":"key","name":"Unlock","count":2,"available":true},{"id":"b7","icon":"gem","name":"Gem rain","count":40,"available":false},{"id":"b8","icon":"drop","name":"Jelly spill","count":3,"available":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"choose":"Use"} as const;
