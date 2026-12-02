import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { SwitchPrimitive } from "../../controls/switch";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { Spinner } from "../base/spinner";
import "./economy.en.strings.ts";

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph-lg ${packClass("RpgTrade", "key-cap")}`;

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "common");

/** One good's row: its rarity on the leading edge, lit by the hover ground and the pack's selected row when chosen. */
const goodRow =
  (selected: boolean) =>
  `group/row w-full min-h-control pe-2 ps-3 py-1 ${packClass("RpgTrade", "row")} ${selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")} ${packClass("RpgTrade", "row-state")}`;

export interface RpgTradeProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The merchant or trade title; empty uses Trade. */
  title?: string;
  /** buy or sell. The game changes this in response to switchMode and supplies that side's goods and prices. Default "buy". */
  mode?: string;
  /** The player's balance as the game words it; empty hides it. */
  wallet?: string;
  /** Keyed { id, name, icon, stock, description, price, was, after, available, reason, rarity }. stock, price (the total), was (the struck price before a discount, empty none) and after (the balance once paid, empty hides it) are game-formatted strings; available includes balance, capacity, quantity and legality checks; rarity (common … mythic, empty common) colours the row's edge, the socket and the name. Default []. */
  goods?: ReadonlyArray<{ id: string; name: string; icon: string; stock: string; description: string; price: string; was: string; after: string; available: boolean; reason: string; rarity: string }>;
  /** The inspected good's id. Unavailable goods remain selectable so their restriction can be read. */
  selected?: string;
  /** Goods are loading; selection and transactions are disabled. Default false. */
  loading?: boolean;
  /** A transaction is pending; selection, mode switching and transactions are disabled. Default false. */
  busy?: boolean;
  /** The game's transaction failure, kept visible alongside the selection. */
  error?: string;
  /** The buy event, with the row's key where it comes from a row. */
  onBuy?: (e: UiEvent, key?: string) => void;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The sell event, with the row's key where it comes from a row. */
  onSell?: (e: UiEvent, key?: string) => void;
  /** The switchMode event, with the row's key where it comes from a row. */
  onSwitchMode?: (e: UiEvent, key?: string) => void;
}

/**
 * A merchant: a band with the merchant's name, the Buy / Sell switch and
 * the purse; an alert when a deal failed; the goods as rows (the item's
 * icon in a socket, its rarity on the row's edge and in its name, its stock
 * or why it cannot be had, and its price, a discount struck before it);
 * and at the foot the selected good with its total, the balance after, and
 * Buy or Sell. The game decides every price and verdict; the panel reports
 * choose, switchMode, buy and sell, each with the good's key.
 *
 * Dropped against the .svelte: the purse coin's radial sheen (a flat gold
 * disc stands in; radial gradients have no surface here), the socket's
 * rarity rim (the rarity tints the socket's ground instead), and the
 * chosen row's wash gradient and inset rim (a flat wash and the leading
 * edge stand in; a cut element takes one bg colour and no box shadow).
 */
