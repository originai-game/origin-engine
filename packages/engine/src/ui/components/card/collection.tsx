import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatNumber, t } from "@origingame/engine/ui";
import { EmptyState } from "../base/empty-state";
import { CardFace } from "./face";
import { Tabs, Tab } from "../../controls/tabs";
import "./card.en.strings.ts";

export interface CardCollectionCard {
  /** The card's key, reported with add and inspect and matched against selected. */
  id: string;
  /** The card's name as the game words it; also what a screen reader calls it. */
  name: string;
  /** Its cost as the game words it (2, X, 0); empty hides the cost gem. */
  cost: string;
  /** Its art as an icon in the style's or the game's atlas, used when art is 0. */
  icon: string;
  /** A painted picture (og.load.texture) filling the art window; 0 shows the icon. */
  art: Texture | 0;
  /** The card's type for the face's frame (attack, skill, power, curse, status, relic or the game's own word). */
  type: string;
  /** The type line as the game words it (Attack, Skill · Rare); empty hides it. */
  typeLabel: string;
  /** common, uncommon, rare, epic, legendary or mythic (any other word is common); rare and above draw the ornate frame. */
  rarity: string;
  /** The rules text as the game words it; a screen reader also reads it as the description of a card that can be added. */
  text: string;
  /** The game's count of copies owned; above 0 shows on a medallion at the card's corner. */
  owned: number;
  /** The game's count of copies in the deck: above 0 reads In deck ×N, 0 Not in deck (shown only while canAdd). */
  inDeck: number;
  /** The game's answer: may another copy go into the deck (limit, rarity rule, not owned); false shows reason under the card in place of the deck count, and a tap reports inspect instead of add. */
  canAdd: boolean;
  /** Not owned yet: the card is dimmed behind a lock. */
  locked: boolean;
  /** Why the game will not add it, in its words; empty says Not owned for a locked card, Cannot be added otherwise. */
  reason: string;
}

export interface CardCollectionProps {
  /** Classes after the collection's own (a placement, a size): it fills the space it is given by default. */
  class?: string;
  /** The collection's heading (Collection, Library); empty hides it. */
  title: string;
  /** The filters the game offers (classes, costs, types), keyed { id, label, count } (count above 0 shows beside the label); empty hides the tab bar. */
  filters: ReadonlyArray<{ id: string; label: string; count?: number }>;
  /** The id of the filter applied, its tab shown chosen; the game filters the cards it passes. */
  filter: string;
  /** The cards shown, already filtered and sorted by the game. */
  cards: ReadonlyArray<CardCollectionCard>;
  /** The id of the card shown in detail, drawn selected; empty is none. */
  selected: string;
  /** What an empty result says; empty is No cards match. */
  empty: string;
  /** Fires when the player taps (Enter, pad A) a card the game says can be added; key is the card's id. */
  onAdd?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a filter tab, the current one included (focusing one does not); key is the filter's id. */
  onChoosefilter?: (e: UiEvent, key?: string) => void;
  /** Fires on X or pad Y over a card, a tap on a card the game will not add, or an agent's inspect; key is the card's id. */
  onInspect?: (e: UiEvent, key?: string) => void;
  /** Fires on the next-tab input (E, ], right bumper) while focus is in the filter bar (in a modal, also when nothing nearer the focus takes it); no key: the game moves filter. */
  onTabNext?: (e: UiEvent, key?: string) => void;
  /** Fires on the previous-tab input (Q, [, left bumper) while focus is in the filter bar (in a modal, also when nothing nearer the focus takes it); no key: the game moves filter. */
  onTabPrev?: (e: UiEvent, key?: string) => void;
}

