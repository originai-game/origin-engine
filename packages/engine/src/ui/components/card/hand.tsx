import type { Texture } from "@origingame/engine";
import { For, Scroll, Show, Text, type UiEvent, View, t } from "@origingame/engine/ui";
import { HudPlate } from "../hud/hud-plate";
import { Button } from "../../controls/button";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { CardFace } from "./face";
import "./card.en.strings.ts";

export interface CardHandProps {
  class?: string;
  /** The hand in the game's order, keyed rows of { id, name, cost, icon, art, type, typeLabel, rarity, text, playable, reason, at }: playable is the game's answer (cost, targets, rules), never the hand's; reason the game's words for an unplayable card (No energy), empty Cannot be played; at is the card's place across a fanned hand from -1 (first) to 1 (last), 0 the middle, which the game derives from the order. */
  cards: ReadonlyArray<{ id: string; name: string; cost: string; icon: string; art: Texture | 0; type: string; typeLabel: string; rarity: string; text: string; playable: boolean; at: number; reason?: string }>;
  /** The id of the card the player picked up (it rises and offers Play when playable); empty is none. */
  selected: string;
  /** How far a fanned hand turns its end cards, in degrees (the game's choice, 0 a flat row). */
  fan: number;
  /** What a screen reader calls the hand; empty is Hand. */
  label: string;
  /** The play event, with the row's key where it comes from a row. */
  onPlay?: (e: UiEvent, key?: string) => void;
  /** The select event, with the row's key where it comes from a row. */
  onSelect?: (e: UiEvent, key?: string) => void;
}

/**
 * The player's hand: cards fanned on desktop with lifted hover z-index and
 * clamped Play action, collapsing cleanly into a horizontal scrollable row
 * on narrow/phone-portrait viewports so no card is ever buried or clipped.
 */
