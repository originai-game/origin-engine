import type { Texture } from "@origingame/engine";
import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatNumber, t} from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { CardFace } from "./face";
import { Tabs, Tab } from "../../controls/tabs";
import "./card.en.strings.ts";

export interface CardCollectionProps {
  class?: string;
  /** The collection's heading (Collection, Library); empty hides the band. */
  title: string;
  /** The filters the game offers (classes, costs, types), keyed rows of { id, label, count } (count above 0 shows beside the label); empty hides the row. */
  filters: ReadonlyArray<{ id: string; label: string; count?: number }>;
  /** The id of the filter applied; the game filters the cards it passes. */
  filter: string;
  /** The cards shown, already filtered and sorted by the game: keyed rows of { id, name, cost, icon, art, type, typeLabel, rarity, text, owned, inDeck, canAdd, locked, reason }. owned and inDeck are the game's counts (owned above 1 is shown, inDeck above 0); canAdd is the game's answer (limit, rarity rule, not owned); locked marks a card not owned yet; reason is why the game will not add it, in the game's words (spoken and marked when canAdd is false; empty says Not owned for a locked card, Cannot be added otherwise). */
  cards: ReadonlyArray<{ id: string; name: string; cost: string; icon: string; art: Texture | 0; type: string; typeLabel: string; rarity: string; text: string; owned: number; inDeck: number; canAdd: boolean; locked: boolean; reason: string }>;
  /** The card shown in detail; empty is none. */
  selected: string;
  /** What an empty result says; empty is No cards match. */
  empty: string;
  /** The add event, with the row's key where it comes from a row. */
  onAdd?: (e: UiEvent, key?: string) => void;
  /** The choosefilter event, with the row's key where it comes from a row. */
  onChoosefilter?: (e: UiEvent, key?: string) => void;
  /** The inspect event, with the row's key where it comes from a row. */
  onInspect?: (e: UiEvent, key?: string) => void;
  /** The tabNext event, with the row's key where it comes from a row. */
  onTabNext?: (e: UiEvent, key?: string) => void;
  /** The tabPrev event, with the row's key where it comes from a row. */
  onTabPrev?: (e: UiEvent, key?: string) => void;
}

/**
 * The card library of a deck builder: a heading, filter tabs and a grid
 * of cards that fills the height it is given and scrolls inside it. The
 * game filters and sorts what it passes; the grid reports add (a card's
 * key: tap, Enter, pad A), inspect (X or pad Y on the focused card) and
 * choosefilter (a filter's key), tabNext and tabPrev (E/Q, bumpers). A
 * card the game will not add never reports add: it stays in reach, so it
 * can be focused and read, reports inspect from a tap too, and says why
 * in the game's words, with a lock when it is not owned and a cross when
 * it is. The core DataGrid is a table of text rows, so the cards are a
 * grid of their own.
 */