/**
 * Lets the player browse the cards they own and add them to a deck: the game's
 * filtered cards with copies owned and in the deck, and why one cannot be added.
 * A deck builder's card library: the title, the game's filters as tabs on
 * a plate bar (E/Q and the bumpers step them), then a grid of full card
 * faces entering in turn. Each card carries the copies owned on a gold
 * medallion at its corner and the copies in the deck as a lit strip under
 * it; a card not owned is greyed behind a lock, one the game will not add
 * says why in its words. A tap (Enter, pad A) reports add; X or pad Y, or a
 * tap on a refused card, reports inspect. The game filters, sorts and rules.
 *
 * Also known as: card library, card catalogue, deck builder, card binder, card album, owned cards.
 */
export function CardCollection(props: CardCollectionProps) {
  const label = () => props.title || t("card.collection.cards");
  return (
    <View class={`@container/collection-body @Layout.fill w-full max-w-full gap-md ${packClass("CardCollection", "frame")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={label()}>
      <Show when={props.title}>
        <View class={`flex-row items-center w-full gap-md pb-sm ${packClass("CardCollection", "header")}`}>
          <Icon class="size-icon-xxl" name="cards" />
          <Text class={packClass("CardCollection", "title")}>{props.title}</Text>
        </View>
      </Show>
      <Show when={props.filters.length}>
        <View class="w-full" onAction={{ tabNext: (e) => props.onTabNext?.(e), tabPrev: (e) => props.onTabPrev?.(e) }}>
          <Tabs scrollable value={props.filter} label={t("card.collection.filters")} onValueChange={(id, details) => { if (details.event) props.onChoosefilter?.(details.event, id); }}>
            <For each={props.filters} key={(f) => f.id}>
              {(f) => (
                <Tab
                  value={f().id}
                  label={f().label}
                  // Keep manual activation: focusing a filter does not apply it, and pressing the current one still reports it.
                  onFocus={() => false}
                  onPress={(e) => { props.onChoosefilter?.(e, f().id); return false; }}
                >
                  <View class="flex-row items-center gap-xs">
                    <Text class="whitespace-nowrap">{f().label}</Text>
                    <Show when={(f().count ?? 0) > 0}>
                      <Text class={packClass("CardCollection", "filter-count")}>{formatNumber(f().count ?? 0)}</Text>
                    </Show>
                  </View>
                </Tab>
              )}
            </For>
          </Tabs>
        </View>
      </Show>
      <Show when={props.cards.length} fallback={<View class="@Layout.fill items-center justify-center"><EmptyState icon="cards" title={props.empty || t("card.collection.empty")} /></View>}>
        <Scroll class="@Layout.fill mask-scroll-y" contentClass="p-xs">
          <View class={"flex-row flex-wrap items-start w-full gap-lg @max-xs/collection-body:justify-center"} role="grid" label={label()}>
            <For each={props.cards} key={(c) => c.id}>
              {(c) => {
                const chosen = () => c().id === props.selected;
                const why = () => c().reason || (c().locked ? t("card.collection.locked") : t("card.collection.refused"));
                return (
                  <View class="w-5xl max-w-full items-center gap-sm">
                    <View
                      class={`relative w-full aspect-7/10 p-0 ${packClass("CardCollection", "card", chosen() ? "selected" : c().locked ? "locked" : undefined)}`}
                      role="gridcell"
                      tabIndex={0}
                      selected={chosen()}
                      label={c().name}
                      description={c().canAdd ? c().text : why()}
                      data-selected={chosen()}
                      data-locked={c().locked}
                      onPress={(e) => (c().canAdd ? props.onAdd?.(e, c().id) : props.onInspect?.(e, c().id))}
                      onAction={{ details: (e) => props.onInspect?.(e, c().id) }}
                      agentActions={props.onInspect && c().canAdd ? "inspect" : undefined}
                      onAgent={(e) => { if (e.key === "inspect") props.onInspect?.(e, c().id); }}
                    >
                      <CardFace name={c().name} cost={c().cost} icon={c().icon} art={c().art} type={c().type} typeLabel={c().typeLabel} rarity={c().rarity} text={c().text} dim={c().locked} />
                      <Show when={c().locked}>
                        <View class={`absolute inset-0 items-center justify-center pointer-events-none ${packClass("CardCollection", "lock-veil")}`}>
                          <View class={`size-xl items-center justify-center ${packClass("CardCollection", "lock")}`}>
                            <Icon class="size-icon-art" name="lock" />
                          </View>
                        </View>
                      </Show>
                      <Show when={c().owned > 0}>
                        <View class={`absolute -top-xs -end-xs size-lg items-center justify-center pointer-events-none ${packClass("CardCollection", "owned")}`} label={t("card.collection.owned", { count: c().owned })} cue="pop" cueKey={c().owned}>
                          <Text class="whitespace-nowrap">{t("card.collection.owned", { count: c().owned })}</Text>
                        </View>
                      </Show>
                    </View>
                    <Show
                      when={c().canAdd}
                      fallback={<Text class={`max-w-full text-center line-clamp-2 ${packClass("CardCollection", "reason")}`}>{why()}</Text>}
                    >
                      <View class={`w-full items-center py-xxs ${packClass("CardCollection", "deck-count", c().inDeck > 0 ? "in-deck" : undefined)}`} cue="beat" cueKey={c().inDeck}>
                        <Text class="whitespace-nowrap">{c().inDeck > 0 ? t("card.collection.inDeck", { count: c().inDeck }) : t("card.collection.notInDeck")}</Text>
                      </View>
                    </Show>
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

const cards: ReadonlyArray<CardCollectionCard> = [
  { id: "strike", name: "Ember Strike", cost: "1", icon: "flame", art: 0, type: "attack", typeLabel: "Attack", rarity: "common", text: "Deal 6 damage.", owned: 3, inDeck: 2, canAdd: true, locked: false, reason: "" },
  { id: "guard", name: "Iron Guard", cost: "1", icon: "shield", art: 0, type: "skill", typeLabel: "Skill", rarity: "common", text: "Gain 5 Block.", owned: 2, inDeck: 2, canAdd: false, locked: false, reason: "Both copies are in the deck" },
  { id: "surge", name: "Arcane Surge", cost: "3", icon: "magic", art: 0, type: "power", typeLabel: "Power", rarity: "rare", text: "Draw 2 cards each turn.", owned: 1, inDeck: 0, canAdd: true, locked: false, reason: "" },
  { id: "quick", name: "Quickstep", cost: "0", icon: "speed", art: 0, type: "skill", typeLabel: "Skill", rarity: "uncommon", text: "Draw 1 card. Gain 2 Block.", owned: 2, inDeck: 1, canAdd: true, locked: false, reason: "" },
  { id: "oath", name: "Oath of Embers", cost: "2", icon: "burn", art: 0, type: "power", typeLabel: "Power", rarity: "epic", text: "Whenever you play an Attack, deal 2 damage to all enemies.", owned: 1, inDeck: 1, canAdd: false, locked: false, reason: "Only one copy allowed" },
  { id: "crown", name: "Hollow Crown", cost: "2", icon: "crown", art: 0, type: "power", typeLabel: "Power", rarity: "legendary", text: "Your attacks deal double damage.", owned: 0, inDeck: 0, canAdd: false, locked: true, reason: "" },
];

export const fixtures: Record<string, Partial<CardCollectionProps>> = {
  default: { title: "Collection", filter: "all", filters: [{ id: "all", label: "All", count: 42 }, { id: "attack", label: "Attacks", count: 18 }, { id: "skill", label: "Skills", count: 15 }, { id: "power", label: "Powers", count: 6 }], selected: "surge", empty: "", cards },
  empty: { title: "Collection", filter: "power", filters: [{ id: "all", label: "All" }, { id: "power", label: "Powers" }], selected: "", empty: "", cards: [] },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { tabPrev: "Previous filter", tabNext: "Next filter", details: "Inspect" } as const;
