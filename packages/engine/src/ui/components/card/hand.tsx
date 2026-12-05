import type { Texture, UiRect } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, createSignal, type UiEvent, View, t, packClass } from "@origingame/engine/ui";
import { TargetingArrow, type TargetingArrowTone } from "../../controls/targeting-arrow";
import { HudPlate } from "../hud/hud-plate";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { CardFace } from "./face";
import "./card.en.strings.ts";

export interface CardHandTargeting {
  /** The id of the card aiming, whose type picks the default tone; default `selected`. */
  cardId?: string | undefined;
  /** Where the arrow starts, `[x, y]` in CSS pixels from the hand's top-left; default the hand's middle, 64 px above its foot (never above 48 px from its top). */
  from?: readonly [number, number] | undefined;
  /** Where the arrow points (the target), `[x, y]` in CSS pixels from the hand's top-left. */
  to: readonly [number, number];
  /** Locked on: a thicker curve, a lit arrowhead and a pulsing ring round the target; default false. */
  locked?: boolean | undefined;
  /** The arrow's tone (accent, danger, warn, success, gold, info); default from the aiming card's type: attack danger, power gold, any other accent. */
  tone?: TargetingArrowTone | undefined;
  /** A readout on a pill near the arrowhead (6 DMG, BURN); omitted is none. */
  label?: string | undefined;
}

export interface CardHandProps {
  /** Classes after the hand's own (a placement, a size): it fills the space it is given by default. */
  class?: string;
  /** The hand in the game's order, keyed rows of { id, name, cost, icon, art, type, typeLabel, rarity, text, playable, reason, at }: playable is the game's answer (cost, targets, rules), never the hand's; reason the game's words for an unplayable card (No energy), empty Cannot be played; at is the card's place across a fanned hand from -1 (first) to 1 (last), 0 the middle, which the game derives from the order. Empty says No cards in hand. */
  cards: ReadonlyArray<{ id: string; name: string; cost: string; icon: string; art: Texture | 0; type: string; typeLabel: string; rarity: string; text: string; playable: boolean; at: number; reason?: string }>;
  /** The id of the card the player picked up: it rises level and a little larger, with a Play crest over it while playable; empty is none. */
  selected: string;
  /** How far a fanned hand turns its end cards, in degrees (the game's choice): each card turns at × fan and sinks along an arc; 0 is a flat, level row. */
  fan: number;
  /** What a screen reader calls the hand; empty is Hand. */
  label: string;
  /** The game's own aiming arrow from the hand to a target; omitted (the default) draws one only while a playable card is dragged, from where it was picked up to the pointer, labelled with its name. */
  targeting?: CardHandTargeting | undefined;
  /** Fires when the player plays a playable card: a tap on it while selected, its Play crest, a swipe up, X or pad Y on it, or a drop on a drop target (the event's value then names the target); key is the card's id. */
  onPlay?: (e: UiEvent, key?: string) => void;
  /** Fires when the player taps a card that is not both selected and playable, or picks one up to drag; key is the card's id. */
  onSelect?: (e: UiEvent, key?: string) => void;
  /** Fires when a playable card is picked up for dragging (a press moved past the slop, or confirm on it while focused), just after select; key is the card's id. */
  onDragStart?: (e: UiEvent, key?: string) => void;
  /** Fires as a picked-up card moves; key is the card's id, the event's value the drop target under it, "" over none. */
  onDragMove?: (e: UiEvent, key?: string) => void;
  /** Fires when a picked-up card is put down, before any play; key is the card's id, the event's value the drop target's id, "" when cancelled (no play follows). */
  onDragEnd?: (e: UiEvent, key?: string) => void;
}

function cardTone(type: string | undefined): TargetingArrowTone {
  if (type === "attack") return "danger";
  if (type === "power") return "gold";
  if (type === "skill") return "accent";
  return "accent";
}

