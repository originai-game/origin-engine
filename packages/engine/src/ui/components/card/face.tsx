import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, packClass, View, t } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { RichText, type RichSpan } from "../../controls/rich-text";
import "./card.en.strings.ts";

export interface CardFaceProps {
  class?: string;
  /** The card's name as the game words it (an upgraded card's name included). */
  name: string;
  /** Its cost as the game words it (2, X, 0); empty hides the cost gem (a relic, an unplayable curse). */
  cost: string;
  /** Its art as an icon in the style's or the game's atlas, used when art is 0. */
  icon: string;
  /** A painted picture (og.load.texture) filling the art window; 0 shows the icon. */
  art: Texture | 0;
  /** The card's type for the pack's frame (attack, skill, power, curse, status, or the game's own word); it reaches the frame as data-type. */
  type: string;
  /** The type line as the game words it (Attack, Skill · Rare); empty hides it. */
  typeLabel: string;
  /** common, uncommon, rare, epic, legendary or mythic; rare and above draw the ornate card frame. */
  rarity: string;
  /** The rules text as the game words it, every number already computed; it wraps, up to four lines and then an ellipsis, and the art window gives it the room. */
  text: string;
  /** Optional rich rules spans (takes precedence over plain text when provided). */
  spans?: ReadonlyArray<RichSpan> | undefined;
  /** Dims the art region while keeping the card plate and text opaque and legible. */
  dim?: boolean;
  /** Optional lock/unplayable reason banner displayed across the bottom of the art box. */
  lockReason?: string | undefined;
  /** How short its place is: empty is full height; medium, small and tiny clamp the rules text to 3, 2 and 1 lines (tiny also drops the type line). */
  size?: string;
}

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

function parseRulesSpans(text: string): RichSpan[] {
  const tokens = text.split(/(\s+)/).filter((part) => part.length > 0 && !/^\s+$/.test(part));
  return tokens.map((word) => {
    if (/^[+-]?\d+(?:\.\d+)?%?\.?$/.test(word)) {
      return { text: word, bold: true, tone: "accent" };
    }
    return { text: word };
  });
}

/**
 * One card's face: the cost gem, the art window over its rarity's glow,
 * the name on its header plate, the type line and the rules text rendered
 * via RichText. Uses the pack's Card.* slots so every theme (including
 * Pixel and Fantasy) frames card titles cleanly without border overlap.
 */
export function CardFace(props: CardFaceProps) {
  const rarity = () => (RARITIES.has(props.rarity) ? props.rarity : "common");
  const isTiny = () => props.size === "tiny";
  const isSmall = () => props.size === "small" || isTiny();
  const isMedium = () => props.size === "medium" || isSmall();
  const rulesSpans = () => props.spans ?? (props.text ? parseRulesSpans(props.text) : []);
  return (
    <View
      class={`@container/card-face-body group/cardface relative flex-col size-full overflow-hidden @Layout.viewport p-1.5 gap-1 text-fg ${packClass("Card", "frame")} ${packClass("Card", "rarity", rarity())} data-type-attack:text-danger data-type-skill:text-info data-type-power:text-epic data-type-curse:text-fg-muted data-type-status:text-fg-muted data-type-relic:text-gold ${props.class ?? ""}`}
      data-framed={props.rarity === "rare" || props.rarity === "epic" || props.rarity === "legendary" || props.rarity === "mythic"}
      data-type-attack={props.type === "attack"}
      data-type-curse={props.type === "curse"}
      data-type-power={props.type === "power"}
      data-type-relic={props.type === "relic"}
      data-type-skill={props.type === "skill"}
      data-type-status={props.type === "status"}
      data-dim={props.dim === true}
      data-medium={isMedium()}
      data-small={isSmall()}
      data-tiny={isTiny()}
    >
      <View class="absolute inset-0 bg-linear-to-b from-current to-transparent to-32% opacity-faint pointer-events-none" />
      <View class={`relative flex-row items-center @Layout.fill min-h-9/50 justify-center overflow-hidden ${packClass("Card", "art")}`}>
        <Show
          when={props.art}
          fallback={<Icon class="w-14/25 h-19/25 text-fg group-data-dim/cardface:opacity-dim group-data-dim/cardface:grayscale" name={props.icon} />}
        >
          <Image class="absolute object-cover inset-0 size-full group-data-dim/cardface:opacity-dim group-data-dim/cardface:grayscale" src={props.art} />
        </Show>
        <Show when={(props.lockReason ?? "") !== ""}>
          <Badge
            tone="danger"
            variant="solid"
            class="absolute inset-x-xs bottom-xs justify-center pointer-events-none"
          >
            <Icon class="size-icon-xxs shrink-0" name="lock" />
            <Text class="whitespace-nowrap truncate">{props.lockReason}</Text>
          </Badge>
        </Show>
      </View>
      <View class={`@Layout.content w-full px-1.5 py-0.5 ${packClass("Card", "header")}`}>
        <Text class="text-center line-clamp-2 text-caption @max-xs/card-face-body:text-xs font-bold leading-tight text-fg overflow-hidden group-data-medium/cardface:line-clamp-1">
          {props.name}
        </Text>
      </View>
      <Show when={props.typeLabel && !isTiny()}>
        <Text class="text-center whitespace-nowrap text-ellipsis text-2xs leading-snug py-0.5 font-bold tracking-label uppercase text-fg-muted overflow-hidden group-data-type-attack/cardface:text-danger group-data-type-skill/cardface:text-info group-data-type-power/cardface:text-epic group-data-type-curse/cardface:text-fg-muted">
          {props.typeLabel}
        </Text>
      </Show>
      <Show when={rulesSpans().length > 0}>
        <View class={`@Layout.content w-full overflow-hidden px-1.5 py-1 ${packClass("Card", "rules")}`}>
          <Show
            when={props.spans || (!isSmall() && props.text.length <= 120)}
            fallback={
              <Text class="text-center line-clamp-4 text-xs leading-snug text-fg overflow-hidden group-data-medium/cardface:line-clamp-3 group-data-small/cardface:line-clamp-2 group-data-tiny/cardface:line-clamp-1">
                {props.text}
              </Text>
            }
          >
            <RichText
              spans={rulesSpans()}
              class="justify-center text-center text-xs leading-snug text-fg"
            />
          </Show>
        </View>
      </Show>
      <Show when={props.cost}>
        <View
          class={`flex-row items-center justify-center absolute start-xs top-xs size-sm gap-0 text-base font-bold ${packClass("Card", "cost")}`}
          label={t("card.face.cost", { cost: props.cost })}
        >
          <Text class="whitespace-nowrap tabular-nums">{props.cost}</Text>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<CardFaceProps>> = {
  default: {"name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage. Apply 1 Burn.","dim":false},
  relic: {"name":"Lantern of Dusk","cost":"","icon":"crown","art":0,"type":"relic","typeLabel":"Relic","rarity":"rare","text":"At the start of each combat, gain 1 energy.","dim":false},
  overflow: {"name":"Thousandfold Lamentation of the Drowned Cathedral","cost":"10","icon":"skull","art":0,"type":"power","typeLabel":"Power · Legendary","rarity":"legendary","text":"At the start of your turn, every enemy loses 3 Strength, you draw 2 cards, gain 2 Block for each card in your discard pile and Exhaust a random card from your hand. Ethereal. Innate. Retain.","dim":false},
  dim: {"name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power · Rare","rarity":"rare","text":"Draw 2 more cards each turn.","dim":true},
};