export function RpgTrade(props: RpgTradeProps) {
  const goods = () => props.goods ?? [];
  const mode = () => props.mode ?? "buy";
  const selling = () => mode() === "sell";
  const locked = () => (props.loading ?? false) || (props.busy ?? false);
  return (
    <View
      class={`@container/trade-body relative @Layout.fill gap-3 ${packClass("RpgTrade", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title || t("rpg.trade.title")}
      busy={locked()}
    >
      <View class={`absolute start-lg end-3/10 top-0 h-line ${packClass("RpgTrade", "sheen")} pointer-events-none`} />
      <View class={`flex-row flex-wrap items-end min-h-control ${packClass("RpgTrade", "header")} w-full py-1 px-4 gap-3`}>
        <View class="@Layout.fill gap-0.5 @max-reflow/trade-body:@Layout.break">
          <Text class={`${packClass("RpgTrade", "kicker")} whitespace-nowrap`}>
            {t("rpg.trade.kicker")}
          </Text>
          <Text class={packClass("RpgTrade", "title")}>
            {props.title || t("rpg.trade.title")}
          </Text>
        </View>
        <SwitchPrimitive.Root
          class={`flex-row items-center min-h-control ${packClass("RpgTrade", "mode")} p-0.5 gap-0.5`}
          checked={selling()}
          label={selling() ? t("rpg.trade.toBuy") : t("rpg.trade.toSell")}
          disabled={locked()}
          onCheckedChange={(_checked, details) => props.onSwitchMode?.(details.event!)}
        >
          <Text class={`${packClass("RpgTrade", "mode-option")} py-1 px-2`} data-on={!selling()}>
            {t("rpg.trade.buy")}
          </Text>
          <Text class={`${packClass("RpgTrade", "mode-option")} py-1 px-2`} data-on={selling()}>
            {t("rpg.trade.sell")}
          </Text>
        </SwitchPrimitive.Root>
        <Show when={props.wallet}>
          <Badge tone="gold" variant="soft" class={packClass("RpgTrade", "gold")}>
            <Icon class="size-icon-xs" name="coin" />
            <Text class="whitespace-nowrap">{props.wallet}</Text>
          </Badge>
        </Show>
      </View>
      <Show when={props.error}>
        <Text class={`${packClass("RpgTrade", "error")} py-1 px-2`} role="alert">
          {props.error}
        </Text>
      </Show>
      <Show when={locked()}>
        <View class={`flex-row items-center p-2 gap-2 ${packClass("Well", "frame")}`} role="status">
          <Spinner name={(props.busy ?? false) ? t("rpg.economy.busy") : t("rpg.economy.loading")} />
          <Text class="">{(props.busy ?? false) ? t("rpg.economy.busy") : t("rpg.economy.loading")}</Text>
        </View>
      </Show>
      <Show when={goods().length} fallback={
        <Show when={!(props.loading ?? false)}>
          <EmptyState icon="coin" title={t("rpg.trade.empty")} />
        </Show>
      }>
        <Scroll class="@Layout.fill mask-scroll-y" contentClass={`gap-1.5 ${packClass("List", "cascade")}`} role="listbox" label={selling() ? t("rpg.trade.sell") : t("rpg.trade.buy")}>
          <For each={goods()}>
            {(good) => {
              const tier = () => rarityOf(good().rarity);
              return (
              <View
                class={goodRow(good().id === props.selected)}
                role="option"
                selected={good().id === props.selected}
                disabled={locked()}
                label={good().name}
                onPress={(e) => props.onChoose?.(e, good().id)}
                data-not-available={!good().available}
                data-tier-uncommon={tier() === "uncommon"}
                data-tier-rare={tier() === "rare"}
                data-tier-epic={tier() === "epic"}
                data-tier-legendary={tier() === "legendary"}
                data-tier-mythic={tier() === "mythic"}
              >
                <View class="@Layout.grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-2 gap-y-0.5 w-full">
                  <View class={`relative flex-row items-center justify-center size-control ${packClass("RpgTrade", "icon-well")} @max-reflow/trade-body:row-span-2 ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}>
                    <Icon class={`relative size-icon-lg ${packClass("RpgTrade", "icon")}`} name={good().icon} />
                  </View>
                  <View class="@Layout.fill items-start text-start gap-0.5">
                    <Text class={packClass("RpgTrade", "name")} label={good().name}>
                      {good().name}
                    </Text>
                    <Show when={!good().available} fallback={
                      <Text class={packClass("RpgTrade", "stock")}>
                        {good().stock}
                      </Text>
                    }>
                      <Text class={packClass("RpgTrade", "reason")}>
                        {good().reason || t("rpg.economy.unavailable")}
                      </Text>
                    </Show>
                  </View>
                  <View class={`flex-row items-baseline ${packClass("RpgTrade", "price")} gap-1 @max-reflow/trade-body:col-[2] @max-reflow/trade-body:justify-self-start`}>
                    <Show when={good().was}>
                      <Text class={`${packClass("RpgTrade", "was")} whitespace-nowrap`} label={t("rpg.trade.was", { price: good().was })}>
                        {good().was}
                      </Text>
                    </Show>
                    <Text class={`whitespace-nowrap ${packClass("RpgTrade", "price-value")}`}>{good().price}</Text>
                  </View>
                </View>
              </View>
              );
            }}
          </For>
        </Scroll>
        <Show when={!props.selected}>
          <Text class={`${packClass("RpgTrade", "hint")} text-center p-4`}>
            {t("rpg.trade.choose")}
          </Text>
        </Show>
        <For each={goods()}>
          {(good) => {
            const tier = () => rarityOf(good().rarity);
            return (
            <Show when={good().id === props.selected}>
              <View
                class={`group/row w-full pt-2 ${packClass("RpgTrade", "detail")} gap-2`}
                label={good().name}
                data-tier-uncommon={tier() === "uncommon"}
                data-tier-rare={tier() === "rare"}
                data-tier-epic={tier() === "epic"}
                data-tier-legendary={tier() === "legendary"}
                data-tier-mythic={tier() === "mythic"}
              >
                <View class="flex-row items-center w-full gap-2 @max-reflow/trade-body:flex-wrap">
                  <View class={`relative flex-row items-center justify-center size-lg ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}>
                    <Icon class={`relative size-icon-xl ${packClass("RpgTrade", "icon")}`} name={good().icon} />
                  </View>
                  <View class="@Layout.fill items-start text-start gap-0.5">
                    <Text class={packClass("RpgTrade", "detail-name")}>{good().name}</Text>
                    <Show when={!good().available} fallback={
                      <Show when={good().description}>
                        <Text class={packClass("RpgTrade", "description")}>
                          {good().description}
                        </Text>
                      </Show>
                    }>
                      <Badge tone="danger" variant="soft">{good().reason || t("rpg.economy.unavailable")}</Badge>
                    </Show>
                  </View>
                  <View class="items-end text-end gap-0.5 @max-reflow/trade-body:@Layout.break @max-reflow/trade-body:flex-row @max-reflow/trade-body:items-baseline @max-reflow/trade-body:justify-end @max-reflow/trade-body:gap-2">
                    <Text class={`${packClass("RpgTrade", "total-label")} whitespace-nowrap`}>
                      {t("rpg.trade.total")}
                    </Text>
                    <Text class={`${packClass("RpgTrade", "total")} whitespace-nowrap`} label={t("rpg.trade.price", { price: good().price })}>
                      {good().price}
                    </Text>
                    <Show when={good().after}>
                      <Text class={`${packClass("RpgTrade", "after")} whitespace-nowrap`}>
                        {good().after}
                      </Text>
                    </Show>
                  </View>
                </View>
                <Show when={selling()} fallback={
                  <Button variant="primary" size="lg" class="w-full gap-1" disabled={!good().available || locked()} label={t("rpg.trade.buy")} onPress={(e) => props.onBuy?.(e, good().id)}>
                    <Text glyph="details" class={keyCap} />
                    <Text>{t("rpg.trade.buy")}</Text>
                  </Button>
                }>
                  <Button variant="primary" size="lg" class="w-full gap-1" disabled={!good().available || locked()} label={t("rpg.trade.sell")} onPress={(e) => props.onSell?.(e, good().id)}>
                    <Text glyph="details" class={keyCap} />
                    <Text>{t("rpg.trade.sell")}</Text>
                  </Button>
                </Show>
              </View>
            </Show>
            );
          }}
        </For>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgTradeProps>> = {
  default: {"title":"Mira’s supplies","wallet":"120 gold","mode":"buy","goods":[{"id":"potion","name":"Healing draught ×2","icon":"potion","stock":"8 in stock","description":"Two draughts for the road.","price":"20 gold","was":"","after":"120 → 100","available":true,"reason":"","rarity":"uncommon"},{"id":"lamp","name":"Hooded lantern","icon":"fire","stock":"2 in stock","description":"Burns through the night.","price":"45 gold","was":"60 gold","after":"120 → 75","available":true,"reason":"","rarity":"rare"},{"id":"gem","name":"Storm crystal","icon":"gem","stock":"1 in stock","description":"A charged crafting catalyst.","price":"240 gold","was":"","after":"","available":false,"reason":"Not enough gold","rarity":"epic"}],"selected":"potion","loading":false,"busy":false,"error":""},
  empty: {},
  loading: {"loading":true},
  sell: {"mode":"sell","wallet":"120 gold","selected":"gem","goods":[{"id":"gem","name":"Storm crystal","icon":"gem","stock":"3 owned","description":"Sell one crystal.","price":"80 gold","was":"","after":"120 → 200","available":true,"reason":"","rarity":"epic"}]},
  unavailable: {"selected":"gem","goods":[{"id":"gem","name":"Storm crystal","icon":"gem","stock":"1 in stock","description":"A charged crafting catalyst.","price":"240 gold","was":"","after":"","available":false,"reason":"Not enough gold","rarity":"epic"}],"error":"The price changed. Review it before trying again."},
};