export function CardHand(props: CardHandProps) {
  const slot = useDockedHudSlot();
  return (
    <View
      class={`@container/hand-body group/hand @Layout.fill w-full max-w-full text-fg justify-center p-0 gap-0 disabled:text-fg-subtle ${props.class ?? ""}`}
      label={props.label || t("card.hand.name")}
      data-compact={slot?.().compact}
    >
      <Show
        when={props.cards.length}
        fallback={
          <View class="@Layout.fill justify-center items-center w-full gap-2" role="status">
            <HudPlate variant="tactical">
              <Text class="text-sm font-semibold text-fg-muted">{t("card.hand.empty")}</Text>
            </HudPlate>
          </View>
        }
      >
        <Scroll
          class="w-full @Layout.fill mask-scroll-x"
          contentClass="flex-row items-end min-w-full justify-center @max-reflow/hand-body:justify-start pt-14 pb-16 px-8 @max-reflow/hand-body:pt-10 @max-reflow/hand-body:pb-16 @max-reflow/hand-body:px-3 @max-reflow/hand-body:gap-2 gap-0"
          role="listbox"
          label={props.label || t("card.hand.name")}
        >
          <For each={props.cards}>
            {(c) => (
              <View
                class="group/card relative @Layout.text w-card aspect-32/45 origin-[50%_100%] @max-reflow/hand-body:@Layout.content data-tail:@Layout.content hover:z-20 hover:-translate-y-md hover:scale-lift data-selected:-translate-y-section data-selected:z-30 transition-transform duration-fast ease-out"
                data-playable={c().playable}
                data-tail={c().at === 1 || props.cards.length === 1}
                data-selected={c().id === props.selected}
                style={{ rotate: c().id === props.selected ? "0deg" : `${c().at * props.fan}deg` }}
              >
                <View class="absolute left-0 inset-y-0 w-card @max-reflow/hand-body:relative @max-reflow/hand-body:size-full">
                  <View
                    class="relative flex-row items-stretch size-full justify-stretch p-0 rounded-card transition duration-control focus-visible:@Focus.ring group-data-selected/card:ring-regular group-data-selected/card:ring-accent group-data-selected/card:shadow-glow-sm"
                    role="option"
                    tabIndex={0}
                    data-playable={c().playable}
                    selected={c().id === props.selected}
                    label={c().name}
                    description={c().playable ? c().text : (c().reason || t("card.hand.unplayable"))}
                    onPress={(e) => props.onSelect?.(e, c().id)}
                    onAction={c().playable ? { details: (e) => props.onPlay?.(e, c().id) } : undefined}
                  >
                    <View class="size-full">
                      <CardFace
                        name={c().name}
                        cost={c().cost}
                        icon={c().icon}
                        art={c().art}
                        type={c().type}
                        typeLabel={c().typeLabel}
                        rarity={c().rarity}
                        text={c().text}
                        dim={!c().playable}
                        lockReason={!c().playable ? (c().reason || t("card.hand.unplayable")) : undefined}
                      />
                    </View>
                  </View>
                  <Show when={c().id === props.selected && c().playable}>
                    <Button
                      variant="primary"
                      size="sm"
                      class="absolute left-1/10 top-full mt-1.5 w-4/5 min-h-control-sm shadow-overlay"
                      onPress={(e) => props.onPlay?.(e, c().id)}
                    >
                      <Text>{t("card.hand.play")}</Text>
                    </Button>
                  </Show>
                </View>
              </View>
            )}
          </For>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<CardHandProps>> = {
  default: {"label":"","selected":"strike","fan":6,"cards":[{"id":"strike","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage. Apply 1 Burn.","playable":true,"at":-1},{"id":"guard","name":"Iron Guard","cost":"1","icon":"shield","art":0,"type":"skill","typeLabel":"Skill","rarity":"common","text":"Gain 5 Block.","playable":true,"at":-0.33},{"id":"surge","name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power","rarity":"rare","text":"Draw 2 cards each turn.","playable":false,"reason":"No energy","at":0.33},{"id":"wound","name":"Wound","cost":"","icon":"skull","art":0,"type":"status","typeLabel":"Status","rarity":"common","text":"Unplayable.","playable":false,"at":1}]},
  empty: {"label":"","selected":"","fan":6,"cards":[]},
  single: {"label":"","selected":"","fan":0,"cards":[{"id":"strike","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage.","playable":true,"at":0}]},
  disabled: {"label":"","selected":"surge","fan":0,"cards":[{"id":"strike","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage.","playable":false,"at":-1},{"id":"surge","name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power","rarity":"rare","text":"Draw 2 cards each turn.","playable":false,"at":1}]},
  overflow: {"label":"","selected":"c6","fan":10,"cards":[{"id":"c1","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage.","playable":true,"at":-1},{"id":"c2","name":"Iron Guard","cost":"1","icon":"shield","art":0,"type":"skill","typeLabel":"Skill","rarity":"common","text":"Gain 5 Block.","playable":true,"at":-0.8},{"id":"c3","name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power","rarity":"rare","text":"Draw 2 cards each turn.","playable":false,"at":-0.6},{"id":"c4","name":"Thousandfold Lamentation of the Drowned Cathedral","cost":"10","icon":"skull","art":0,"type":"power","typeLabel":"Power","rarity":"legendary","text":"At the start of your turn every enemy loses 3 Strength and you draw 2 cards.","playable":false,"at":-0.4},{"id":"c5","name":"Quickstep","cost":"0","icon":"leaf","art":0,"type":"skill","typeLabel":"Skill","rarity":"uncommon","text":"Draw 1 card.","playable":true,"at":-0.2},{"id":"c6","name":"Cleave","cost":"1","icon":"sword","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 8 damage to all enemies.","playable":true,"at":0},{"id":"c7","name":"Mend","cost":"2","icon":"heart","art":0,"type":"skill","typeLabel":"Skill","rarity":"uncommon","text":"Heal 6.","playable":true,"at":0.2},{"id":"c8","name":"Wound","cost":"","icon":"skull","art":0,"type":"status","typeLabel":"Status","rarity":"common","text":"Unplayable.","playable":false,"at":0.4},{"id":"c9","name":"Bash","cost":"2","icon":"sword","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 8 damage. Apply 2 Vulnerable.","playable":true,"at":0.6},{"id":"c10","name":"Ward","cost":"1","icon":"shield","art":0,"type":"skill","typeLabel":"Skill","rarity":"common","text":"Gain 8 Block.","playable":true,"at":0.8},{"id":"c11","name":"Burn","cost":"","icon":"fire","art":0,"type":"status","typeLabel":"Status","rarity":"common","text":"Unplayable. Take 2 damage at the end of your turn.","playable":false,"at":1}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"details":"Play"} as const;
