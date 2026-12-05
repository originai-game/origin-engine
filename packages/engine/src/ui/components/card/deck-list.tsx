import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { IconButton } from "../../controls/icon-button";
import "./card.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

export interface CardDeckListProps {
  /** Classes after the list's own (a placement, a size): it fills the space it is given by default. */
  class?: string;
  /** The deck's name as the player named it; also what a screen reader calls the list. */
  title: string;
  /** The deck's cards in the game's order (by cost, then name), keyed { id, name, cost, type, rarity, copies, canAdd, canRemove }: copies the game's count; canAdd and canRemove the game's answers, enabling the plus and the minus; type reaches the strip as data-type; rarity colours its edge (any other word is common). Empty says Your deck is empty. */
  entries: ReadonlyArray<{ id: string; name: string; cost: string; type: string; rarity: string; copies: number; canAdd: boolean; canRemove: boolean }>;
  /** How many cards the deck holds (the game's count), shown as total / limit. */
  total: number;
  /** The size the game requires or allows, a count; 0 hides the size line and its meter. total above limit reaches the size as data-over (below it, data-under) and shakes the figure. */
  limit: number;
  /** The mana curve as the game counts it: keyed { id, label, count, share } columns (label the cost, 0…7+; share the bar's height, a 0..1 fraction, clamped). Empty or omitted (the default) hides it. */
  curve?: ReadonlyArray<{ id: string; label: string; count: number; share: number }>;
  /** The id of the entry shown in detail, drawn selected; empty is none. */
  selected: string;
  /** The main button's text (Save deck, Done); empty hides it. */
  confirmLabel: string;
  /** The main button is enabled (the game's verdict on the deck); default false. */
  canConfirm?: boolean;
  /** Fires when the player presses a strip's plus (enabled while canAdd); key is the entry's id. */
  onAdd?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a strip's name (tap, Enter, pad A); key is the entry's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses the main button (enabled while canConfirm); no key. */
  onConfirm?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a strip's minus, or X or pad Y in a strip, while its canRemove holds; key is the entry's id. */
  onRemove?: (e: UiEvent, key?: string) => void;
}

/**
 * Shows the deck the player is building: its cards with their copies, its size
 * against the game's limit and its mana curve, with add, remove and save.
 * The deck being built: its name over the size against the game's limit
 * (big figures, red when over) and the mana curve as bars the game
 * counts; then a stack of card strips entering in turn, each the card's
 * cost on a gem, its name in the display face over its type's colour and
 * rarity edge, its copies large, and a minus and a plus. The gold confirm
 * keeps the foot. The game counts, sorts and rules; the list reports
 * choose, add, remove (X or pad Y in a strip is its minus) and confirm.
 *
 * Also known as: decklist, deck editor, deck builder, card list, mana curve, loadout list.
 */
