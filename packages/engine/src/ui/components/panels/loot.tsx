import { For, Icon, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Spinner } from "../base/spinner";
import "./economy.en.strings.ts";

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph-lg leading-none`;

/** An item's socket: its ground tinted by its rarity, the icon over it. */
const socket =
  "relative flex-row items-center justify-center rounded-card bg-tile group-data-tier-uncommon/row:text-uncommon group-data-tier-rare/row:text-rare group-data-tier-epic/row:text-epic group-data-tier-legendary/row:text-legendary group-data-tier-mythic/row:text-mythic";

export interface RpgLootProps {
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
  /** The close event, with the row's key where it comes from a row. */
  onClose?: (e: UiEvent, key?: string) => void;
  /** The take event, with the row's key where it comes from a row. */
  onTake?: (e: UiEvent, key?: string) => void;
  /** The takeAll event, with the row's key where it comes from a row. */
  onTakeAll?: (e: UiEvent, key?: string) => void;
}

/**
 * What a chest, a body or a reward holds: a band with the source's name and
 * how many things it holds, one row per item (its icon in a socket and its
 * rarity on the row's edge, the name in that colour over what it is and,
 * when the game refuses it, why in words; the count on the name's line and
 * Take), and Close beside Take all. The game decides what can be taken; the
 * panel reports take (an item's key), takeAll and close (Close, or Escape
 * and pad B anywhere in it). The rows scroll inside the height given.
 *
 * Dropped against the .svelte: the socket's rarity rim (the rarity tints
 * the socket's ground instead; a box shadow cannot follow the cut shape),
 * the art's drop-shadow filter, and the focused row's wash gradient and
 * inset rim (a flat wash and the leading edge stand in; a cut element
 * takes one bg colour and no box shadow).
 */
export function RpgLoot(props: RpgLootProps) {
  const items = () => props.items ?? [];
  const loading = () => props.loading ?? false;
  const busy = () => props.busy ?? false;
  return (
    <View
      class={`@container/loot-body relative @Layout.fill gap-3 disabled:text-fg-subtle ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title || t("rpg.loot.title")}
      busy={loading() || busy()}
      onAction={{ back: (e) => props.onClose?.(e) }}
    >
      <View class="absolute start-lg end-3/10 top-0 h-line bg-linear-to-r from-sheen to-transparent to-70% pointer-events-none" />
      <View class=" border-b border-border-muted w-full py-1 px-4 gap-0.5">
        <Text class="text-xs font-semibold tracking-kicker uppercase text-fg-subtle whitespace-nowrap">
          {items().length ? t("rpg.loot.kicker", { count: formatNumber(items().length) }) : t("rpg.loot.title")}
        </Text>
        <Text class="font-display text-base font-bold leading-tight text-fg">
          {props.title || t("rpg.loot.title")}
        </Text>
      </View>
      <Show when={props.error}>
        <Text class="text-danger inset-shadow-bar inset-shadow-danger py-1 px-2" role="alert">
          {props.error}
        </Text>
      </Show>
      <Show when={loading() || busy()}>
        <View class="flex-row items-center bg-tile shadow-sunk p-2 gap-2 rounded-control" role="status">
          <Spinner name={busy() ? t("rpg.economy.busy") : t("rpg.economy.loading")} />
          <Text class="">{busy() ? t("rpg.economy.busy") : t("rpg.economy.loading")}</Text>
        </View>
      </Show>
      <Show when={items().length} fallback={
        <Show when={!loading()}>
          <Text class="text-caption text-fg-muted text-center p-4" role="status">
            {t("rpg.loot.empty")}
          </Text>
        </Show>
      }>
        <View class={`@Layout.fill p-0 gap-1 overflow-auto ${packClass("List", "cascade")}`}>
          <For each={items()}>
            {(item) => (
              <View
                class={`group/row relative @Layout.grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-2 gap-y-1 pe-2 ps-3 py-1 hover:bg-surface-hover transition duration-control ${packClass("Row", "frame")} ${packClass("List", "item")}`}
                data-not-available={!item().available}
                data-tier-common={(item().rarity || "common") === "common"}
                data-tier-uncommon={(item().rarity || "common") === "uncommon"}
                data-tier-rare={(item().rarity || "common") === "rare"}
                data-tier-epic={(item().rarity || "common") === "epic"}
                data-tier-legendary={(item().rarity || "common") === "legendary"}
                data-tier-mythic={(item().rarity || "common") === "mythic"}
              >
                {/* The rarity's leading edge, inside the frame, which is the row's edge. */}
                <View class="absolute start-0 inset-y-xs w-indicator hidden group-focus-within/row:block group-focus-within/row:bg-hud-accent group-data-tier-uncommon/row:block group-data-tier-uncommon/row:bg-uncommon group-data-tier-rare/row:block group-data-tier-rare/row:bg-rare group-data-tier-epic/row:block group-data-tier-epic/row:bg-epic group-data-tier-legendary/row:block group-data-tier-legendary/row:bg-legendary group-data-tier-mythic/row:block group-data-tier-mythic/row:bg-mythic" />
                <View class={`${socket} self-start gap-2 size-icon-xxl group-data-not-available/row:opacity-dim @max-reflow/loot-body:row-span-2`}>
                  <Show when={(item().rarity || "common") !== "common"}>
                    <View class="absolute inset-0 rounded-card bg-current opacity-faint"/>
                  </Show>
                  <Icon class="relative size-39/50" name={item().icon} />
                </View>
                <View class="@Layout.fill gap-0.5">
                  <View class="flex-row items-baseline gap-2 @Layout.text">
                    <Text class={`@Layout.fill text-fg group-data-tier-uncommon/row:text-uncommon group-data-tier-rare/row:text-rare group-data-tier-epic/row:text-epic group-data-tier-legendary/row:text-legendary group-data-tier-mythic/row:text-mythic line-clamp-2 overflow-hidden group-data-not-available/row:text-fg-subtle`} label={item().name}>
                      {item().name}
                    </Text>
                    <Text class="tabular-nums text-fg whitespace-nowrap font-bold group-data-not-available/row:text-fg-subtle">
                      {t("rpg.loot.count", { count: formatNumber(item().count) })}
                    </Text>
                  </View>
                  <Show when={!item().available} fallback={
                    <Show when={item().description}>
                      <Text class="text-caption text-fg-muted @max-reflow/loot-body:line-clamp-2 @max-reflow/loot-body:overflow-hidden">
                        {item().description}
                      </Text>
                    </Show>
                  }>
                    <Text class="text-danger">
                      {item().reason || t("rpg.economy.unavailable")}
                    </Text>
                  </Show>
                </View>
                <Button
                  class={`@Layout.content min-h-control @max-reflow/loot-body:col-[2_/_4] @max-reflow/loot-body:justify-self-end`}
                  disabled={!item().available || loading() || busy()}
                  label={t("rpg.loot.takeItem", { name: item().name })}
                  onPress={(e) => props.onTake?.(e, item().id)}
                >
                  <Text>{t("rpg.loot.take")}</Text>
                </Button>
              </View>
            )}
          </For>
        </View>
      </Show>
      <View class=" flex-row items-center w-full mt-auto gap-2">
        <Button class={`@Layout.action gap-1`} label={t("rpg.economy.close")} onPress={(e) => props.onClose?.(e)}>
          <Text glyph="back" class={keyCap} />
          <Text>{t("rpg.economy.close")}</Text>
        </Button>
        <Button variant="primary" class={`@Layout.action.primary gap-1`} disabled={!items().length || !props.canTakeAll || loading() || busy()} onPress={(e) => props.onTakeAll?.(e)}>
          <Text>{t("rpg.loot.all")}</Text>
        </Button>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgLootProps>> = {
  default: {"title":"Abbey chest","items":[{"id":"ember","name":"Heart of the Ember","icon":"fire","count":1,"description":"Crafting reagent","available":true,"reason":"","rarity":"legendary"},{"id":"gold","name":"Gold","icon":"coin","count":120,"description":"Recovered from the chest.","available":true,"reason":"","rarity":"common"},{"id":"relic","name":"The Abbey Bell","icon":"gem","count":1,"description":"Unique relic","available":false,"reason":"Inventory full","rarity":"epic"}],"canTakeAll":true,"loading":false,"busy":false,"error":""},
  empty: {},
  loading: {"loading":true},
  busy: {"busy":true,"items":[{"id":"gold","name":"Gold","icon":"coin","count":120,"description":"Collecting…","available":true,"reason":"","rarity":"common"}],"canTakeAll":true},
  error: {"error":"Make room in your inventory and try again.","items":[{"id":"relic","name":"The Abbey Bell","icon":"gem","count":1,"description":"Unique relic","available":false,"reason":"Inventory full","rarity":"epic"}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Close"} as const;