/** Overlap class for non-first cards so large hands compress cleanly inside the viewport instead of clipping off-screen. */
function overlapClass(count: number): string {
  if (count >= 9) return "-ms-3xl @max-reflow/hand-body:ms-0";
  if (count >= 7) return "-ms-xxl @max-reflow/hand-body:ms-0";
  if (count >= 5) return "-ms-md @max-reflow/hand-body:ms-0";
  return "ms-xs @max-reflow/hand-body:ms-0";
}

/**
 * The player's hand of cards from the game's rows, played by a tap, a swipe up
 * or a drag onto a target, with the game saying which can be played and why not.
 * The player's hand: Slay-the-Spire / Balatro parabolic fan with arc drop
 * (`at * at`), dynamic overlap compression on large hands, crisp raised
 * selection with an integrated top quick-play crest (no dangling web Play
 * button below the hand), and native drag/swipe-to-play with a curved
 * `TargetingArrow`.
 *
 * Also known as: hand of cards, fanned hand, card fan, held cards, card tray, spell hand.
 */
export function CardHand(props: CardHandProps) {
  const slot = useDockedHudSlot();
  const count = () => props.cards.length;
  const rootRect = createSignal<UiRect | null>(null);
  const dragCardId = createSignal<string | null>(null);
  const dragFrom = createSignal<readonly [number, number] | null>(null);
  const dragTo = createSignal<readonly [number, number] | null>(null);

  const toLocal = (e: UiEvent): readonly [number, number] => {
    const r = rootRect();
    return r ? [e.x - r.x, e.y - r.y] : [e.x, e.y];
  };

  const activeArrow = () => {
    if (props.targeting) {
      const cardId = props.targeting.cardId ?? props.selected;
      const card = props.cards.find((c) => c.id === cardId);
      const r = rootRect();
      const from: readonly [number, number] =
        props.targeting.from ??
        (r ? [r.width * 0.5, Math.max(r.height - 64, 48)] : [160, 168]);
      return {
        from,
        to: props.targeting.to,
        locked: props.targeting.locked,
        tone: props.targeting.tone ?? cardTone(card?.type),
        label: props.targeting.label,
      };
    }
    const id = dragCardId();
    const from = dragFrom();
    const to = dragTo();
    if (!id || !from || !to) return null;
    const card = props.cards.find((c) => c.id === id);
    if (!card || !card.playable) return null;
    return {
      from,
      to,
      locked: false,
      tone: cardTone(card.type),
      label: card.name,
    };
  };

  return (
    <View
      class={`relative @container/hand-body group/hand @Layout.fill w-full max-w-full ${packClass("CardHand", "frame")} justify-center p-0 gap-0 ${props.class ?? ""}`}
      label={props.label || t("card.hand.name")}
      data-compact={slot?.().compact}
      onLayout={(e) => {
        if (e.bounds) rootRect.set(e.bounds);
      }}
    >
      <Show
        when={count()}
        fallback={
          <View class="@Layout.fill justify-center items-center w-full gap-2" role="status">
            <HudPlate variant="tactical">
              <Text class={`${packClass("CardHand", "empty")}`}>{t("card.hand.empty")}</Text>
            </HudPlate>
          </View>
        }
      >
        <Scroll
          class="w-full @Layout.fill mask-scroll-x"
          contentClass="flex-row items-end min-w-full justify-center @max-reflow/hand-body:justify-start pt-16 pb-8 px-6 @max-reflow/hand-body:pt-12 @max-reflow/hand-body:pb-6 @max-reflow/hand-body:px-3 @max-reflow/hand-body:gap-2 gap-0"
          role="listbox"
          label={props.label || t("card.hand.name")}
        >
          <For each={props.cards}>
            {(c, i) => {
              const selected = () => c().id === props.selected;
              const afterSelected = () => i() > 0 && props.cards[i() - 1]?.id === props.selected;
              const spacingClass = () => {
                if (i() === 0) return "";
                if (selected() || afterSelected()) return "ms-2 @max-reflow/hand-body:ms-0";
                return overlapClass(count());
              };
              const parabolicDrop = () => {
                if (selected() || props.fan === 0) return 0;
                const arc = Math.min(Math.abs(props.fan) * 2.6, 26);
                return Math.round(c().at * c().at * arc);
              };
              const cardAngle = () => (selected() ? 0 : c().at * props.fan);
              const cardTranslateY = () => (selected() ? -26 : parabolicDrop());
              return (
                <View
                  class={`group/card relative @Layout.content w-card aspect-32/45 origin-[50%_100%] transition-transform duration-fast ease-out hover:z-20 ${spacingClass()} ${packClass("CardHand", "slot")} data-selected:z-30`}
                  data-playable={c().playable}
                  data-tail={c().at === 1 || count() === 1}
                  data-selected={selected()}
                  style={{
                    transform: `translateY(${cardTranslateY()}px) rotate(${cardAngle()}deg)${selected() ? " scale(1.06)" : ""}`,
                  }}
                >
                  <View
                    class={`relative flex-row items-stretch size-full justify-stretch p-0 rounded-card ${selected() ? (c().playable ? "ring-regular ring-accent shadow-glow" : "ring-regular ring-border-strong shadow-lift") : ""} ${packClass("CardHand", "card")} focus-visible:@Focus.ring`}
                    role="option"
                    tabIndex={0}
                    data-playable={c().playable}
                    selected={selected()}
                    label={c().name}
                    description={c().playable ? c().text : (c().reason || t("card.hand.unplayable"))}
                    draggable={c().playable ? c().id : undefined}
                    onPress={(e) => {
                      if (selected() && c().playable) {
                        props.onPlay?.(e, c().id);
                      } else {
                        props.onSelect?.(e, c().id);
                      }
                    }}
                    onSwipe={(e) => {
                      if (c().playable && e.key === "up") props.onPlay?.(e, c().id);
                    }}
                    onDragStart={(e) => {
                      if (c().playable) {
                        const pt = toLocal(e);
                        dragCardId.set(c().id);
                        dragFrom.set(pt);
                        dragTo.set(pt);
                      }
                      props.onSelect?.(e, c().id);
                      props.onDragStart?.(e, c().id);
                    }}
                    onDragMove={(e) => {
                      if (dragCardId() === c().id) {
                        dragTo.set(toLocal(e));
                      }
                      props.onDragMove?.(e, c().id);
                    }}
                    onDragEnd={(e) => {
                      if (dragCardId() === c().id) {
                        dragCardId.set(null);
                        dragFrom.set(null);
                        dragTo.set(null);
                      }
                      props.onDragEnd?.(e, c().id);
                      if (c().playable && e.value !== "") props.onPlay?.(e, c().id);
                    }}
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
                        playable={c().playable}
                        dim={!c().playable}
                        lockReason={!c().playable ? (c().reason || t("card.hand.unplayable")) : undefined}
                      />
                    </View>
                  </View>
                  {/* Integrated top quick-play crest on raised selected playable card */}
                  <Show when={selected() && c().playable}>
                    <View
                      class={`absolute -top-lg inset-x-sm flex-row items-center justify-center gap-1 py-0.5 px-2 rounded-capsule bg-accent text-accent-fg shadow-glow-sm cursor-pointer ${packClass("CardHand", "play")}`}
                      role="button"
                      label={t("card.hand.play")}
                      onPress={(e) => props.onPlay?.(e, c().id)}
                    >
                      <Icon class="size-icon-xxs" name="play" />
                      <Text class="text-2xs font-bold uppercase tracking-label whitespace-nowrap">{t("card.hand.play")}</Text>
                    </View>
                  </Show>
                </View>
              );
            }}
          </For>
        </Scroll>
      </Show>
      <Show when={activeArrow() !== null}>
        <TargetingArrow
          class="absolute inset-0 z-40"
          from={activeArrow()!.from}
          to={activeArrow()!.to}
          tone={activeArrow()!.tone}
          locked={activeArrow()!.locked}
          label={activeArrow()!.label}
        />
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<CardHandProps>> = {
  default: {"label":"","selected":"strike","fan":6,"cards":[{"id":"strike","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage. Apply 1 Burn.","playable":true,"at":-1},{"id":"guard","name":"Iron Guard","cost":"1","icon":"shield","art":0,"type":"skill","typeLabel":"Skill","rarity":"common","text":"Gain 5 Block.","playable":true,"at":-0.33},{"id":"surge","name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power","rarity":"rare","text":"Draw 2 cards each turn.","playable":false,"reason":"No energy","at":0.33},{"id":"wound","name":"Wound","cost":"","icon":"skull","art":0,"type":"status","typeLabel":"Status","rarity":"common","text":"Unplayable.","playable":false,"at":1}]},
  targeting: {"label":"","selected":"strike","fan":6,"targeting":{"cardId":"strike","from":[168,148],"to":[420,36],"locked":true,"tone":"danger","label":"6 DMG"},"cards":[{"id":"strike","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage. Apply 1 Burn.","playable":true,"at":-1},{"id":"guard","name":"Iron Guard","cost":"1","icon":"shield","art":0,"type":"skill","typeLabel":"Skill","rarity":"common","text":"Gain 5 Block.","playable":true,"at":-0.33},{"id":"surge","name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power","rarity":"rare","text":"Draw 2 cards each turn.","playable":false,"reason":"No energy","at":0.33},{"id":"wound","name":"Wound","cost":"","icon":"skull","art":0,"type":"status","typeLabel":"Status","rarity":"common","text":"Unplayable.","playable":false,"at":1}]},
  empty: {"label":"","selected":"","fan":6,"cards":[]},
  single: {"label":"","selected":"","fan":0,"cards":[{"id":"strike","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage.","playable":true,"at":0}]},
  disabled: {"label":"","selected":"surge","fan":0,"cards":[{"id":"strike","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage.","playable":false,"at":-1},{"id":"surge","name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power","rarity":"rare","text":"Draw 2 cards each turn.","playable":false,"at":1}]},
  overflow: {"label":"","selected":"c6","fan":10,"cards":[{"id":"c1","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage.","playable":true,"at":-1},{"id":"c2","name":"Iron Guard","cost":"1","icon":"shield","art":0,"type":"skill","typeLabel":"Skill","rarity":"common","text":"Gain 5 Block.","playable":true,"at":-0.8},{"id":"c3","name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power","rarity":"rare","text":"Draw 2 cards each turn.","playable":false,"at":-0.6},{"id":"c4","name":"Thousandfold Lamentation of the Drowned Cathedral","cost":"10","icon":"skull","art":0,"type":"power","typeLabel":"Power","rarity":"legendary","text":"At the start of your turn every enemy loses 3 Strength and you draw 2 cards.","playable":false,"at":-0.4},{"id":"c5","name":"Quickstep","cost":"0","icon":"leaf","art":0,"type":"skill","typeLabel":"Skill","rarity":"uncommon","text":"Draw 1 card.","playable":true,"at":-0.2},{"id":"c6","name":"Cleave","cost":"1","icon":"sword","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 8 damage to all enemies.","playable":true,"at":0},{"id":"c7","name":"Mend","cost":"2","icon":"heart","art":0,"type":"skill","typeLabel":"Skill","rarity":"uncommon","text":"Heal 6.","playable":true,"at":0.2},{"id":"c8","name":"Wound","cost":"","icon":"skull","art":0,"type":"status","typeLabel":"Status","rarity":"common","text":"Unplayable.","playable":false,"at":0.4},{"id":"c9","name":"Bash","cost":"2","icon":"sword","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 8 damage. Apply 2 Vulnerable.","playable":true,"at":0.6},{"id":"c10","name":"Ward","cost":"1","icon":"shield","art":0,"type":"skill","typeLabel":"Skill","rarity":"common","text":"Gain 8 Block.","playable":true,"at":0.8},{"id":"c11","name":"Burn","cost":"","icon":"fire","art":0,"type":"status","typeLabel":"Status","rarity":"common","text":"Unplayable. Take 2 damage at the end of your turn.","playable":false,"at":1}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"details":"Play"} as const;
