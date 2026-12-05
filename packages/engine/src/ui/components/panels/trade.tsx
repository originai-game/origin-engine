import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Spinner } from "../base/spinner";
import "./economy.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "common");

/** One item on the table. */
export interface TradeItem {
  /** Stable key; `onRemove` names the item by it. */
  id: string;
  /** Item name, read out with its count. */
  name: string;
  /** Atlas icon on the tile. */
  icon: string;
  /** Rarity frame: common, uncommon, rare, epic, legendary or mythic; omitted or unknown is common. */
  rarity?: string;
  /** Stack count; above 1 shows on the tile. Default 1. */
  count?: number;
}

/** One trader's half of the trade. */
export interface TradeSide {
  /** The trader's name. */
  name: string;
  /** A line under the name (level, title); omitted or empty hides it. */
  subtitle?: string;
  /** Portrait (og.load.texture); 0 or omitted shows `icon`. */
  portrait?: Texture | 0;
  /** Atlas icon shown when there is no portrait; default `"person"`. */
  icon?: string;
  /** What this side puts on the table, filling the grid before the empty slots. */
  items: ReadonlyArray<TradeItem>;
  /** The gold this side offers, game-formatted; empty or omitted shows 0. */
  gold?: string;
  /** The side has locked its offer (it can no longer change): its frame reads Locked, and on the player's side items cannot be removed or added. */
  locked: boolean;
  /** The side has accepted the locked trade: its frame reads Accepted (over Locked); on the player's side Lock and Accept are disabled. */
  accepted: boolean;
}

export interface RpgTradeProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The window's title; empty uses Trade. */
  title?: string;
  /** The player's side, drawn on the left. */
  you: TradeSide;
  /** The other side, drawn on the right, facing the player. */
  them: TradeSide;
  /** Slots in each offer grid (four across), a count; items beyond it still show. Default 8. */
  slots?: number;
  /** The game's verdict: both offers are locked and the player may accept; only `true` enables Accept. Default false. */
  canAccept?: boolean;
  /** A trade is being completed: a spinner on the exchange mark, Cancel and Lock disabled, Accept busy. Default false. */
  busy?: boolean;
  /** The game's failure or warning (`Your bags are full`), shown as an alert; empty or omitted hides it. */
  error?: string;
  /** Counter whose changes replay the exchange stamp (with the purchase sound when above 0); bump it when the trade completes. */
  completed?: number;
  /** An item of the player's offer pressed while unlocked and not busy (the game takes it back): the event and the item's id. */
  onRemove?: (e: UiEvent, key?: string) => void;
  /** The first empty slot of the player's offer (a plus) pressed while unlocked (the game opens the bag): the event. No empty slot, no add. */
  onAdd?: (e: UiEvent) => void;
  /** Lock or unlock the player's offer: the Lock / Unlock button (disabled while busy or once accepted), with the event. */
  onLock?: (e: UiEvent) => void;
  /** Accept pressed (when `canAccept` and the player has not accepted yet): the event. */
  onAccept?: (e: UiEvent) => void;
  /** Cancel pressed (not while busy), or the `back` action anywhere in the window (even while busy): the event. */
  onCancel?: (e: UiEvent) => void;
}

/**
 * A trade between the player and another trader: what each side offers in
 * items and gold, whether each has locked or accepted, with Lock, Accept and
 * Cancel. A trade window: the player's offer and the other trader's face each other
 * across a central exchange mark, each a portrait header, a grid of item
 * tiles in their rarity frames and the gold offered. Each side shows its
 * state (open, locked, accepted) on its frame; the foot has Lock, a gold
 * Accept and Cancel. The game decides every state; the panel reports
 * add, remove, lock, accept and cancel.
 *
 * Also known as: trade window, exchange, barter, player trade, swap screen, trading post, deal.
 */
