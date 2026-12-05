import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";
import "./item-card.en.strings.ts";

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph-lg ${packClass("ItemCard", "key-cap")}`;

/** A change chip: the delta in the trend's colour with its triangle; plain (no trend) it is muted type with no ground. */
const deltaChip =
  `group/delta flex-row items-center ${packClass("ItemCard", "delta")} py-0.5 px-1.5 gap-0.5`;

export interface ItemCardProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The item's name. */
  name: string;
  /** Its icon in the style's or the game's atlas, drawn large at the top. */
  icon: string;
  /** A painted picture of the item (og.load.texture) shown large in place of its icon; 0 shows the icon. */
  art: Texture | 0;
  /** common, uncommon, rare, epic, legendary or mythic; the name and the art take its ink. Empty is common. */
  rarity: string;
  /** The rarity and kind line as the game words it (Legendary · Longsword), a kicker over the name in the rarity's ink. */
  kind: string;
  /** A line under the name as the game words it (One-handed · Item level 60); empty hides it. */
  line?: string;
  /** The headline figure, zero or one row of { id, icon, label, value, delta, trend, current }: value is this item's figure, current the equipped one's; trend is up, down or none; delta and current are text, empty hides them. */
  lead: ReadonlyArray<{ id: string; icon: string; label: string; value: string; delta: string; trend: string; current: string }>;
  /** The other figures, keyed rows of { id, icon, label, value, delta, trend, current } as in `lead`; empty hides the table. Narrow, the current column is dropped. */
  stats: ReadonlyArray<{ id: string; icon: string; label: string; value: string; delta: string; trend: string; current: string }>;
  /** The flavour text; empty hides it. Hidden on narrow cards. */
  lore: string;
  /** The main button's text (Equip, Use); empty hides it. */
  primary: string;
  /** The second button's text (Drop, Sell); empty hides it. */
  secondary: string;
  /** The main button is enabled; false disables it and the `details` action. Default true. */
  canPrimary?: boolean;
  /** The second button is enabled; false disables it. Default true. */
  canSecondary?: boolean;
  /** Why the main button is refused, as the game words it (Requires level 40); shown in red over the buttons while canPrimary is false. */
  reason?: string;
  /** The second button pressed: the event only. */
  onDiscard?: (e: UiEvent) => void;
  /** The main button pressed, or the `details` action (X, pad Y) anywhere on the card while the main button is shown and enabled: the event only. */
  onEquip?: (e: UiEvent) => void;
}

/**
 * One item in detail for the player to weigh up: name, rarity, figures
 * compared with what is equipped, lore, and up to two actions (equip, drop).
 * Its art large over a glow of its rarity, the rarity
 * and kind as a kicker in the rarity's ink over the name, the headline
 * figure large with its change against what is equipped, the other figures
 * as rows (this, change, now), the lore under a rule of the rarity, and up
 * to two buttons, with the reason the main one is refused in words. The
 * game words every figure and decides the trend; the card reports equip
 * (the main button, X or pad Y) and discard (the second button). It fills
 * the height it is given: the figures and the lore scroll when needed; the
 * buttons stay at its foot; the art and the name scroll with the figures.
 * Narrow, the art sits in a socket beside the name and the rows drop the
 * equipped column.
 *
 * Dropped against the .svelte: the art's drop-shadow filter and the hero
 * glow's radial shape (a linear wash stands in; filters and radial
 * gradients have no surface here).
 *
 * Also known as: item tooltip, item details, item inspector, loot card, gear comparison, equipment card, item info.
 */
export function ItemCard(props: ItemCardProps) {
  const tier = () => props.rarity || "common";
  const tiered = () => tier() !== "common";
  const canPrimary = () => props.canPrimary ?? true;
  const canSecondary = () => props.canSecondary ?? true;
  return (
    <View
      class={`@container/item-card-body group/card relative self-center @Layout.pane w-pane-lg max-w-full ${packClass("ItemCard", "root")} max-h-full gap-3 ${packClass("Panel", "frame")} ${packClass("Card", "rarity", tiered() ? tier() : undefined)} ${props.class ?? ""}`}
      label={props.name}
      onAction={props.primary && canPrimary() ? { details: (e) => props.onEquip?.(e) } : undefined}
      data-tier-common={tier() === "common"}
      data-tier-uncommon={tier() === "uncommon"}
      data-tier-rare={tier() === "rare"}
      data-tier-epic={tier() === "epic"}
      data-tier-legendary={tier() === "legendary"}
      data-tier-mythic={tier() === "mythic"}
    >
      <View class={`absolute inset-x-panel-tight top-sm h-dot ${packClass("ItemCard", "tier-rail")} pointer-events-none`} />
      <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="gap-2">
        <View class="w-full gap-0 @max-reflow/item-card-body:flex-row @max-reflow/item-card-body:items-center @max-reflow/item-card-body:gap-2">
          <View class={`group/hero justify-center items-center w-full ${packClass("ItemCard", "hero")} gap-2 @max-reflow/item-card-body:relative @max-reflow/item-card-body:@Layout.content @max-reflow/item-card-body:w-auto`}>
            <View class={`absolute inset-0 ${packClass("ItemCard", "hero-wash")} @max-reflow/item-card-body:hidden`} />
            <View class={`absolute inset-0 ${packClass("ItemCard", "hero-glow")} @max-reflow/item-card-body:hidden`} />
            <Show when={props.art} fallback={
              <Icon class="relative size-4xl my-lg @max-reflow/item-card-body:size-icon-art @max-reflow/item-card-body:my-0" name={props.icon} />
            }>
              <Image class="relative object-contain size-4xl my-lg @max-reflow/item-card-body:size-icon-art @max-reflow/item-card-body:my-0" src={props.art} />
            </Show>
          </View>
          <View class={`min-h-control pt-2 pb-1 ${packClass("ItemCard", "heading")} w-full px-4 gap-0.5 @max-reflow/item-card-body:@Layout.fill @max-reflow/item-card-body:p-0`}>
            <Show when={props.kind}>
              <Text class={`${packClass("ItemCard", "kind")} @max-reflow/item-card-body:whitespace-nowrap @max-reflow/item-card-body:text-ellipsis @max-reflow/item-card-body:overflow-hidden`} label={props.kind}>
                {props.kind}
              </Text>
            </Show>
            <Text class={`${packClass("ItemCard", "name")} @max-reflow/item-card-body:line-clamp-2 @max-reflow/item-card-body:overflow-hidden`} label={props.name}>
              {props.name}
            </Text>
            <Show when={props.line}>
              <Text class={`${packClass("ItemCard", "line")} @max-reflow/item-card-body:whitespace-nowrap @max-reflow/item-card-body:text-ellipsis @max-reflow/item-card-body:overflow-hidden`} label={props.line}>
                {props.line}
              </Text>
            </Show>
          </View>
        </View>
        <For each={props.lead}>
          {(s) => (
            <View class={`flex-row flex-wrap items-end py-2 px-3 gap-x-3 gap-y-0.5 ${packClass("Well", "frame")}`} label={s().label}>
              <View class="@Layout.viewport gap-0.5">
                <Text class={packClass("ItemCard", "kicker")}>{s().label}</Text>
                <View class="flex-row items-center flex-wrap gap-1">
                  <Text class={`${packClass("ItemCard", "value")} whitespace-nowrap`}>
                    {s().value}
                  </Text>
                  <Show when={s().delta}>
                    <View class={deltaChip} data-trend-down={(s().trend) === "down"} data-trend-up={(s().trend) === "up"}>
                      <Icon name="play" class="hidden size-dot-lg group-data-trend-up/delta:flex -rotate-90 group-data-trend-down/delta:flex group-data-trend-down/delta:rotate-90" />
                      <Text class="whitespace-nowrap ">{s().delta}</Text>
                    </View>
                  </Show>
                </View>
              </View>
              <Show when={s().current}>
                <View class="ms-auto items-end text-end gap-0.5">
                  <Text class={packClass("ItemCard", "kicker")}>
                    {t("rpg.card.current")}
                  </Text>
                  <Text class={`${packClass("ItemCard", "current")} whitespace-nowrap`}>
                    {s().current}
                  </Text>
                </View>
              </Show>
            </View>
          )}
        </For>
        <Show when={props.stats.length}>
          <View role="table" label={props.name}>
            <View class="flex-row items-center gap-y-0.5 gap-x-1 py-0.5 @max-reflow/item-card-body:hidden" role="row">
              <Text class={`${packClass("ItemCard", "kicker")} @Layout.fill items-center ps-7`} role="columnheader" label={t("rpg.card.stat")} />
              <View class="flex-row items-center ms-auto gap-1">
                <Text class={`${packClass("ItemCard", "kicker")} text-end whitespace-nowrap w-lg`} role="columnheader">
                  {t("rpg.card.this")}
                </Text>
                <View class="w-xl" />
                <Text class={`${packClass("ItemCard", "kicker")} text-end whitespace-nowrap w-xxl @max-reflow/item-card-body:hidden`} role="columnheader">
                  {t("rpg.card.current")}
                </Text>
              </View>
            </View>
            <For each={props.stats}>
              {(s) => (
                <View class={`flex-row items-center gap-y-0.5 gap-x-1 ${packClass("ItemCard", "stat-row")} flex-wrap min-h-control py-1`} role="row">
                  <View class={`flex-row items-center @Layout.viewport w-xl ${packClass("ItemCard", "stat-label")} gap-1`}>
                    <Icon class="size-icon-lg" name={s().icon} />
                    <Text class={`${packClass("ItemCard", "stat-name")} whitespace-nowrap`} role="rowheader">{s().label}</Text>
                  </View>
                  <View class="flex-row items-center ms-auto gap-1">
                    <Text class={`${packClass("ItemCard", "stat-value")} w-lg text-end whitespace-nowrap`} role="cell">
                      {s().value}
                    </Text>
                    <View class="flex-row items-center justify-center w-xl " role="cell">
                      <Show when={s().delta}>
                        <View class={deltaChip} data-trend-down={(s().trend) === "down"} data-trend-up={(s().trend) === "up"}>
                          <Icon name="play" class="hidden size-dot-lg group-data-trend-up/delta:flex -rotate-90 group-data-trend-down/delta:flex group-data-trend-down/delta:rotate-90" />
                          <Text class="whitespace-nowrap ">{s().delta}</Text>
                        </View>
                      </Show>
                    </View>
                    <Text class={`${packClass("ItemCard", "stat-current")} w-xxl text-end whitespace-nowrap @max-reflow/item-card-body:hidden`} role="cell">
                      {s().current}
                    </Text>
                  </View>
                </View>
              )}
            </For>
          </View>
        </Show>
        <Show when={props.lore}>
          <View class={`ps-2 ${packClass("ItemCard", "lore-rule")} gap-2 @max-reflow/item-card-body:hidden`}>
            <Text class={packClass("ItemCard", "lore")}>
              {props.lore}
            </Text>
          </View>
        </Show>
      </Scroll>
      <Show when={props.primary || props.secondary}>
        <View class={`w-full pt-2 ${packClass("ItemCard", "footer")} gap-1`}>
          <Show when={props.primary && !canPrimary() && props.reason}>
            <Text class={packClass("ItemCard", "reason")} role="status">{props.reason}</Text>
          </Show>
          <View class="flex-row items-center w-full gap-1">
            <Show when={props.primary}>
              <Button variant="primary" size="lg" class={`@Layout.action.primary gap-1`} disabled={!canPrimary()} label={props.primary} onPress={(e) => props.onEquip?.(e)}>
                <Text glyph="details" class={keyCap} />
                <Text>{props.primary}</Text>
              </Button>
            </Show>
            <Show when={props.secondary}>
              <Button size="lg" class={`@Layout.action gap-1 @max-reflow/item-card-body:min-h-control`} disabled={!canSecondary()} onPress={(e) => props.onDiscard?.(e)}>
                <Text>{props.secondary}</Text>
              </Button>
            </Show>
          </View>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<ItemCardProps>> = {
  default: {"name":"Emberwake Blade","icon":"sword","art":0,"rarity":"legendary","kind":"Legendary · Longsword","lead":[{"id":"dmg","icon":"sword","label":"Damage","value":"12–20","delta":"+4","trend":"up","current":"8–16"}],"stats":[{"id":"crit","icon":"star","label":"Critical chance","value":"12%","delta":"+4%","trend":"up","current":"8%"},{"id":"res","icon":"shield","label":"Spell resistance","value":"+10%","delta":"−5%","trend":"down","current":"+15%"}],"line":"One-handed · Item level 60","lore":"Forged in a dying star.","primary":"Equip","secondary":"Drop","canPrimary":true,"canSecondary":true},
  plain: {"name":"Bread","icon":"apple","art":0,"rarity":"common","kind":"Common · Food","lead":[],"stats":[],"lore":"","primary":"Use","secondary":"","canPrimary":true,"canSecondary":false},
  refused: {"name":"Staff of the Drowned Choir and the Last Hymn","icon":"drop","art":0,"rarity":"epic","kind":"Epic · Staff","line":"Two-handed","lead":[{"id":"sp","icon":"star","label":"Spell power","value":"38","delta":"−6","trend":"down","current":"44"}],"stats":[{"id":"int","icon":"star","label":"Intellect","value":"+18","delta":"+2","trend":"up","current":"+16"}],"lore":"","primary":"Equip","secondary":"Drop","canPrimary":false,"canSecondary":true,"reason":"Requires level 40"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"details":"Equip"} as const;
