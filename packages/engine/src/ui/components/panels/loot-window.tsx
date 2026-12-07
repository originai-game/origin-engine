import { For, Scroll, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { GameTile } from "../base/game-tile";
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
  /** Keyed { id, name, icon, count, description, available, reason, rarity }. rarity is common, uncommon, rare, epic, legendary or mythic (empty is common): the bar at the row's start, the item's slot and the name take its colour. The game supplies legality/capacity and removes collected rows after take or takeAll. Default []. */
  items?: ReadonlyArray<{ id: string; name: string; icon: string; count: number; description: string; available: boolean; reason: string; rarity: string }>;
  /** The game permits taking the displayed items together. Empty/loading/busy never sends takeAll. Default false. */
  canTakeAll?: boolean;
  /** Rewards are loading; existing items remain visible but cannot be collected. Default false. */
  loading?: boolean;
  /** A collection request is pending; disables take and takeAll to prevent duplicate requests. Default false. */
  busy?: boolean;
  /** The game's collection failure, such as a full inventory; empty hides it. */
  error?: string;
  /** Close pressed, or the `back` action (Escape, pad B) anywhere in the panel: the event only. */
  onClose?: (e: UiEvent) => void;
  /** An item row pressed (not when unavailable, loading or busy): the event and the item's id. */
  onTake?: (e: UiEvent, key?: string) => void;
  /** Take all pressed, or the `details` action: the event only. Only when there are items, `canTakeAll` is true and it is neither loading nor busy. */
  onTakeAll?: (e: UiEvent) => void;
}

/**
 * What a chest, a body or a reward holds for the player to take: each item
 * with its count and rarity, why it cannot be taken, and Take all. A small
 * window: the band with the source's name and how many things it holds;
 * each item a row that is itself the Take press (a bar of its rarity at the
 * start, its icon in a rarity-rimmed slot with the stack count, the name in
 * the rarity's ink over what it is or, when the game refuses it, why, in
 * red); and the foot band with Close and the gold Take all, each with its
 * key. The game decides what can be taken; the window reports take (an
 * item's key), takeAll and close (Close, or Escape and pad B anywhere in
 * it). The rows scroll inside the height given.
 *
 * Also known as: loot window, chest contents, pickup list, rewards, spoils, drops, container.
 */
export function LootWindow(props: LootWindowProps) {
  const items = () => props.items ?? [];
  const loading = () => props.loading ?? false;
  const busy = () => props.busy ?? false;
  const canTakeAll = () => items().length > 0 && Boolean(props.canTakeAll) && !loading() && !busy();
  return (
    <Panel
      class={`@Layout.pane w-pane-md max-w-full max-h-full ${props.class ?? ""}`}
      variant="flush"
      icon="bag"
      title={props.title || t("rpg.loot.title")}
      subtitle={items().length ? t("rpg.loot.kicker", { count: formatNumber(items().length) }) : ""}
      busy={loading() || busy()}
      footer={() => (
        <>
          <HintBar class="me-auto" hints={[{ action: "back", label: t("rpg.economy.close"), onPress: (e) => props.onClose?.(e) }]} />
          <Button variant="primary" action="details" class="gap-2" disabled={!canTakeAll()} onPress={(e) => props.onTakeAll?.(e)}>
            <Text>{t("rpg.loot.all")}</Text>
          </Button>
        </>
      )}
    >
      <View
        class="@container/loot-body @Layout.fill w-full"
        onAction={{ back: (e) => props.onClose?.(e), details: (e) => { if (canTakeAll()) props.onTakeAll?.(e); } }}
      >
        <Show when={props.error}>
          <Text class={`px-panel-tight pt-sm ${packClass("LootWindow", "error")}`} role="alert">{props.error}</Text>
        </Show>
        <Show when={loading() || busy()}>
          <View class="flex-row items-center gap-sm px-panel-tight pt-sm" role="status">
            <Spinner size="sm" name={busy() ? t("rpg.economy.busy") : t("rpg.economy.loading")} />
            <Text class={packClass("LootWindow", "status")}>{busy() ? t("rpg.economy.busy") : t("rpg.economy.loading")}</Text>
          </View>
        </Show>
        <Show when={items().length} fallback={
          <Show when={!loading()}>
            <Text class={`px-panel-tight py-md ${packClass("LootWindow", "empty")}`} role="status">{t("rpg.loot.empty")}</Text>
          </Show>
        }>
          <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="w-full p-xs">
            <View class="w-full" role="list" focusGroup="stop">
              <For each={items()}>
                {(item, i) => {
                  const tier = () => rarityOf(item().rarity);
                  return (
                    <>
                      <Show when={i() > 0}>
                        <View class={`mx-sm @Surface.hairline`} />
                      </Show>
                      <View
                        class={`group/row relative flex-row items-center gap-md ps-md pe-sm py-xs ${packClass("LootWindow", "row")}`}
                        role="button"
                        tabIndex={0}
                        label={t("rpg.loot.takeItem", { name: item().name })}
                        disabled={!item().available || loading() || busy()}
                        onPress={(e) => props.onTake?.(e, item().id)}
                      >
                        <View class={`absolute start-0 inset-y-xs w-line-thick ${packClass("LootWindow", "edge", tier())}`} />
                        <GameTile size="sm" icon={item().icon} rarity={tier()} count={item().count} disabled={!item().available} label={item().name} />
                        <View class="@Layout.fill gap-0.5">
                          <Text class={`line-clamp-2 overflow-hidden ${packClass("LootWindow", "name", tier())}`} data-unavailable={!item().available}>{item().name}</Text>
                          <Show when={!item().available} fallback={
                            <Show when={item().description}>
                              <Text class={`@max-xs/loot-body:line-clamp-2 @max-xs/loot-body:overflow-hidden ${packClass("LootWindow", "description")}`}>{item().description}</Text>
                            </Show>
                          }>
                            <Text class={packClass("LootWindow", "reason")}>{item().reason || t("rpg.economy.unavailable")}</Text>
                          </Show>
                        </View>
                        <Text glyph="confirm" class={`hidden group-focus-visible/row:flex ${keyCap}`} />
                      </View>
                    </>
                  );
                }}
              </For>
            </View>
          </Scroll>
        </Show>
      </View>
    </Panel>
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