export function CardDeckList(props: CardDeckListProps) {
  const fill = () => (props.limit ? Math.min(props.total / props.limit, 1) : 0);
  return (
    <View class={`@container/deck-list-body @Layout.fill w-full max-w-full gap-md ${packClass("CardDeckList", "frame")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title}>
      <View class={`flex-row items-end w-full gap-md pb-sm ${packClass("CardDeckList", "header")}`}>
        <Text class={`@Layout.fill truncate ${packClass("CardDeckList", "title")}`}>{props.title}</Text>
        <Show when={props.limit}>
          <View class="group/size items-end" data-over={props.total > props.limit} data-under={props.total < props.limit} role="meter" label={t("card.deck.size")} valueText={t("card.deck.count", { count: props.total, limit: props.limit })}>
            <Text class={packClass("CardDeckList", "size-label")}>{t("card.deck.size")}</Text>
            <Text class={`whitespace-nowrap ${packClass("CardDeckList", "size")} ${packClass("Count", "roll")}`} cue={props.total > props.limit ? "shake" : "beat"} cueKey={props.total}>{t("card.deck.count", { count: props.total, limit: props.limit })}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.limit}>
        <View class={`w-full h-meter overflow-hidden ${packClass("CardDeckList", "meter")}`}>
          <View class={`h-full ${packClass("CardDeckList", "meter-fill", props.total > props.limit ? "over" : undefined)}`} style={{ width: `${fill() * 100}%` }} />
        </View>
      </Show>
      <Show when={(props.curve ?? []).length}>
        <View class={`flex-row items-end w-full gap-xs h-3xl px-sm pt-sm ${packClass("CardDeckList", "curve")}`} role="group" label={t("card.deck.curve")}>
          <For each={props.curve ?? []} key={(c) => c.id}>
            {(c) => (
              <View class="@Layout.fill h-full items-center justify-end gap-xxs" label={t("card.deck.curveBar", { cost: c().label, count: c().count })}>
                <Text class={packClass("CardDeckList", "curve-count")}>{c().count}</Text>
                <View class={`w-full ${packClass("CardDeckList", "curve-bar")}`} style={{ height: `${Math.min(Math.max(c().share, 0), 1) * 60}%` }} />
                <Text class={packClass("CardDeckList", "curve-cost")}>{c().label}</Text>
              </View>
            )}
          </For>
        </View>
      </Show>
      <Show when={props.entries.length} fallback={
        <View class="@Layout.fill justify-center items-center w-full gap-sm" role="status">
          <Icon class="size-xl" name="cards" />
          <Text class={packClass("CardDeckList", "empty")}>{t("card.deck.empty")}</Text>
        </View>
      }>
        <Scroll class="@Layout.fill mask-scroll-y" contentClass={`gap-xs p-xxs ${packClass("List", "cascade")}`} role="list" label={props.title}>
          <For each={props.entries} key={(e) => e.id}>
            {(e) => {
              const tier = () => (RARITIES.has(e().rarity) ? e().rarity : "common");
              return (
                <View
                  class={`relative flex-row items-center w-full gap-xs overflow-hidden ${packClass("CardDeckList", "entry", e().id === props.selected ? "selected" : undefined)} ${packClass("List", "item")}`}
                  role="listitem"
                  current={e().id === props.selected}
                  data-type={e().type}
                  onAction={{ details: (ev) => { if (e().canRemove) props.onRemove?.(ev, e().id); } }}
                >
                  <View class={`absolute inset-y-0 start-0 w-xs ${packClass("CardDeckList", "edge", tier())}`} />
                  <View class={`absolute inset-y-0 end-0 w-1/2 pointer-events-none ${packClass("CardDeckList", "type-wash", e().type)}`} />
                  <Button variant="ghost" class="@Layout.fill min-w-0 justify-start ps-md pe-sm py-xs gap-md" label={e().name} onPress={(ev) => props.onChoose?.(ev, e().id)}>
                    <View class={`@Layout.content size-md items-center justify-center ${packClass("CardDeckList", "cost")}`} label={t("card.face.cost", { cost: e().cost })}>
                      <Text>{e().cost}</Text>
                    </View>
                    <Text class={`@Layout.fill min-w-0 text-start truncate ${packClass("CardDeckList", "name")}`}>{e().name}</Text>
                    <Text class={`@Layout.content whitespace-nowrap ${packClass("CardDeckList", "copies")}`} cue="pop" cueKey={e().copies}>{t("card.deck.copies", { count: e().copies })}</Text>
                  </Button>
                  <View class="@Layout.content flex-row items-center gap-xxs pe-xs" role="toolbar" label={e().name}>
                    <Button size="sm" variant="neutral" class="size-control-sm p-0 justify-center" disabled={!e().canRemove} label={t("card.deck.remove", { name: e().name })} onPress={(ev) => props.onRemove?.(ev, e().id)}>
                      <Text>−</Text>
                    </Button>
                    <IconButton size="sm" variant="neutral" icon="plus" disabled={!e().canAdd} label={t("card.deck.add", { name: e().name })} onPress={(ev) => props.onAdd?.(ev, e().id)} />
                  </View>
                </View>
              );
            }}
          </For>
        </Scroll>
      </Show>
      <Show when={props.confirmLabel}>
        <Button variant="primary" size="lg" class="w-full" disabled={!props.canConfirm} onPress={(e) => props.onConfirm?.(e)}>
          <Text>{props.confirmLabel}</Text>
        </Button>
      </Show>
    </View>
  );
}

const curve = [
  { id: "0", label: "0", count: 2, share: 0.4 },
  { id: "1", label: "1", count: 5, share: 1 },
  { id: "2", label: "2", count: 1, share: 0.2 },
  { id: "3", label: "3", count: 1, share: 0.2 },
  { id: "4", label: "4", count: 0, share: 0 },
  { id: "5", label: "5+", count: 0, share: 0 },
];

export const fixtures: Record<string, Partial<CardDeckListProps>> = {
  default: { title: "Ember Deck", total: 12, limit: 30, curve, selected: "strike", confirmLabel: "Save deck", canConfirm: false, entries: [{ id: "quick", name: "Quickstep", cost: "0", type: "skill", rarity: "uncommon", copies: 2, canAdd: true, canRemove: true }, { id: "strike", name: "Ember Strike", cost: "1", type: "attack", rarity: "common", copies: 3, canAdd: false, canRemove: true }, { id: "guard", name: "Iron Guard", cost: "1", type: "skill", rarity: "common", copies: 2, canAdd: true, canRemove: true }, { id: "oath", name: "Oath of Embers", cost: "2", type: "power", rarity: "epic", copies: 1, canAdd: false, canRemove: false }, { id: "surge", name: "Arcane Surge", cost: "3", type: "power", rarity: "rare", copies: 1, canAdd: false, canRemove: true }] },
  empty: { title: "New Deck", total: 0, limit: 30, selected: "", confirmLabel: "Save deck", canConfirm: false, entries: [] },
  full: { title: "Ember Deck", total: 31, limit: 30, selected: "", confirmLabel: "Save deck", canConfirm: false, entries: [{ id: "strike", name: "Ember Strike", cost: "1", type: "attack", rarity: "common", copies: 3, canAdd: false, canRemove: true }, { id: "lament", name: "Thousandfold Lamentation of the Drowned Cathedral", cost: "10", type: "power", rarity: "legendary", copies: 1, canAdd: false, canRemove: true }] },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { details: "Remove one" } as const;
