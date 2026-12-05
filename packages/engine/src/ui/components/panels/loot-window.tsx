import { For, Icon, Scroll, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { Spinner } from "../base/spinner";
import "./economy.en.strings.ts";

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph-lg ${packClass("LootWindow", "key-cap")}`;

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "common");

export interface LootWindowProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The source's name; empty uses Loot. */
  title?: string;
  /** Keyed { id, name, icon, count, description, available, reason, rarity }. rarity is common, uncommon, rare, epic, legendary or mythic (empty is common): the row's edge, the icon's socket and the name take its colour. The game supplies legality/capacity and removes collected rows after take or takeAll. Default []. */
  items?: ReadonlyArray<{ id: string; name: string; icon: string; count: number; description: string; available: boolean; reason: string; rarity: string }>;
  /** The game permits taking the displayed items together. Empty/loading/busy never sends takeAll. Default false. */
  canTakeAll?: boolean;
  /** Rewards are loading; existing items remain visible but cannot be collected. Default false. */
  loading?: boolean;
  /** A collection request is pending; disables take and takeAll to prevent duplicate requests. Default false. */
  busy?: boolean;
  /** The game's collection failure, such as a full inventory; empty hides it. */
  error?: string;
  /** Close pressed, or the `back` action (Escape, pad B) anywhere in the panel: the event only, no key. */
  onClose?: (e: UiEvent, key?: string) => void;
  /** An item row pressed (not when unavailable, loading or busy): the event and the item's id. */
  onTake?: (e: UiEvent, key?: string) => void;
  /** Take all pressed, or the `details` action: the event only, no key. Only when there are items, `canTakeAll` is true and it is neither loading nor busy. */
  onTakeAll?: (e: UiEvent, key?: string) => void;
}

/**
 * What a chest, a body or a reward holds for the player to take: each item
 * with its count and rarity, why it cannot be taken, and Take all. A band
 * with the source's name and
 * how many things it holds; each item a plate that is itself the Take
 * press (its icon on a rarity-framed tile with the stack count, the name in
 * the rarity's colour over what it is or, when the game refuses it, why);
 * and Close beside a gold Take all. The game decides what can be taken; the
 * panel reports take (an item's key), takeAll and close (Close, or Escape
 * and pad B anywhere in it). The rows scroll inside the height given.
 *
 * Also known as: loot window, chest contents, pickup list, rewards, spoils, drops, container.
 */
export function LootWindow(props: LootWindowProps) {
  const items = () => props.items ?? [];
  const loading = () => props.loading ?? false;
  const busy = () => props.busy ?? false;
  return (
    <View
      class={`@container/loot-body relative @Layout.pane w-pane-md max-w-full max-h-full gap-3 ${packClass("LootWindow", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title || t("rpg.loot.title")}
      busy={loading() || busy()}
      onAction={{ back: (e) => props.onClose?.(e), details: (e) => { if (props.canTakeAll && !loading() && !busy()) props.onTakeAll?.(e); } }}
    >
      <View class={`absolute start-lg end-3/10 top-0 h-line ${packClass("LootWindow", "sheen")} pointer-events-none`} />
      <View class={`${packClass("LootWindow", "header")} w-full py-1 px-4 gap-0.5`}>
        <Text class={`${packClass("LootWindow", "kicker")} whitespace-nowrap`}>
          {items().length ? t("rpg.loot.kicker", { count: formatNumber(items().length) }) : t("rpg.loot.title")}
        </Text>
        <Text class={packClass("LootWindow", "title")}>
          {props.title || t("rpg.loot.title")}
        </Text>
      </View>
      <Show when={props.error}>
        <Text class={`${packClass("LootWindow", "error")} py-1 px-2`} role="alert">
          {props.error}
        </Text>
      </Show>
      <Show when={loading() || busy()}>
        <View class={`flex-row items-center p-2 gap-2 ${packClass("Well", "frame")}`} role="status">
          <Spinner name={busy() ? t("rpg.economy.busy") : t("rpg.economy.loading")} />
          <Text class="">{busy() ? t("rpg.economy.busy") : t("rpg.economy.loading")}</Text>
        </View>
      </Show>
      <Show when={items().length} fallback={
        <Show when={!loading()}>
          <EmptyState icon="bag" title={t("rpg.loot.empty")} />
        </Show>
      }>
        <Scroll class="@Layout.fill mask-scroll-y" contentClass={`p-0 gap-1.5 ${packClass("List", "cascade")}`}>
          <For each={items()}>
            {(item) => {
              const tier = () => rarityOf(item().rarity);
              return (
              <View
                class={`group/row relative flex-row items-center gap-md pe-md ps-sm py-sm corner-cut ${packClass("LootWindow", "row")} ${packClass("List", "item")}`}
                role="button"
                tabIndex={0}
                label={t("rpg.loot.takeItem", { name: item().name })}
                disabled={!item().available || loading() || busy()}
                onPress={(e) => props.onTake?.(e, item().id)}
                data-not-available={!item().available}
                data-tier={tier()}
              >
                <View class={`relative @Layout.content items-center justify-center size-slot @max-xs/loot-body:size-lg ${packClass("LootWindow", "icon-well")} ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}>
                  <Icon class={`relative size-icon-xl ${packClass("LootWindow", "icon")}`} name={item().icon} />
                  <Show when={item().count > 1}>
                    <Text class={`absolute bottom-xxs end-xs ${packClass("LootWindow", "count")}`}>{formatNumber(item().count)}</Text>
                  </Show>
                </View>
                <View class="@Layout.fill gap-0.5">
                  <View class="flex-row items-baseline gap-2 @Layout.text">
                    <Text class={`@Layout.fill ${packClass("LootWindow", "name")} line-clamp-2 overflow-hidden`} label={item().name}>
                      {item().name}
                    </Text>
                  </View>
                  <Show when={!item().available} fallback={
                    <Show when={item().description}>
                      <Text class={`${packClass("LootWindow", "description")} @max-xs/loot-body:line-clamp-2 @max-xs/loot-body:overflow-hidden`}>
                        {item().description}
                      </Text>
                    </Show>
                  }>
                    <Badge tone="danger" variant="soft" class="self-start">
                      {item().reason || t("rpg.economy.unavailable")}
                    </Badge>
                  </Show>
                </View>
                <Text glyph="confirm" class={`hidden group-focus-visible/row:flex ${keyCap}`} />
              </View>
              );
            }}
          </For>
        </Scroll>
      </Show>
      <View class="flex-row items-center w-full mt-auto gap-2">
        <Button size="lg" variant="ghost" class={`@Layout.action gap-1`} label={t("rpg.economy.close")} onPress={(e) => props.onClose?.(e)}>
          <Text glyph="back" class={keyCap} />
          <Text>{t("rpg.economy.close")}</Text>
        </Button>
        <Button variant="primary" size="lg" action="details" class={`@Layout.action.primary gap-1`} disabled={!items().length || !props.canTakeAll || loading() || busy()} onPress={(e) => props.onTakeAll?.(e)}>
          <Text>{t("rpg.loot.all")}</Text>
        </Button>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<LootWindowProps>> = {
  default: {"title":"Abbey chest","items":[{"id":"ember","name":"Heart of the Ember","icon":"fire","count":1,"description":"Crafting reagent","available":true,"reason":"","rarity":"legendary"},{"id":"gold","name":"Gold","icon":"coin","count":120,"description":"Recovered from the chest.","available":true,"reason":"","rarity":"common"},{"id":"blade","name":"Dusk-Iron Blade","icon":"sword","count":1,"description":"One-handed sword · 48 damage","available":true,"reason":"","rarity":"rare"},{"id":"draught","name":"Healing draught","icon":"potion","count":3,"description":"Restores 120 health","available":true,"reason":"","rarity":"uncommon"},{"id":"relic","name":"The Abbey Bell","icon":"gem","count":1,"description":"Unique relic","available":false,"reason":"Inventory full","rarity":"epic"}],"canTakeAll":true,"loading":false,"busy":false,"error":""},
  empty: {},
  loading: {"loading":true},
  busy: {"busy":true,"items":[{"id":"gold","name":"Gold","icon":"coin","count":120,"description":"Collecting…","available":true,"reason":"","rarity":"common"}],"canTakeAll":true},
  error: {"error":"Make room in your inventory and try again.","items":[{"id":"relic","name":"The Abbey Bell","icon":"gem","count":1,"description":"Unique relic","available":false,"reason":"Inventory full","rarity":"epic"}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Take","details":"Take all","back":"Close"} as const;
