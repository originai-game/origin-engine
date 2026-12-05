import { For, Show, Text, View, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { GameTile } from "../base/game-tile";
import "./tooltip-card.en.strings.ts";

const RARITIES = ["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const;
const rarityOf = (r: string | undefined) => (r && RARITIES.includes(r as never) ? r : "common");

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph-lg ${packClass("TooltipCard", "key-cap")}`;

/** One stat row of either card: its words at the start, its figure (and change) at the end. */
const statRow = "flex-row flex-wrap items-baseline justify-end w-full gap-x-2 gap-y-0.5 py-1";

export interface TooltipCardProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The title, in its rarity's colour. */
  title: string;
  /** A line under it (Legendary sword, Passive); empty: none. */
  subtitle: string;
  /** none, common, uncommon, rare, epic, legendary or mythic: the title's ink, the plate's rim and the glow behind its heading, and its diamond pips (one to six, so no tier is told by colour alone; none or an unknown word draws one). Pips show only with a `subtitle`; empty draws none. */
  rarity: string;
  /** An icon beside the title when there is no image; empty: none. */
  icon: string;
  /** An art slot beside the title (an item or ability texture handle, 1:1); 0: the icon. */
  image: Texture | 0;
  /** The body text; empty: none. */
  body: string;
  /** Keyed { id, label, value, delta, deltaText, better, change? } comparison facts supplied by the game. Signed delta and its arrow describe the numeric direction (0 or absent hides the delta; deltaText is the words shown); better true means lower is better, flipping the colours. Optional change is added or removed; absent means both items have the stat. Added shows the value and the word Added in green; removed shows the compared value muted and the word Removed. Presence is translated and exposed as data-change, never inferred from strings. Empty hides the rows. */
  stats: ReadonlyArray<{ id: string; label: string; value: string; delta?: number; deltaText?: string; better?: boolean; change?: string }>;
  /** The heading over a second, plainer plate of what is equipped (Equipped); empty draws none. */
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
 * hints. A compact plate rimmed in its rarity: the heading over a glow of
 * that rarity (its icon in a slot, the title in the rarity's ink, the
 * one-to-six diamond pips and the line under it), a ruled list of its stats
 * (label, figure, a triangle and the signed change in the better green or
 * the worse red, an added or removed stat said in words), the body, a
 * footer line and the action hints with their key caps; what is equipped
 * stands beside it on a plainer plate, and under it on a narrow screen. A
 * long name or stat wraps between words. Read only.
 *
 * Also known as: item tooltip, hover card, item comparison, stat tooltip, ability tooltip, popover, item info.
 */
export function TooltipCard(props: TooltipCardProps) {
  const tier = () => props.rarity;
  const tiered = () => RARITIES.includes(tier() as never);
  /** One pip per tier from common (one) to mythic (six); none or an unknown word one, empty none. */
  const pips = () => (tier() ? RARITIES.indexOf(rarityOf(tier()) as never) + 1 : 0);
  return (
    <View class={`@container/tooltip-card-body w-full max-w-full @Layout.text ${props.class ?? ""}`}>
      <View class="flex-row flex-wrap items-start max-w-full gap-2 @max-reflow/tooltip-card-body:flex-col-reverse @max-reflow/tooltip-card-body:flex-nowrap @max-reflow/tooltip-card-body:items-stretch" role="tooltip" label={props.title} description={props.body}>
        <Show when={props.compareTitle !== ""}>
          <View class={`w-pane-xs max-w-full gap-sm mt-xl p-panel-tight @max-reflow/tooltip-card-body:w-auto @max-reflow/tooltip-card-body:mt-0 ${packClass("TooltipCard", "compare")}`}>
            <Text class={packClass("TooltipCard", "compare-title")}>{props.compareTitle}</Text>
            <View class={`w-full ${packClass("TooltipCard", "rule")}`} role="separator" />
            <View class="w-full">
              <For each={props.compareStats}>
                {(s) => (
                  <View class={statRow}>
                    <Text class={`@Layout.viewport w-xxl ${packClass("TooltipCard", "stat-label")}`}>{s().label}</Text>
                    <Text class={`whitespace-nowrap ${packClass("TooltipCard", "stat-value")}`}>{s().value}</Text>
                  </View>
                )}
              </For>
            </View>
          </View>
        </Show>
        <View class={`relative w-pane-sm max-w-full @max-reflow/tooltip-card-body:w-auto ${packClass("TooltipCard", "plate", tiered() ? rarityOf(tier()) : undefined)}`}>
          <View class="relative flex-row items-center w-full gap-3 px-panel-tight pt-panel-tight pb-3">
            <Show when={tiered()}>
              <View class={`absolute inset-0 pointer-events-none ${packClass("TooltipCard", "glow", rarityOf(tier()))}`} />
            </Show>
            <Show when={props.image || props.icon}>
              <GameTile size="sm" icon={props.icon} image={props.image} rarity={tiered() ? rarityOf(tier()) : ""} label={props.title} />
            </Show>
            <View class="@Layout.fill gap-1">
              <Text class={packClass("TooltipCard", "title", tiered() ? rarityOf(tier()) : undefined)}>{props.title}</Text>
              <Show when={props.subtitle}>
                <View class="flex-row flex-wrap items-center gap-x-2 gap-y-0.5">
                  <View class="flex-row items-center gap-1.5 ps-0.5">
                    <For each={Array.from({ length: pips() }, (_, i) => i)}>
                      {() => <View class={`size-dot ${packClass("TooltipCard", "pip", tiered() ? rarityOf(tier()) : undefined)}`} />}
                    </For>
                  </View>
                  <Text class={packClass("TooltipCard", "subtitle")}>{props.subtitle}</Text>
                </View>
              </Show>
            </View>
          </View>
          <View class={`w-full ${packClass("TooltipCard", "rule")}`} role="separator" />
          <View class="w-full gap-sm px-panel-tight pt-2 pb-panel-tight">
            <Show when={props.stats.length}>
              <View class="w-full">
                <For each={props.stats}>
                  {(s) => {
                    const delta = () => s().delta ?? 0;
                    const good = () => (s().better ? delta() < 0 : delta() > 0);
                    return (
                      <View class={statRow} data-removed={s().change === "removed"}>
                        <Text class={`@Layout.viewport w-xxl ${packClass("TooltipCard", "stat-label")}`} data-removed={s().change === "removed"}>{s().label}</Text>
                        <Text class={`whitespace-nowrap ${packClass("TooltipCard", "stat-value")}`} data-removed={s().change === "removed"}>{s().value}</Text>
                        <Show when={s().change === "added" || s().change === "removed"} fallback={
                          <Show when={delta() !== 0}>
                            <View class={`@Layout.content flex-row items-center gap-1 ${packClass("TooltipCard", "delta")}`} data-good={good()} data-bad={!good()}>
                              <View class={`size-0 ${packClass("TooltipCard", "triangle")}`} data-rise-good={delta() > 0 && good()} data-rise-bad={delta() > 0 && !good()} data-fall-good={delta() < 0 && good()} data-fall-bad={delta() < 0 && !good()} />
                              <Text class="whitespace-nowrap">{s().deltaText}</Text>
                            </View>
                          </Show>
                        }>
                          <Text class={`@Layout.content whitespace-nowrap ${packClass("TooltipCard", "change")}`} data-added={s().change === "added"}>
                            {s().change === "added" ? t("tooltip.change.added") : t("tooltip.change.removed")}
                          </Text>
                        </Show>
                      </View>
                    );
                  }}
                </For>
              </View>
            </Show>
            <Show when={props.body}>
              <Text class={packClass("TooltipCard", "body")}>{props.body}</Text>
            </Show>
            <Show when={props.footer}>
              <Text class={packClass("TooltipCard", "footer")}>{props.footer}</Text>
            </Show>
            <Show when={props.hints.length}>
              <View class={`w-full ${packClass("TooltipCard", "rule")}`} role="separator" />
              <View class="flex-row flex-wrap items-center w-full gap-x-4 gap-y-1">
                <For each={props.hints}>
                  {(h) => (
                    <View class={`flex-row items-center gap-2 ${packClass("TooltipCard", "hint")}`}>
                      <Show when={h().action}>
                        <Text glyph={h().action} class={keyCap} />
                      </Show>
                      <Text class="whitespace-nowrap">{h().text}</Text>
                    </View>
                  )}
                </For>
              </View>
            </Show>
          </View>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<TooltipCardProps>> = {
  default: {"title":"Ember Blade","subtitle":"Legendary sword","rarity":"legendary","icon":"sword","image":0,"body":"Burns on hit for 12 fire damage over 3 seconds. Two-handed.","stats":[{"id":"dmg","label":"Damage","value":"42–58","delta":12,"deltaText":"+12","better":false},{"id":"speed","label":"Attack speed","value":"1.1","delta":-0.2,"deltaText":"−0.2","better":false},{"id":"cd","label":"Cooldown","value":"4 s","delta":0,"deltaText":"","better":true}],"compareTitle":"Equipped","compareStats":[{"id":"dmg","label":"Damage","value":"30–46"},{"id":"speed","label":"Attack speed","value":"1.3"},{"id":"cd","label":"Cooldown","value":"4 s"}],"footer":"Sell for 120","hints":[{"id":"equip","text":"Equip","action":"confirm"}]},
  comparison: {"title":"The Ember Blade of the Last Watcher of the Ninefold Gate","stats":[{"id":"damage","label":"Damage against expedition guardians","value":"58","delta":12,"deltaText":"+12","better":false},{"id":"cooldown","label":"Recovery time after a charged attack","value":"3 s","delta":-1,"deltaText":"−1 s","better":true},{"id":"fire","label":"Resistance to burning ground in the northern territories","value":"8%","change":"added"},{"id":"poison","label":"Resistance to poison from creatures of the Sunken Kingdom","value":"12%","change":"removed"}],"compareTitle":"Equipped","compareStats":[{"id":"damage","label":"Damage against expedition guardians","value":"46"},{"id":"cooldown","label":"Recovery time after a charged attack","value":"4 s"},{"id":"poison","label":"Resistance to poison from creatures of the Sunken Kingdom","value":"12%"}]},
};