export function CardCollection(props: CardCollectionProps) {
  return (
    <View class={`@container/collection-body @Layout.fill w-full max-w-full gap-2 ${packClass("CardCollection", "frame")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title || t("card.collection.cards")}>
      <Show when={props.title}>
        <View class={`@Layout.content flex-row items-center min-h-header ${packClass("CardCollection", "header")} w-full py-1 px-4 gap-2 @max-reflow/collection-body:flex-wrap`}>
          <Text class={`${packClass("CardCollection", "title")}`}>
            {props.title}
          </Text>
        </View>
      </Show>
      <Show when={props.filters.length}>
        <View class={`@Layout.content w-full ${packClass("CardCollection", "filters")}`} onAction={{ tabNext: (e) => props.onTabNext?.(e), tabPrev: (e) => props.onTabPrev?.(e) }}>
          <Scroll class="w-full">
            <Tabs value={props.filter} onValueChange={(id, details) => { if (details.event) props.onChoosefilter?.(details.event, id); }} label={t("card.collection.filters")} class="flex-row flex-wrap items-center gap-1 @max-reflow/collection-body:gap-0.5">
              <For each={props.filters}>
                {(f) => (
                <Tab value={f().id} class={`flex-row items-center justify-center group/filter min-h-control min-w-control ${packClass("CardCollection", "filter")} py-0 px-2 gap-1`} label={f().label} data-selected={f().id === props.filter}
                  // Keep manual activation: focusing a filter does not apply it, and pressing the current one still reports it.
                  onFocus={() => false}
                  onPress={(e) => { props.onChoosefilter?.(e, f().id); return false; }}
                >
                  <Text class="whitespace-nowrap">{f().label}</Text>
                  <Show when={(f().count ?? 0) > 0}>
                    <Badge tone={f().id === props.filter ? "accent" : "neutral"} variant={f().id === props.filter ? "solid" : "soft"} class={`${packClass("CardCollection", "filter-count")}`}>
                      {formatNumber(f().count ?? 0)}
                    </Badge>
                  </Show>
                </Tab>
                )}
              </For>
            </Tabs>
          </Scroll>
        </View>
      </Show>
      <Show when={props.cards.length} fallback={
          <EmptyState icon="bag" title={props.empty || t("card.collection.empty")} />
      }>
        <Scroll class="mask-scroll-y" contentClass="gap-2">
          <View class="@Layout.grid grid-cols-fill-card w-full p-1 gap-2" role="grid" label={props.title || t("card.collection.cards")}>
            <For each={props.cards}>
              {(c) => (
              <View class="items-center gap-1">
                <Show when={c().canAdd} fallback={
                    <View class={`${packClass("CardCollection", "card")} w-full aspect-7/10 justify-stretch p-0`} role="gridcell" data-locked={c().locked} selected={c().id === props.selected} label={c().name} description={c().reason || (c().locked ? t("card.collection.locked") : t("card.collection.refused"))} onPress={(e) => props.onInspect?.(e, c().id)} onAction={{ details: (e) => props.onInspect?.(e, c().id) }} data-selected={c().id === props.selected}>
                      <View class="size-full">
                        <View class="size-full">
                          <CardFace name={c().name} cost={c().cost} icon={c().icon} art={c().art} type={c().type} typeLabel={c().typeLabel} rarity={c().rarity} text={c().text} dim={c().locked} />
                        </View>
                        <Show when={c().locked}>
                          <View class="absolute pointer-events-none inset-0 flex items-center justify-center rounded-card bg-scrim border-hairline border-stage-border">
                            <View class="flex items-center justify-center size-lg rounded-full bg-stage-surface border-regular border-stage-border shadow-raise">
                              <Icon name="lock" class="size-icon-lg text-stage-fg" />
                            </View>
                          </View>
                        </Show>
                        <Show when={c().owned > 0}>
                          <Badge tone="neutral" variant="solid" class={`absolute end-xxs top-xxs ${packClass("CardCollection", "owned")}`}>
                            {t("card.collection.owned", { count: c().owned })}
                          </Badge>
                        </Show>
                        <Show when={c().id === props.selected}>
                          <View class="absolute pointer-events-none -inset-xxs rounded-card border-regular border-accent shadow-glow-sm">
                            <View class="absolute -top-xxs -start-xxs size-icon-xs border-t-thick border-s-thick border-gold-hi rounded-tl-control" />
                            <View class="absolute -top-xxs -end-xxs size-icon-xs border-t-thick border-e-thick border-gold-hi rounded-tr-control" />
                            <View class="absolute -bottom-xxs -start-xxs size-icon-xs border-b-thick border-s-thick border-gold-hi rounded-bl-control" />
                            <View class="absolute -bottom-xxs -end-xxs size-icon-xs border-b-thick border-e-thick border-gold-hi rounded-br-control" />
                          </View>
                        </Show>
                      </View>
                    </View>
                }>
                  <View class={`${packClass("CardCollection", "card")} w-full aspect-7/10 justify-stretch p-0`} role="gridcell" data-locked={c().locked} selected={c().id === props.selected} label={c().name} description={c().text} onPress={(e) => props.onAdd?.(e, c().id)} onAction={{ details: (e) => props.onInspect?.(e, c().id) }} data-selected={c().id === props.selected}
                    agentActions={props.onInspect ? "inspect" : undefined}
                    onAgent={(e) => { if (e.key === "inspect") props.onInspect?.(e, c().id); }}
                  >
                    <View class="size-full">
                      <View class="size-full">
                        <CardFace name={c().name} cost={c().cost} icon={c().icon} art={c().art} type={c().type} typeLabel={c().typeLabel} rarity={c().rarity} text={c().text} dim={false} />
                      </View>
                      <Show when={c().owned > 0}>
                        <Badge tone="neutral" variant="solid" class={`absolute end-xxs top-xxs ${packClass("CardCollection", "owned")}`}>
                          {t("card.collection.owned", { count: c().owned })}
                        </Badge>
                      </Show>
                      <Show when={c().id === props.selected}>
                        <View class="absolute pointer-events-none -inset-xxs rounded-card border-regular border-accent shadow-glow-sm">
                          <View class="absolute -top-xxs -start-xxs size-icon-xs border-t-thick border-s-thick border-gold-hi rounded-tl-control" />
                          <View class="absolute -top-xxs -end-xxs size-icon-xs border-t-thick border-e-thick border-gold-hi rounded-tr-control" />
                          <View class="absolute -bottom-xxs -start-xxs size-icon-xs border-b-thick border-s-thick border-gold-hi rounded-bl-control" />
                          <View class="absolute -bottom-xxs -end-xxs size-icon-xs border-b-thick border-e-thick border-gold-hi rounded-br-control" />
                        </View>
                      </Show>
                    </View>
                  </View>
                </Show>
                <Text class={`max-w-full text-center whitespace-nowrap text-ellipsis ${packClass("CardCollection", "deck-count")} overflow-hidden ${c().inDeck > 0 ? `${packClass("Chip", "frame")} ${packClass("CardCollection", "in-deck")}` : packClass("CardCollection", "not-in-deck")}`}>
                  {c().inDeck > 0 ? t("card.collection.inDeck", { count: c().inDeck }) : t("card.collection.notInDeck")}
                </Text>
                <Show when={!c().canAdd}>
                  <Text class={`max-w-full text-center ${packClass("CardCollection", "reason")}`}>
                    {c().reason || (c().locked ? t("card.collection.locked") : t("card.collection.refused"))}
                  </Text>
                </Show>
              </View>
              )}
            </For>
          </View>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<CardCollectionProps>> = {
  default: {"title":"Collection","filter":"all","filters":[{"id":"all","label":"All","count":42},{"id":"attack","label":"Attacks","count":18},{"id":"skill","label":"Skills","count":15},{"id":"power","label":"Powers","count":6}],"selected":"guard","empty":"","cards":[{"id":"strike","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage.","owned":3,"inDeck":2,"canAdd":true,"locked":false,"reason":""},{"id":"guard","name":"Iron Guard","cost":"1","icon":"shield","art":0,"type":"skill","typeLabel":"Skill","rarity":"common","text":"Gain 5 Block.","owned":2,"inDeck":2,"canAdd":false,"locked":false,"reason":"Both copies are in the deck"},{"id":"surge","name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power","rarity":"rare","text":"Draw 2 cards each turn.","owned":1,"inDeck":0,"canAdd":true,"locked":false,"reason":""},{"id":"crown","name":"Hollow Crown","cost":"2","icon":"crown","art":0,"type":"power","typeLabel":"Power","rarity":"legendary","text":"Your attacks deal double damage.","owned":0,"inDeck":0,"canAdd":false,"locked":true,"reason":""}]},
  empty: {"title":"Collection","filter":"power","filters":[{"id":"all","label":"All"},{"id":"power","label":"Powers"}],"selected":"","empty":"","cards":[]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"tabPrev":"Previous filter","tabNext":"Next filter","details":"Inspect"} as const;