export function RpgTrade(props: RpgTradeProps) {
  const slots = () => props.slots ?? 8;
  const busy = () => props.busy ?? false;

  const side = (s: () => TradeSide, mine: boolean) => {
    const state = () => (s().accepted ? "accepted" : s().locked ? "locked" : "open");
    const empties = () => Array.from({ length: Math.max(0, slots() - s().items.length) }, (_, i) => i);
    return (
      <View
        class={`@Layout.fill min-w-0 flex-col gap-md p-lg ${packClass("RpgTrade", "offer")}`}
        data-state={state()}
        label={t(mine ? "rpg.trade.yourOffer" : "rpg.trade.theirOffer", { name: s().name })}
        valueText={t(`rpg.trade.state.${state()}`)}
      >
        <View class={`flex-row items-center gap-md ${mine ? "" : "flex-row-reverse text-end"}`}>
          <View class={`size-xl @Layout.content items-center justify-center overflow-hidden clip-octagon ${packClass("RpgTrade", "portrait")}`}>
            <Show when={s().portrait} fallback={<Icon class="size-icon-xl" name={s().icon ?? "person"} />}>
              <Image class="size-full" src={s().portrait!} />
            </Show>
          </View>
          <View class={`@Layout.fill min-w-0 ${mine ? "items-start" : "items-end"}`}>
            <Text class="font-display text-2xl font-bold text-fg leading-tight truncate">{s().name}</Text>
            <Show when={s().subtitle}>
              <Text class="text-sm text-fg-muted">{s().subtitle}</Text>
            </Show>
          </View>
          <View class={`flex-row items-center gap-xs px-md py-xs corner-cut ${packClass("RpgTrade", "state")}`} data-state={state()} cue="stamp" cueKey={state()}>
            <Icon class="size-icon" name={state() === "accepted" ? "check" : state() === "locked" ? "lock" : "swap"} />
            <Text class="text-sm font-bold uppercase whitespace-nowrap">{t(`rpg.trade.state.${state()}`)}</Text>
          </View>
        </View>

        <View class={`@Layout.grid grid-cols-4 gap-sm ${packClass("List", "cascade")}`} role="list">
          <For each={s().items} key={(i) => i.id}>
            {(item) => (
              <View
                class={`relative w-full aspect-square items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", rarityOf(item().rarity))} ${packClass("List", "item")}`}
                role={mine && !s().locked ? "button" : "listitem"}
                tabIndex={mine && !s().locked ? 0 : undefined}
                label={(item().count ?? 1) > 1 ? `${item().name} ×${formatNumber(item().count ?? 1)}` : item().name}
                disabled={busy()}
                onPress={mine && !s().locked ? (e) => props.onRemove?.(e, item().id) : undefined}
              >
                <Icon class="size-icon-xl" name={item().icon} />
                <Show when={(item().count ?? 1) > 1}>
                  <Text class={`absolute bottom-xxs end-xs ${packClass("RpgTrade", "count")}`}>{formatNumber(item().count ?? 1)}</Text>
                </Show>
              </View>
            )}
          </For>
          <For each={empties()}>
            {(i) => (
              <View
                class={`w-full aspect-square items-center justify-center ${packClass("RpgTrade", "empty")}`}
                role={mine && !s().locked && i() === 0 ? "button" : undefined}
                tabIndex={mine && !s().locked && i() === 0 ? 0 : undefined}
                label={mine && i() === 0 ? t("rpg.trade.add") : undefined}
                onPress={mine && !s().locked && i() === 0 ? (e) => props.onAdd?.(e) : undefined}
              >
                <Show when={mine && !s().locked && i() === 0}>
                  <Icon class="size-icon-lg text-fg-muted" name="plus" />
                </Show>
              </View>
            )}
          </For>
        </View>

        <View class={`flex-row items-center gap-sm px-md py-sm ${packClass("RpgTrade", "gold")}`}>
          <Icon class="size-icon-lg text-gold" name="coin" />
          <Text class="@Layout.fill text-base font-semibold text-fg-muted">{t("rpg.trade.gold")}</Text>
          <Text class="font-display text-2xl font-bold tabular-nums text-fg" cue="beat" cueKey={s().gold}>{s().gold || "0"}</Text>
        </View>
      </View>
    );
  };

  return (
    <View
      class={`@container/trade @Layout.fill w-full flex-col gap-md ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title || t("rpg.trade.title")}
      busy={busy()}
      onAction={{ back: (e) => props.onCancel?.(e) }}
    >
      <View class="flex-row items-center justify-center gap-md">
        <Icon class="size-icon-xl text-gold" name="swap" />
        <Text class={packClass("RpgTrade", "title")}>{props.title || t("rpg.trade.title")}</Text>
      </View>

      <Show when={props.error}>
        <View class={`flex-row items-center justify-center gap-sm px-md py-sm ${packClass("RpgTrade", "error")}`} role="alert">
          <Icon class="size-icon" name="info" />
          <Text class="text-base font-semibold">{props.error}</Text>
        </View>
      </Show>

      <View class="@Layout.fill min-h-0 flex-row items-stretch gap-md @max-lg/trade:flex-col">
        {side(() => props.you, true)}
        <View class="@Layout.content items-center justify-center">
          <View
            class={`size-xl items-center justify-center clip-diamond ${packClass("RpgTrade", "exchange")}`}
            data-ready={props.you.accepted && props.them.accepted}
            cue="stamp"
            cueKey={props.completed}
            sound={props.completed ? "purchase" : undefined}
          >
            <Show when={busy()} fallback={<Icon class="size-icon-xl" name="swap" />}>
              <Spinner name={t("rpg.economy.busy")} />
            </Show>
          </View>
        </View>
        {side(() => props.them, false)}
      </View>

      <View class={`flex-row flex-wrap items-center justify-center gap-md pt-md ${packClass("RpgTrade", "footer")}`}>
        <Button variant="ghost" size="lg" action="back" disabled={busy()} onPress={(e) => props.onCancel?.(e)}>
          <Text>{t("rpg.trade.cancel")}</Text>
        </Button>
        <Button variant="neutral" size="lg" action="details" leadingIcon={props.you.locked ? "unlock" : "lock"} disabled={busy() || props.you.accepted} onPress={(e) => props.onLock?.(e)}>
          <Text>{props.you.locked ? t("rpg.trade.unlock") : t("rpg.trade.lock")}</Text>
        </Button>
        <Button variant="primary" size="lg" class="min-w-4xl" action="confirm" busy={busy()} disabled={props.canAccept !== true || props.you.accepted} onPress={(e) => props.onAccept?.(e)}>
          <Text>{props.you.accepted ? t("rpg.trade.waiting") : t("rpg.trade.accept")}</Text>
        </Button>
      </View>
    </View>
  );
}

const press = () => {};

const mira: TradeSide = {
  name: "Mira Vell",
  subtitle: "Level 31 · Alchemist",
  icon: "person",
  items: [
    { id: "m1", name: "Storm crystal", icon: "gem", rarity: "epic", count: 2 },
    { id: "m2", name: "Phoenix feather", icon: "flame", rarity: "legendary" },
    { id: "m3", name: "Silverleaf", icon: "leaf", rarity: "common", count: 20 },
  ],
  gold: "250",
  locked: true,
  accepted: false,
};

export const fixtures: Record<string, Partial<RpgTradeProps>> = {
  default: {
    title: "Trade",
    slots: 12,
    you: {
      name: "Aren",
      subtitle: "Level 28 · Vanguard",
      icon: "shield",
      items: [
        { id: "y1", name: "Emberforged blade", icon: "sword", rarity: "epic" },
        { id: "y2", name: "Healing draught", icon: "potion", rarity: "uncommon", count: 5 },
        { id: "y3", name: "Ancient map", icon: "map", rarity: "rare" },
        { id: "y4", name: "Iron ore", icon: "gem", rarity: "common", count: 12 },
      ],
      gold: "0",
      locked: false,
      accepted: false,
    },
    them: mira,
    canAccept: false,
    onAdd: press,
    onRemove: press,
    onLock: press,
    onAccept: press,
    onCancel: press,
  },
  bothLocked: {
    you: { name: "Aren", icon: "shield", items: [{ id: "y1", name: "Emberforged blade", icon: "sword", rarity: "epic" }], gold: "100", locked: true, accepted: false },
    them: { ...mira, accepted: true },
    canAccept: true,
    onAccept: press,
    onLock: press,
    onCancel: press,
  },
  accepted: {
    you: { name: "Aren", icon: "shield", items: [{ id: "y1", name: "Emberforged blade", icon: "sword", rarity: "epic" }], gold: "100", locked: true, accepted: true },
    them: { ...mira, accepted: true },
    busy: true,
    completed: 1,
  },
  error: {
    you: { name: "Aren", icon: "shield", items: [], locked: false, accepted: false },
    them: mira,
    error: "Your bags are full.",
    onAdd: press,
    onCancel: press,
  },
};

export const actions = { confirm: "Accept", details: "Lock offer", back: "Cancel" } as const;
