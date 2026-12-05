import { For, Icon, Image, Show, Text, View, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Badge } from "../../controls/badge";
import "./tooltip-card.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "common");

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph-lg ${packClass("TooltipCard", "key-cap")}`;

/** One stat row of either card: its words left, its figure right, a hairline rule under all but the last. */
const statRow =
  `group/row flex-row flex-wrap items-baseline gap-y-0.5 gap-x-2 ${packClass("TooltipCard", "stat-row")} w-full justify-end py-1 px-0`;

export interface TooltipCardProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The title, in its rarity's colour. */
  title: string;
  /** A line under it (Legendary sword, Passive); empty: none. */
  subtitle: string;
  /** none, common, uncommon, rare, epic, legendary or mythic: the title's and frame's colour and its pips (one to six, so no tier is told by colour alone). Pips show only with a `subtitle`; empty draws none. */
  rarity: string;
  /** An icon beside the title when there is no image; empty: none. */
  icon: string;
  /** An art slot beside the title (an item or ability texture handle, 1:1); 0: the icon. */
  image: Texture | 0;
  /** The body text; empty: none. */
  body: string;
  /** Keyed { id, label, value, delta, deltaText, better, change? } comparison facts supplied by the game. Signed delta and its arrow describe the numeric direction (0 or absent hides the delta; deltaText is the words shown); better true means lower is better, flipping the colours. Optional change is added or removed; absent means both items have the stat. Added shows value without delta; removed shows the compared value muted. Presence is translated and exposed as data-change, never inferred from strings. Empty hides the rows. */
  stats: ReadonlyArray<{ id: string; label: string; value: string; delta?: number; deltaText?: string; better?: boolean; change?: string }>;
  /** The heading over a second card of what is equipped (Equipped); empty draws no second card. */
  compareTitle: string;
  /** The equipped item's stat rows, { id, label, value }; only shown with a `compareTitle`. */
  compareStats: ReadonlyArray<{ id: string; label: string; value: string }>;
  /** A last line (Sell for 120, a flavour quote) in the muted ink; empty: none. */
  footer: string;
  /** Action hints (Right-click to equip), a keyed collection of { id, text, action }: action an input action whose glyph leads the hint; empty: none. */
  hints: ReadonlyArray<{ id: string; text: string; action: string }>;
}

/**
 * What the player sees on hovering an item or ability: its name, rarity,
 * stats compared with what is equipped, description, price line and action
 * hints. A tooltip card: a dense smoked plate lit along its top in its
 * rarity's colour, its icon in an octagon socket of that colour, the title and the
 * one-to-six rarity pips, its stats (label, figure, a signed delta in the
 * better green or the worse red with its triangle, an added or removed
 * stat a chip), the body, a footer line and the action hints with their
 * key caps; what is equipped stands beside it on a plainer plate, and
 * under it on a narrow screen. A long name or stat wraps between words.
 * Read only.
 *
 * Also known as: item tooltip, hover card, item comparison, stat tooltip, ability tooltip, popover, item info.
 */
export function TooltipCard(props: TooltipCardProps) {
  const tier = () => props.rarity;
  const tiered = () =>
    tier() === "common" || tier() === "uncommon" || tier() === "rare" || tier() === "epic" || tier() === "legendary" || tier() === "mythic";
  return (
    <View class={`@container/tooltip-card-body w-full max-w-full @Layout.text ${props.class ?? ""}`}>
    <View class={`flex-row flex-wrap items-start max-w-full ${packClass("TooltipCard", "root")} gap-2 @max-reflow/tooltip-card-body:flex-col-reverse @max-reflow/tooltip-card-body:flex-nowrap @max-reflow/tooltip-card-body:items-stretch`} role="tooltip" label={props.title} description={props.body}>
      <Show when={props.compareTitle !== ""}>
        <View class={`w-pane-xs max-w-full gap-sm mt-xl opacity-90 @max-reflow/tooltip-card-body:w-auto @max-reflow/tooltip-card-body:mt-0 ${packClass("Panel", "frame", "tight")}`}>
          <Text class={packClass("TooltipCard", "compare-title")}>
            {props.compareTitle}
          </Text>
          <View class={`w-full h-line ${packClass("TooltipCard", "rule")}`} role="separator" />
          <View class="gap-y-0 gap-x-0.5 w-full p-0">
            <For each={props.compareStats}>
              {(s, i) => (
                <View class={`${statRow}`} data-last={i() === props.compareStats.length - 1}>
                  <Text class={`@Layout.viewport w-xxl ${packClass("TooltipCard", "stat-label")}`}>
                    {s().label}
                  </Text>
                  <Text class={`${packClass("TooltipCard", "stat-value")} whitespace-nowrap`}>
                    {s().value}
                  </Text>
                </View>
              )}
            </For>
          </View>
        </View>
      </Show>
      <View
        class={`group/card relative ${packClass("TooltipCard", "tier")} w-pane-sm max-w-full gap-sm @max-reflow/tooltip-card-body:w-auto overflow-hidden ${packClass("Panel", "frame", "tight")} ${tiered() ? packClass("Card", "rarity", rarityOf(tier())) : ""}`}
        data-common={tier() === "common"}
        data-uncommon={tier() === "uncommon"}
        data-rare={tier() === "rare"}
        data-epic={tier() === "epic"}
        data-legendary={tier() === "legendary"}
        data-mythic={tier() === "mythic"}
      >
        <Show when={tiered()}>
          <View class={`absolute inset-x-0 top-0 h-xl ${packClass("TooltipCard", "wash")} pointer-events-none`} />
          <View class={`absolute inset-x-0 top-0 h-line-thick ${packClass("TooltipCard", "edge")} pointer-events-none`} />
        </Show>
        <View class="relative flex-row items-center gap-y-2 gap-x-3 w-full">
          <Show when={props.image || props.icon}>
            <View class={`@Layout.content flex-row items-center justify-center size-xl clip-octagon overflow-hidden ${packClass("Tile", "frame")} ${tiered() ? packClass("Tile", "rarity", rarityOf(tier())) : ""}`}>
              <Show when={props.image} fallback={
                <Icon class={`relative ${packClass("TooltipCard", "icon")} size-3/5`} name={props.icon} />
              }>
                <Image class="relative size-full " src={props.image} />
              </Show>
            </View>
          </Show>
          <View class="@Layout.fill gap-0.5">
            <Text class={packClass("TooltipCard", "title")}>
              {props.title}
            </Text>
            <Show when={props.subtitle}>
              <View class="flex-row flex-wrap items-center gap-y-0.5 gap-x-2 mt-0.5">
                <View class="flex-row items-center gap-1 ">
                  <Show when={tier()}>
                    <View class={`${packClass("TooltipCard", "pip")} size-dot-lg`} />
                  </Show>
                  <Show when={tier() && tier() !== "common"}>
                    <View class={`${packClass("TooltipCard", "pip")} size-dot-lg`} />
                  </Show>
                  <Show when={tier() === "rare" || tier() === "epic" || tier() === "legendary" || tier() === "mythic"}>
                    <View class={`${packClass("TooltipCard", "pip")} size-dot-lg`} />
                  </Show>
                  <Show when={tier() === "epic" || tier() === "legendary" || tier() === "mythic"}>
                    <View class={`${packClass("TooltipCard", "pip")} size-dot-lg`} />
                  </Show>
                  <Show when={tier() === "legendary" || tier() === "mythic"}>
                    <View class={`${packClass("TooltipCard", "pip")} size-dot-lg`} />
                  </Show>
                  <Show when={tier() === "mythic"}>
                    <View class={`${packClass("TooltipCard", "pip")} size-dot-lg`} />
                  </Show>
                </View>
                <Text class={packClass("TooltipCard", "subtitle")}>
                  {props.subtitle}
                </Text>
              </View>
            </Show>
          </View>
        </View>
        <View class={`w-full h-line ${packClass("TooltipCard", "rule")} relative`} role="separator" />
        <Show when={props.stats.length}>
          <View class="gap-y-0 gap-x-0.5 w-full p-0">
            <For each={props.stats}>
              {(s, i) => (
                <View class={statRow} data-last={i() === props.stats.length - 1} data-change-removed={(s().change) === "removed"}>
                  <Text class={`@Layout.viewport w-xxl ${packClass("TooltipCard", "stat-label")}`}>
                    {s().label}
                  </Text>
                  <Text class={`${packClass("TooltipCard", "stat-value")} whitespace-nowrap`}>
                    {s().value}
                  </Text>
                  <Show when={s().change === "added" || s().change === "removed"} fallback={
                    <Show when={(s().delta ?? 0) !== 0}>
                      <View class={`flex-row items-center @Layout.content justify-end ${packClass("TooltipCard", "delta")} gap-0.5`} data-good={s().better ? (s().delta ?? 0) < 0 : (s().delta ?? 0) > 0} data-bad={s().better ? (s().delta ?? 0) > 0 : (s().delta ?? 0) < 0}>
                        <Icon name="play" class="size-dot-lg -rotate-90 data-bad:rotate-90" data-bad={(s().delta ?? 0) < 0} />
                        <Text class={`${packClass("TooltipCard", "delta-value")} whitespace-nowrap`}>
                          {s().deltaText}
                        </Text>
                      </View>
                    </Show>
                  }>
                    <Badge tone={s().change === "added" ? "success" : "neutral"} variant="soft">
                      {s().change === "added" ? t("tooltip.change.added") : t("tooltip.change.removed")}
                    </Badge>
                  </Show>
                </View>
              )}
            </For>
          </View>
        </Show>
        <Show when={props.body}>
          <Text class={packClass("TooltipCard", "body")}>{props.body}</Text>
        </Show>
        <Show when={props.footer}>
          <Text class={packClass("TooltipCard", "footer")}>
            {props.footer}
          </Text>
        </Show>
        <Show when={props.hints.length}>
          <View class={`flex-row flex-wrap items-center gap-y-1 gap-x-3 w-full pt-2 pb-0 ${packClass("TooltipCard", "hints")} px-0`}>
            <For each={props.hints}>
              {(h) => (
                <View class={`flex-row items-center ${packClass("TooltipCard", "hint")} p-0 gap-1`}>
                  <Show when={h().action}>
                    <Text glyph={h().action} class={keyCap} />
                  </Show>
                  <Text class={`whitespace-nowrap ${packClass("TooltipCard", "hint-text")}`}>{h().text}</Text>
                </View>
              )}
            </For>
          </View>
        </Show>
      </View>
    </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<TooltipCardProps>> = {
  default: {"title":"Ember Blade","subtitle":"Legendary sword","rarity":"legendary","icon":"sword","image":0,"body":"Burns on hit for 12 fire damage over 3 seconds. Two-handed.","stats":[{"id":"dmg","label":"Damage","value":"42–58","delta":12,"deltaText":"+12","better":false},{"id":"speed","label":"Attack speed","value":"1.1","delta":-0.2,"deltaText":"−0.2","better":false},{"id":"cd","label":"Cooldown","value":"4 s","delta":0,"deltaText":"","better":true}],"compareTitle":"Equipped","compareStats":[{"id":"dmg","label":"Damage","value":"30–46"},{"id":"speed","label":"Attack speed","value":"1.3"},{"id":"cd","label":"Cooldown","value":"4 s"}],"footer":"Sell for 120","hints":[{"id":"equip","text":"Equip","action":"confirm"}]},
  comparison: {"title":"The Ember Blade of the Last Watcher of the Ninefold Gate","stats":[{"id":"damage","label":"Damage against expedition guardians","value":"58","delta":12,"deltaText":"+12","better":false},{"id":"cooldown","label":"Recovery time after a charged attack","value":"3 s","delta":-1,"deltaText":"−1 s","better":true},{"id":"fire","label":"Resistance to burning ground in the northern territories","value":"8%","change":"added"},{"id":"poison","label":"Resistance to poison from creatures of the Sunken Kingdom","value":"12%","change":"removed"}],"compareTitle":"Equipped","compareStats":[{"id":"damage","label":"Damage against expedition guardians","value":"46"},{"id":"cooldown","label":"Recovery time after a charged attack","value":"4 s"},{"id":"poison","label":"Resistance to poison from creatures of the Sunken Kingdom","value":"12%"}]},
};
