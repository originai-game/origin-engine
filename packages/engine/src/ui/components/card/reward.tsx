import type { Texture } from "@origingame/engine";
import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { EmptyState } from "../base/empty-state";
import { CardFace } from "./face";
import "./card.en.strings.ts";

export interface CardRewardProps {
  /** Classes after the screen's own (a placement, a size): it fills the space it is given by default. */
  class?: string;
  /** The heading as the game words it (Choose a reward, Treasure); also what a screen reader calls it. */
  title: string;
  /** A small line over the title naming the moment (Victory · Floor 7); empty or omitted (the default) hides it. */
  kicker?: string;
  /** The offers the game rolled, keyed rows of { id, relic, name, cost, icon, art, type, typeLabel, rarity, text, enabled }: relic true draws a relic (its icon, typeLabel or Relic, name and text) instead of a card; the other fields draw a card face as CardFace does; enabled false when the game will not let it be taken (disabled and dimmed). Empty says Nothing to choose. */
  choices: ReadonlyArray<{ id: string; relic: boolean; name: string; cost: string; icon: string; art: Texture | 0; type: string; typeLabel: string; rarity: string; text: string; enabled: boolean }>;
  /** The id of the offer the player is looking at (focused or tapped once), framed in brackets; empty is none. */
  selected: string;
  /** The skip button's text (Skip, Take nothing); empty hides it (Back still reports skip; a game that offers none ignores it). */
  skipLabel: string;
  /** Fires when the player takes an offer the game allows (tap, Enter, pad A); key is the offer's id. */
  onPick?: (e: UiEvent, key?: string) => void;
  /** Fires on the skip button, or on Back (Escape, pad B) while focus is in the screen; no key. */
  onSkip?: (e: UiEvent, key?: string) => void;
}

/**
 * Lets the player take one of the cards or relics the game rolled as a reward,
 * or skip.
 * Pick one of the game's offers: cards drawn as cards, relics as a gold
 * plate with their mark, kind, name and text, and a skip button. The game
 * rolls the offers and applies the pick; the screen reports pick (an
 * offer's key: tap, Enter, pad A) and skip (the button, Escape, pad B).
 * An offer the game refuses is disabled and dimmed; the one the player is
 * looking at wears brackets. The offers share one row while it fits; a
 * phone shows one at nearly full width, so its text stays whole, with the
 * next one peeking at the faded edge, and scrolls sideways.
 *
 * Also known as: card draft, card pick, loot choice, reward screen, relic choice, choose one.
 */
export function CardReward(props: CardRewardProps) {
  return (
    <View class={`@container/reward-body @Layout.fill w-full max-w-full ${packClass("CardReward", "frame")} items-center justify-center p-4 gap-4 ${props.class ?? ""}`} label={props.title} onAction={{ back: (e) => props.onSkip?.(e) }}>
      <View class={`items-center py-2 px-6 gap-0.5 ${packClass("Plate", "frame", "tight")}`}>
        <Show when={props.kicker}>
          <Text class={`text-center whitespace-nowrap text-ellipsis ${packClass("CardReward", "kicker")} overflow-hidden`}>
            {props.kicker}
          </Text>
        </Show>
        <Text class={`${packClass("CardReward", "title")} text-center`}>
          {props.title}
        </Text>
      </View>
      <Scroll class="w-full mask-scroll-x" contentClass="min-h-full justify-center">
        <View class={`flex-row items-center w-full justify-center p-2 gap-6 @max-reflow/reward-body:w-auto @max-reflow/reward-body:justify-start @max-reflow/reward-body:pr-12 ${packClass("List", "cascade")}`} role="listbox" label={t("card.reward.choices")}>
          <Show when={(props.choices)?.length ?? 0} fallback={<EmptyState icon="crown" title={t("card.reward.empty")} />}><For each={props.choices}>
            {(c) => (
            <Show when={c().relic} fallback={
                <View class={`flex-row items-stretch gap-1 w-6xl min-w-xxl aspect-7/10 justify-stretch p-0 @max-reflow/reward-body:@Layout.content ${packClass("Reward", "pop")}`} role="option" disabled={!c().enabled} selected={c().id === props.selected} label={c().name} description={c().text} onPress={(e) => props.onPick?.(e, c().id)}>
                  <View class="@Layout.viewport w-full">
                    <View class="@Layout.viewport w-full">
                      <CardFace name={c().name} cost={c().cost} icon={c().icon} art={c().art} type={c().type} typeLabel={c().typeLabel} rarity={c().rarity} text={c().text} dim={!c().enabled} />
                    </View>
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
              <View class={`flex-row items-stretch gap-1 group/relic w-6xl min-w-xxl aspect-7/10 justify-stretch p-0 @max-reflow/reward-body:@Layout.content ${packClass("Reward", "pop")}`} role="option" disabled={!c().enabled} selected={c().id === props.selected} label={c().name} description={c().text} onPress={(e) => props.onPick?.(e, c().id)}>
                <View class="@Layout.viewport w-full">
                  <View class={`@Layout.viewport w-full items-center justify-center text-center gap-1 overflow-hidden ${packClass("Plate", "frame", "tight")}`}>
                    <View class={`flex-row items-center w-21/50 aspect-square justify-center ${packClass("CardReward", "relic-art")} gap-0`}>
                      <Icon class={`${packClass("CardReward", "relic-icon")} size-29/50`} name={c().icon} />
                    </View>
                    <Text class={`w-full whitespace-nowrap text-ellipsis ${packClass("CardReward", "relic-kind")} overflow-hidden`}>
                      {c().typeLabel || t("card.reward.relic")}
                    </Text>
                    <Text class={`w-full line-clamp-2 ${packClass("CardReward", "relic-name")} overflow-hidden`}>
                      {c().name}
                    </Text>
                    <Text class={`w-full line-clamp-5 ${packClass("CardReward", "relic-text")} overflow-hidden`}>
                      {c().text}
                    </Text>
                  </View>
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
            )}
          </For></Show>
        </View>
      </Scroll>
      <Show when={props.skipLabel}>
        <View class="flex-row items-center justify-center gap-2">
          <Button class={`min-w-4xl min-h-control`} onPress={(e) => props.onSkip?.(e)}>
            <Text>{props.skipLabel}</Text>
          </Button>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<CardRewardProps>> = {
  default: {"title":"Choose a reward","kicker":"Victory · Floor 7","selected":"cleave","skipLabel":"Skip","choices":[{"id":"cleave","relic":false,"name":"Cleave","cost":"1","icon":"sword","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 8 damage to all enemies.","enabled":true},{"id":"mend","relic":false,"name":"Mend","cost":"2","icon":"heart","art":0,"type":"skill","typeLabel":"Skill","rarity":"uncommon","text":"Heal 6. Exhaust.","enabled":true},{"id":"surge","relic":false,"name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power","rarity":"rare","text":"Draw 2 cards each turn.","enabled":true}]},
  relics: {"title":"Treasure","kicker":"","selected":"","skipLabel":"Take nothing","choices":[{"id":"lantern","relic":true,"name":"Lantern of Dusk","cost":"","icon":"crown","art":0,"type":"relic","typeLabel":"","rarity":"rare","text":"At the start of each combat, gain 1 energy.","enabled":true},{"id":"vial","relic":true,"name":"Bottled Storm","cost":"","icon":"drop","art":0,"type":"relic","typeLabel":"","rarity":"epic","text":"Your first attack each turn deals 4 more damage.","enabled":false}]},
  empty: {"title":"Choose a reward","kicker":"","selected":"","skipLabel":"Continue","choices":[]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Skip"} as const;
