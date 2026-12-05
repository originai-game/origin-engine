import {For, Icon, Show, Scroll, Text, packClass, type UiEvent, View, formatCompact, formatNumber, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { SegmentedControlPrimitive } from "../../controls/segmented-control";
import { EmptyState } from "../base/empty-state";
import "./idle.en.strings.ts";

export interface IdleGeneratorItem {
  /** The generator's key, reported with choose and buy and matched against selected. */
  id: string;
  /** Its icon on the plate; a locked one shows a lock instead. */
  icon: string;
  /** Its name as the game words it. */
  name: string;
  /** How many the player owns, a count; above 0 shows ×N (compacted: ×1.2K) beside the name unless locked. */
  owned: number;
  /** Its yield as the game words it (+48/s); for a locked one, what unlocks it (Reach 1M gold). */
  rate: string;
  /** The running cycle, a 0..1 fraction (clamped); negative hides the bar, as does locked. */
  cycle: number;
  /** Time left in the cycle as the game words it (0.4s); empty shows the cycle's percent. */
  cycleText: string;
  /** Its level; above 0 shows Lv N on a crest under the icon, 0 hides it. */
  level: number;
  /** A boost tag as the game words it (×2); empty hides it. */
  boost: string;
  /** It runs by itself: shows an Auto tag. */
  auto: boolean;
  /** Not yet available: greyed with a lock and disabled, rate read as what unlocks it, with no bar, tags or buy plate. */
  locked: boolean;
  /** The price of the chosen buy amount, as the game words it (2.4K); empty or omitted hides the cost, and the buy plate too when there is no onBuy. */
  cost?: string;
  /** The currency's glyph beside the cost; empty or omitted is none. */
  costIcon?: string;
  /** The player can afford it (default true): the buy plate is gold, otherwise steel and disabled with the cost in danger. */
  affordable?: boolean;
  /** How many the buy plate buys (×10, ×24), over the cost; empty or omitted reads Buy. */
  buyCount?: string;
  /** Progress to the generator's next milestone, a 0..1 fraction, clamped (a gold bar under the card); negative or omitted hides it. */
  next?: number;
  /** The next milestone as the game words it (50 → ×2 speed), under its bar; empty or omitted hides the line. */
  nextText?: string;
}

export interface IdleGeneratorsProps {
  /** Classes after the panel's own (a placement, a size): it fills the space it is given by default. */
  class?: string;
  /** The heading; empty takes the group's (Generators). */
  title: string;
  /** The producers in the game's order, one card each; empty or omitted says Nothing to build yet. */
  generators?: ReadonlyArray<IdleGeneratorItem>;
  /** The id of the generator the player last chose, drawn selected; empty is none. */
  selected: string;
  /** Bulk buy amounts as chips in the header, keyed { id, label }: label wins, else the key max reads MAX and any other key ×key (×1, ×10); empty or omitted hides them. */
  amounts?: ReadonlyArray<{ id: string; label?: string }>;
  /** The id of the chosen buy amount; default the first amount's id, else 1. */
  amount?: string;
  /** Fires when the player presses a generator's card (a locked one is disabled), and on its buy plate when there is no onBuy; key is the generator's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses the buy plate of an unlocked generator they can afford; key is the generator's id. */
  onBuy?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a buy-amount chip, the current one included (focusing one does not); key is the amount's id (`1`, `10`, `max`). */
  onChooseamount?: (e: UiEvent, key?: string) => void;
}

/**
 * An idle game's producers, each with how many are owned, its yield, its
 * running cycle and next milestone, and a button to buy more of it.
 * An idle game's generators as a grid of cards: each a big icon plate with
 * its level on a crest, its name and how many are owned, its yield in big
 * gold figures, the running cycle bar with time left, Auto and boost tags,
 * a gold bar to its next milestone, and a buy plate at its foot (how many
 * and the cost; gold when affordable, steel with the cost in danger when
 * not). A locked card is greyed with a lock and what unlocks it. The buy
 * amounts are chips in the header. Reports choose, buy and chooseamount;
 * the game counts and prices everything.
 *
 * Also known as: producers, buildings, factories, income sources, auto-producers, clicker upgrades.
 */
export function IdleGenerators(props: IdleGeneratorsProps) {
  const heading = () => props.title !== "" ? props.title : t("idle.generators.name");
  const current = () => props.amount ?? props.amounts?.[0]?.id ?? "1";
  return (
    <View class={`@container/generators-body @Layout.fill flex-col w-full max-w-full gap-3 ${packClass("Panel", "frame")} ${packClass("IdleGenerators", "frame")} ${props.class ?? ""}`} label={heading()}>
      <View class="flex-row flex-wrap items-center justify-between w-full gap-3 @Layout.content">
        <Text class={`@Layout.text whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdleGenerators", "title")}`} role="heading" level={2}>{heading()}</Text>
        <Show when={(props.amounts ?? []).length}>
          <SegmentedControlPrimitive.Root
            value={current()}
            onValueChange={(id, details) => { if (details.event) props.onChooseamount?.(details.event, id); }}
            class="flex-row items-center gap-1.5"
            label={t("idle.generators.amount")}
          >
            <For each={props.amounts}>
              {(a) => (
                <SegmentedControlPrimitive.Item
                  value={a().id}
                  class={`flex-row items-center justify-center min-h-control min-w-control px-3 ${packClass("IdleGenerators", "chip")}`}
                  data-checked={a().id === current()}
                  onFocus={() => false}
                  onPress={(e: UiEvent) => { props.onChooseamount?.(e, a().id); return false; }}
                >
                  <Text class="whitespace-nowrap">{a().label ? a().label : a().id === "max" ? t("idle.generators.max") : t("idle.generators.times", { count: a().id })}</Text>
                </SegmentedControlPrimitive.Item>
              )}
            </For>
          </SegmentedControlPrimitive.Root>
        </Show>
      </View>
      <Show when={(props.generators ?? []).length} fallback={<EmptyState icon="gear" title={t("idle.generators.empty")} />}>
        <Scroll class="@Layout.fill mask-scroll-y" contentClass="@Layout.content w-full pb-2" role="listbox" label={heading()}>
          <View class={`@Layout.grid grid-cols-3 @max-reflow/generators-body:grid-cols-1 gap-3 w-full ${packClass("List", "cascade")}`}>
            <For each={props.generators}>
              {(g) => {
                const pct = () => Math.min(Math.max(g().cycle, 0), 1);
                const next = () => Math.min(Math.max(g().next ?? -1, 0), 1);
                const canBuy = () => !g().locked && g().affordable !== false;
                const hasBuy = () => !g().locked && (Boolean(g().cost) || Boolean(props.onBuy));
                return (
                  <View
                    class={`group/gen relative flex-col @max-reflow/generators-body:flex-row items-center @max-reflow/generators-body:items-stretch gap-2 @max-reflow/generators-body:gap-3 p-3 ${packClass("IdleGenerators", "card")} ${packClass("List", "item")}`}
                    role="option" selected={g().id === props.selected} disabled={g().locked}
                    label={g().locked ? t("idle.generators.lockedName", { name: g().name, what: g().rate }) : g().level > 0 ? t("idle.generators.levelName", { name: g().name, level: formatNumber(g().level) }) : g().name}
                    onPress={(e) => props.onChoose?.(e, g().id)}
                    data-locked={g().locked} data-selected={g().id === props.selected}
                  >
                    {/* Icon plate with level crest */}
                    <View class={`relative size-art @max-reflow/generators-body:size-xl @Layout.content flex-row items-center justify-center ${packClass("IdleGenerators", "tile")}`} cue="pop" cueKey={g().level}>
                      <Icon class={`size-icon-display @max-reflow/generators-body:size-icon-xxl ${packClass("IdleGenerators", "icon")}`} name={g().locked ? "lock" : g().icon} />
                      <Show when={!g().locked && g().level > 0}>
                        <Text class={`absolute -bottom-xs start-1/2 -translate-x-1/2 whitespace-nowrap ${packClass("IdleGenerators", "level")}`}>
                          {t("idle.generators.level", { level: formatNumber(g().level) })}
                        </Text>
                      </Show>
                    </View>
                    <View class="flex-col items-center @max-reflow/generators-body:items-start @Layout.fill w-full gap-1.5">
                      <View class="flex-row items-baseline justify-center @max-reflow/generators-body:justify-start gap-1.5 max-w-full">
                        <Text class={`@Layout.text whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdleGenerators", "name")}`}>{g().name}</Text>
                        <Show when={!g().locked && g().owned > 0}>
                          <Text class={`@Layout.content whitespace-nowrap ${packClass("IdleGenerators", "owned")}`}>{t("idle.generators.owned", { owned: formatCompact(g().owned) })}</Text>
                        </Show>
                      </View>
                      <Text class={`max-w-full text-center @max-reflow/generators-body:text-start whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdleGenerators", "rate")}`}>{g().rate}</Text>
                      <Show when={!g().locked && g().cycle >= 0}>
                        <View class="flex-row items-center w-full gap-2">
                          <View class={`relative @Layout.fill h-meter-lg overflow-hidden ${packClass("IdleGenerators", "track")}`} role="progressbar" label={t("idle.generators.cycle")} valueMin={0} valueMax={100} valueNow={pct() * 100}>
                            <View class={`absolute inset-y-0 start-0 ${packClass("IdleGenerators", "fill")}`} style={{ width: `${pct() * 100}%` }} />
                          </View>
                          <Text class={`@Layout.content whitespace-nowrap ${packClass("IdleGenerators", "cycle")}`}>
                            {g().cycleText ? g().cycleText : `${formatNumber(pct() * 100, { decimals: 0 })}%`}
                          </Text>
                        </View>
                      </Show>
                      <Show when={!g().locked && (g().boost || g().auto)}>
                        <View class="flex-row flex-wrap items-center justify-center gap-1.5">
                          <Show when={g().boost}>
                            <Text class={`whitespace-nowrap ${packClass("IdleGenerators", "boost")}`}>{g().boost}</Text>
                          </Show>
                          <Show when={g().auto}>
                            <Text class={`whitespace-nowrap ${packClass("IdleGenerators", "auto")}`}>{t("idle.generators.auto")}</Text>
                          </Show>
                        </View>
                      </Show>
                      <Show when={!g().locked && (g().next ?? -1) >= 0}>
                        <View class="flex-col w-full gap-0.5">
                          <View class={`relative w-full h-meter overflow-hidden ${packClass("IdleGenerators", "next-track")}`} role="progressbar" label={g().nextText || t("idle.generators.next")} valueMin={0} valueMax={100} valueNow={next() * 100}>
                            <View class={`absolute inset-y-0 start-0 ${packClass("IdleGenerators", "next-fill")}`} style={{ width: `${next() * 100}%` }} />
                          </View>
                          <Show when={g().nextText}>
                            <Text class={`max-w-full whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdleGenerators", "next")}`}>{g().nextText}</Text>
                          </Show>
                        </View>
                      </Show>
                      <Show when={hasBuy()}>
                        <Button
                          variant={canBuy() ? "primary" : "neutral"}
                          class="w-full min-h-control-lg flex-row items-center justify-center gap-2 px-2 mt-1"
                          disabled={!canBuy()}
                          label={g().cost ? t("idle.generators.buyFor", { name: g().name, cost: g().cost }) : t("idle.generators.buyNamed", { name: g().name })}
                          onPress={(e) => (props.onBuy ?? props.onChoose)?.(e, g().id)}
                          data-short={!canBuy()}
                        >
                          <Show when={g().buyCount} fallback={<Text class={`whitespace-nowrap ${packClass("IdleGenerators", "buy")}`}>{t("idle.generators.buy")}</Text>}>
                            <Text class={`whitespace-nowrap ${packClass("IdleGenerators", "buy")}`}>{g().buyCount}</Text>
                          </Show>
                          <Show when={g().cost}>
                            <View class="flex-row items-center gap-1">
                              <Show when={g().costIcon}>
                                <Icon class="size-icon-lg" name={g().costIcon!} />
                              </Show>
                              <Text class={`whitespace-nowrap ${packClass("IdleGenerators", "cost", canBuy() ? "affordable" : "short")}`}>{g().cost}</Text>
                            </View>
                          </Show>
                        </Button>
                      </Show>
                    </View>
                  </View>
                );
              }}
            </For>
          </View>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<IdleGeneratorsProps>> = {
  default: {"title":"","amounts":[{"id":"1","label":""},{"id":"10","label":""},{"id":"100","label":""},{"id":"max","label":""}],"amount":"10","selected":"mine","generators":[
    {"id":"farm","icon":"wheat","name":"Farm","owned":25,"rate":"+48/s","cycle":0.62,"cycleText":"0.4s","level":3,"boost":"","auto":true,"locked":false,"cost":"2.4K","costIcon":"coin","affordable":true,"buyCount":"×10","next":0.5,"nextText":"25 / 50 → ×2 speed"},
    {"id":"mine","icon":"gem","name":"Gem Mine","owned":4,"rate":"+1.2K/s","cycle":0.18,"cycleText":"8.2s","level":1,"boost":"×2","auto":false,"locked":false,"cost":"18.5K","costIcon":"coin","affordable":false,"buyCount":"×10","next":0.16,"nextText":"4 / 25 → ×2 yield"},
    {"id":"forge","icon":"fire","name":"Forge","owned":12,"rate":"+30K/s","cycle":0.9,"cycleText":"0.1s","level":2,"boost":"×3","auto":true,"locked":false,"cost":"210K","costIcon":"coin","affordable":true,"buyCount":"×10","next":0.48,"nextText":"12 / 25 → ×3 yield"},
    {"id":"dynamo","icon":"bolt","name":"Dynamo","owned":1,"rate":"+400K/s","cycle":0.33,"cycleText":"20s","level":1,"boost":"","auto":false,"locked":false,"cost":"4.2M","costIcon":"coin","affordable":false,"buyCount":"×10"},
    {"id":"tower","icon":"crown","name":"Mage Tower","owned":0,"rate":"Reach 1B gold","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true},
    {"id":"star","icon":"star","name":"Star Engine","owned":0,"rate":"Reach 1T gold","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true}]},
  empty: {"title":"","generators":[],"selected":""},
  locked: {"title":"","generators":[{"id":"forge","icon":"fire","name":"Forge","owned":0,"rate":"Reach 1M gold","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true},{"id":"tower","icon":"crown","name":"Mage Tower","owned":0,"rate":"Reach 1B gold","cycle":-1,"cycleText":"","level":0,"boost":"","auto":false,"locked":true}],"selected":""},
  live: {"title":"","generators":[{"id":"farm","icon":"wheat","name":"Farm","owned":25,"rate":"+48/s","cycle":1,"cycleText":"","level":3,"boost":"","auto":false,"locked":false},{"id":"mine","icon":"gem","name":"Gem Mine","owned":4,"rate":"+1.2K/s","cycle":0,"cycleText":"","level":1,"boost":"","auto":false,"locked":false}],"selected":"farm"},
};
