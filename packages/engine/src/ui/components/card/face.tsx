import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, packClass, View, t } from "@origingame/engine/ui";
import { RichText, type RichSpan } from "../../controls/rich-text";
import "./card.en.strings.ts";

export interface CardFaceProps {
  /** Classes after the face's own (a width, an aspect ratio): the face fills its parent by default. */
  class?: string;
  /** The card's name as the game words it (an upgraded card's name included); clamped to two lines, one at medium and smaller. */
  name: string;
  /** Its cost as the game words it (2, X, 0); empty hides the cost gem (a relic, an unplayable curse). */
  cost: string;
  /** Its art as an icon in the style's or the game's atlas, used when art is 0. */
  icon: string;
  /** A painted picture (og.load.texture) filling the art window; 0 shows the icon. */
  art: Texture | 0;
  /** The card's type for the pack's frame: attack, skill, power, curse, status and relic reach the frame as data-type-attack and so on; any other word draws the plain frame. */
  type: string;
  /** The type line as the game words it (Attack, Skill · Rare); empty hides it, and so does size tiny. */
  typeLabel: string;
  /** common, uncommon, rare, epic, legendary or mythic (any other word is common); rare and above draw the ornate card frame. */
  rarity: string;
  /** The rules text as the game words it, every number already computed; its numbers (+2, 1.5, 30%) are highlighted inline, clamped to four lines (three, two, one at medium, small, tiny); empty with no spans hides the rules box. */
  text: string;
  /** Rich rules spans drawn instead of text when there is at least one; default none. */
  spans?: ReadonlyArray<RichSpan> | undefined;
  /** Dims the art region and tints the cost gem red while keeping the card plate and text legible; default false (a non-empty lockReason dims it too). */
  dim?: boolean;
  /** Rims the card in the accent colour, marking a playable card in hand; default false. */
  playable?: boolean;
  /** Why the card cannot be played, in the game's words: non-empty shows a lock emblem at the art's corner that announces it, and dims the card as dim does; empty or omitted is none. */
  lockReason?: string | undefined;
  /** How short its place is: empty (the default) or any other word is full height; medium, small and tiny clamp the rules text to 3, 2 and 1 lines and the name to one (tiny also drops the type line). */
  size?: string;
}

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

interface InlineRun {
  text: string;
  num: boolean;
}

/** Splits rules text into contiguous plain and numeric runs for single-paragraph Parley line-clamping. */
function splitNumericRuns(text: string): InlineRun[] {
  const runs: InlineRun[] = [];
  const re = /[+-]?\d+(?:\.\d+)?%?/g;
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) {
    if (m.index > last) {
      runs.push({ text: text.slice(last, m.index), num: false });
    }
    runs.push({ text: m[0], num: true });
    last = m.index + m[0].length;
  }
  if (last < text.length) {
    runs.push({ text: text.slice(last), num: false });
  }
  return runs;
}

/**
 * One card face up, as the game describes it: its name, cost, art, type line,
 * rarity and rules text, dimmed when the game says it cannot be played. It
 * draws the cost gem (tinted red when unplayable/unaffordable),
 * the art window over its rarity's glow (subtly dimmed with an unobtrusive
 * corner lock emblem when locked, never stamped with an art-blocking banner),
 * the name on its header plate, the type line, and Parley inline rich rules
 * text with numeric highlighting safely line-clamped at any length.
 *
 * Also known as: playing card, card front, card template, spell card, card frame, card render.
 */
