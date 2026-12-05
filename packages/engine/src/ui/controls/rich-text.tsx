import { For, Icon, Show, Text, View, packClass, type UiEvent } from "@origingame/engine/ui";
import { Tooltip } from "./tooltip";

export type RichTone = "fg" | "muted" | "accent" | "success" | "warn" | "danger" | "info" | "gold" | "common" | "uncommon" | "rare" | "epic" | "legendary" | "mythic";

/** One run of a RichText: words in one style, an icon, or a glossary keyword. */
export interface RichSpan {
  /** Its words (empty with `icon` alone). */
  text?: string | undefined;
  /** Its colour: `fg`, `muted`, `accent`, `success`, `warn`, `danger`, `info`, `gold`, or a rarity (`common` … `mythic`); `fg` (the default) reads in the ground's ink, and a keyword defaults to `accent`. */
  tone?: RichTone | undefined;
  /** Its words in bold. Default false; a keyword is semi-bold unless this is `false`. */
  bold?: boolean | undefined;
  /** Its words in italics (not a keyword's). Default false. */
  italic?: boolean | undefined;
  /** An atlas icon drawn inline, one em square, before the words. */
  icon?: string | undefined;
  /** A keyword the game explains: underlined, focusable, and its `gloss` shown in a tooltip on hover or focus. Its words are `text` when given, else the keyword. */
  keyword?: string | undefined;
  /** What the keyword means (Burn: 4 damage a second for 3 s). */
  gloss?: string | undefined;
}

export interface RichTextProps {
  /** The runs in reading order. */
  spans: ReadonlyArray<RichSpan>;
  /** Classes after its own (type size, alignment). */
  class?: string | undefined;
  /** A keyword was focused or pressed (the game may show a glossary page): the event and the span's `keyword`. */
  onKeyword?: ((e: UiEvent, keyword: string) => void) | undefined;
}

const TONE: Record<RichTone, string> = {
  fg: "",
  muted: "text-fg-muted",
  accent: "text-accent-ink",
  success: "text-success",
  warn: "text-warn",
  danger: "text-danger",
  info: "text-info",
  gold: "text-gold",
  common: "text-common",
  uncommon: "text-uncommon",
  rare: "text-rare",
  epic: "text-epic",
  legendary: "text-legendary",
  mythic: "text-mythic",
};

const NO_SPACE_BEFORE = /^[\s.,;:!?)\]\}”’'…%°。，、；：！？）】》]/;
const NO_SPACE_AFTER = /[\s(\[\{“‘/—–-]$/;

function spanWords(span: RichSpan): string {
  return span.text ?? (span.keyword ?? "");
}

function needsSeparator(spans: ReadonlyArray<RichSpan>, index: number): boolean {
  if (index <= 0) return false;
  const prev = spans[index - 1]!;
  const curr = spans[index]!;
  const prevText = spanWords(prev);
  const currText = spanWords(curr);
  if (currText && !curr.icon && NO_SPACE_BEFORE.test(currText)) return false;
  if (prevText && NO_SPACE_AFTER.test(prevText)) return false;
  return Boolean(prevText || prev.icon) && Boolean(currText || curr.icon);
}

/**
 * Tells the player a rule or description in styled words (a card's text, an item's effect), given runs of coloured words, inline icons and explained keywords.
 * Structured inline text for tooltips, card rules and item descriptions:
 * rendered as a single Parley `<Text>` paragraph with nested `<Text>` spans,
 * inline `<Icon>` boxes, and inline `<Tooltip>` keyword pills (backed by
 * `para.rs` inline `Kind::Box` support) so multi-word runs wrap naturally
 * and punctuation never detaches with a flex gap. Runs are joined with a
 * space, except before punctuation and after an opening bracket or dash.
 *
 * Also known as: formatted text, card text, item description, keyword text, tooltip text, styled text, glossary text.
 */
export function RichText(props: RichTextProps) {
  const keywordChip = (span: () => RichSpan, tone: () => string) => (
    <View
      role="button"
      tabIndex={0}
      label={span().keyword}
      description={span().gloss}
      class={`flex-row items-center gap-0.5 px-xxs ${packClass("RichText", "keyword")}`}
      onFocus={(e) => props.onKeyword?.(e, span().keyword ?? "")}
      onPress={(e) => props.onKeyword?.(e, span().keyword ?? "")}
    >
      <Show when={span().icon}>
        <Icon class={`size-icon-xs shrink-0 ${tone()}`} name={span().icon ?? ""} />
      </Show>
      <Text class={`whitespace-nowrap ${tone()} ${span().bold === false ? "" : "font-semibold"}`}>
        {span().text || span().keyword}
      </Text>
    </View>
  );

  return (
    <Text class={`@Layout.text leading-normal ${props.class ?? ""}`}>
      <For each={props.spans}>
        {(s, idx) => {
          const sep = () => (needsSeparator(props.spans, idx()) ? " " : "");
          const words = () => spanWords(s());
          const tone = () => TONE[s().tone ?? (s().keyword ? "accent" : "fg")];
          return (
            <>
              {sep()}
              <Show
                when={s().keyword}
                fallback={
                  <>
                    <Show when={s().icon}>
                      <Icon class={`size-icon-xs ${tone()}`} name={s().icon ?? ""} />
                      {words() ? "\u00A0" : ""}
                    </Show>
                    <Show when={s().text}>
                      <Text class={`${tone()} ${s().bold ? "font-bold" : ""} ${s().italic ? "italic" : ""}`}>
                        {s().text}
                      </Text>
                    </Show>
                  </>
                }
              >
                <Show
                  when={s().gloss}
                  fallback={keywordChip(s, tone)}
                >
                  <Tooltip
                    placement="top"
                    delay={0.2}
                    interactive
                    content={() => (
                      <View class={`flex-col gap-xxs ${packClass("RichText", "gloss")}`}>
                        <Text class="font-bold">{s().keyword}</Text>
                        <Text class="text-fg-muted">{s().gloss}</Text>
                      </View>
                    )}
                  >
                    {keywordChip(s, tone)}
                  </Tooltip>
                </Show>
              </Show>
            </>
          );
        }}
      </For>
    </Text>
  );
}

export const ground = "panel";

export const fixtures: Record<string, Partial<RichTextProps>> = {
  default: {
    spans: [
      { text: "Deal" },
      { text: "12", bold: true, tone: "danger" },
      { text: "damage and apply" },
      { keyword: "Burn", icon: "flame", tone: "warn", gloss: "Takes 4 damage each second for 3 seconds." },
      { text: "." },
    ],
  },
  wrapping: {
    class: "max-w-xs",
    spans: [
      { text: "Gain" },
      { text: "8", bold: true, tone: "info" },
      { keyword: "Block", icon: "shield", tone: "info", gloss: "Prevents incoming damage until your next turn." },
      { text: ", draw 2 cards, and trigger" },
      { keyword: "Overcharge", icon: "bolt", tone: "gold", gloss: "Next skill deals 50% bonus damage." },
      { text: "!" },
    ],
  },
  rarity: { spans: [{ text: "Drops a" }, { text: "Legendary", tone: "legendary", bold: true }, { text: "relic." }] },
};