export function CardFace(props: CardFaceProps) {
  const rarity = () => (RARITIES.has(props.rarity) ? props.rarity : "common");
  const isTiny = () => props.size === "tiny";
  const isSmall = () => props.size === "small" || isTiny();
  const isMedium = () => props.size === "medium" || isSmall();
  const unplayable = () => props.dim === true || (props.lockReason ?? "") !== "";
  const runs = () => (props.text ? splitNumericRuns(props.text) : []);
  return (
    <View
      class={`@container/card-face-body group/cardface relative flex-col size-full overflow-hidden @Layout.viewport p-1.5 gap-1 ${packClass("CardFace", "frame")} ${packClass("Card", "frame")} ${packClass("Card", "rarity", rarity())} ${packClass("CardFace", "type")} ${props.playable ? "ring-hairline ring-accent-border" : ""} ${unplayable() ? "border-border-muted" : ""} ${props.class ?? ""}`}
      data-framed={props.rarity === "rare" || props.rarity === "epic" || props.rarity === "legendary" || props.rarity === "mythic"}
      data-type-attack={props.type === "attack"}
      data-type-curse={props.type === "curse"}
      data-type-power={props.type === "power"}
      data-type-relic={props.type === "relic"}
      data-type-skill={props.type === "skill"}
      data-type-status={props.type === "status"}
      data-dim={unplayable()}
      data-medium={isMedium()}
      data-small={isSmall()}
      data-tiny={isTiny()}
    >
      <View class={`absolute inset-0 ${packClass("CardFace", "tint")} pointer-events-none`} />
      <View class={`relative flex-row items-center @Layout.fill min-h-9/50 justify-center overflow-hidden ${packClass("Card", "art")}`}>
        <Show
          when={props.art}
          fallback={<Icon class={`w-14/25 h-19/25 ${unplayable() ? "opacity-dim" : ""} ${packClass("CardFace", "icon")}`} name={props.icon} />}
        >
          <Image class={`absolute object-cover inset-0 size-full ${unplayable() ? "opacity-dim" : ""} ${packClass("CardFace", "art")}`} src={props.art} />
        </Show>
        <Show when={unplayable()}>
          <View class="absolute inset-0 bg-scrim/35 pointer-events-none" />
        </Show>
        <Show when={(props.lockReason ?? "") !== ""}>
          <View
            class="absolute top-xxs end-xxs flex items-center justify-center size-icon-sm rounded-full bg-stage/90 border-hairline border-danger-border pointer-events-none"
            label={props.lockReason}
          >
            <Icon class="size-icon-xxs text-stage-danger" name="lock" />
          </View>
        </Show>
      </View>
      <View class={`${packClass("Card", "header")} @Layout.content w-full @max-xs/card-face-body:px-1.5 @max-xs/card-face-body:py-0.5`}>
        <Text class={`w-full text-center line-clamp-2 ${packClass("CardFace", "name")} overflow-hidden group-data-medium/cardface:line-clamp-1`}>
          {props.name}
        </Text>
      </View>
      <Show when={props.typeLabel && !isTiny()}>
        <Text class={`@Layout.content w-full text-center whitespace-nowrap text-ellipsis ${packClass("CardFace", "kind")} py-0.5 @max-xs/card-face-body:py-0 overflow-hidden`}>
          {props.typeLabel}
        </Text>
      </Show>
      <Show when={(props.spans && props.spans.length > 0) || runs().length > 0}>
        <View class={`${packClass("Card", "rules")} @Layout.pane w-full overflow-hidden @max-xs/card-face-body:px-1.5 @max-xs/card-face-body:py-0`}>
          <Show
            when={props.spans && props.spans.length > 0}
            fallback={
              <Text class={`w-full text-center line-clamp-4 @max-xs/card-face-body:line-clamp-3 ${packClass("CardFace", "text")} @max-xs/card-face-body:leading-tight overflow-hidden group-data-medium/cardface:line-clamp-3 group-data-small/cardface:line-clamp-2 group-data-tiny/cardface:line-clamp-1`}>
                <For each={runs()}>
                  {(r) => (
                    <Show when={r().num} fallback={r().text}>
                      <Text class="font-bold text-accent-ink">{r().text}</Text>
                    </Show>
                  )}
                </For>
              </Text>
            }
          >
            <RichText
              spans={props.spans ?? []}
              class={`justify-center text-center ${packClass("CardFace", "text")} @max-xs/card-face-body:leading-tight`}
            />
          </Show>
        </View>
      </Show>
      <Show when={props.cost}>
        <View
          class={`flex-row items-center justify-center absolute start-xs top-xs size-sm gap-0 ${packClass("CardFace", "cost")} ${packClass("Card", "cost")} ${unplayable() ? "bg-danger-hi border-danger-border text-danger-fill-fg" : ""}`}
          label={t("card.face.cost", { cost: props.cost })}
        >
          <Text class={`whitespace-nowrap font-bold tabular-nums ${unplayable() ? "text-danger-fill-fg" : packClass("CardFace", "cost-value")}`}>{props.cost}</Text>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<CardFaceProps>> = {
  default: {"class":"w-6xl h-auto aspect-7/10","name":"Ember Strike","cost":"1","icon":"fire","art":0,"type":"attack","typeLabel":"Attack","rarity":"common","text":"Deal 6 damage. Apply 1 Burn.","dim":false},
  relic: {"class":"w-6xl h-auto aspect-7/10","name":"Lantern of Dusk","cost":"","icon":"crown","art":0,"type":"relic","typeLabel":"Relic","rarity":"rare","text":"At the start of each combat, gain 1 energy.","dim":false},
  overflow: {"class":"w-6xl h-auto aspect-7/10","name":"Thousandfold Lamentation of the Drowned Cathedral","cost":"10","icon":"skull","art":0,"type":"power","typeLabel":"Power · Legendary","rarity":"legendary","text":"At the start of your turn, every enemy loses 3 Strength, you draw 2 cards, gain 2 Block for each card in your discard pile and Exhaust a random card from your hand. Ethereal. Innate. Retain.","dim":false},
  dim: {"class":"w-6xl h-auto aspect-7/10","name":"Arcane Surge","cost":"3","icon":"bolt","art":0,"type":"power","typeLabel":"Power · Rare","rarity":"rare","text":"Draw 2 more cards each turn.","dim":true},
};
