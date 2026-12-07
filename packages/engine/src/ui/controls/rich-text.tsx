import {
  For,
  Icon,
  Show,
  Text,
  View,
  createMemo,
  packClass,
  parseRichMarkup,
  type ParsedRichMarkup,
  type RichCharFx,
  type RichPause,
  type RichSpan,
  type RichSpeed,
  type RichTone,
  type UiEvent,
} from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import { Tooltip } from "./tooltip";

export {
  parseRichMarkup,
  type ParsedRichMarkup,
  type RichCharFx,
  type RichPause,
  type RichSpan,
  type RichSpeed,
  type RichTone,
};

export interface RichTextProps {
  /** The runs in reading order (optional when `markup` is provided). */
  spans?: ReadonlyArray<RichSpan> | undefined;
  /** Optional inline markup string (`<b>`, `<c=gold>`, `<wave>`, `<icon=flame/>`, `<key=confirm/>`, `<kw=Burn gloss="...">`, etc.). */
  markup?: string | undefined;
  /** Native per-character typewriter reveal count (undefined shows all characters with zero line-wrap jump). */
  revealChars?: number | undefined;
  /** Classes after its own (type size, alignment). */
  class?: string | undefined;
  /** Accessible label override (defaults to full text). */
  label?: string | undefined;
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
  if (prev.noSpace || curr.noSpace) return false;
  const prevText = spanWords(prev);
  const currText = spanWords(curr);
  if (currText && !curr.icon && !curr.action && NO_SPACE_BEFORE.test(currText)) return false;
  if (prevText && NO_SPACE_AFTER.test(prevText)) return false;
  return Boolean(prevText || prev.icon || prev.action) && Boolean(currText || curr.icon || curr.action);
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
  const resolvedSpans = createMemo<ReadonlyArray<RichSpan>>(() => {
    if (props.spans && props.spans.length > 0) return props.spans;
    if (props.markup) return parseRichMarkup(props.markup).spans;
    return [];
  });

  const toneClass = (span: RichSpan) => {
    if (span.color) return `text-[${span.color}]`;
    return TONE[span.tone ?? (span.keyword ? "accent" : "fg")];
  };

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
      <Text
        class={`whitespace-nowrap ${tone()} ${span().bold === false ? "" : "font-semibold"}`}
        charFx={span().charFx}
      >
        {span().text || span().keyword}
      </Text>
    </View>
  );

  return (
    <Text
      class={`@Layout.text leading-normal ${props.class ?? ""}`}
      revealChars={props.revealChars}
      label={props.label}
    >
      <For each={resolvedSpans()}>
        {(s, idx) => {
          const sep = () => (needsSeparator(resolvedSpans(), idx()) ? " " : "");
          const words = () => spanWords(s());
          const tone = () => toneClass(s());
          return (
            <>
              {sep()}
              <Show
                when={s().keyword}
                fallback={
                  <>
                    <Show when={s().action}>
                      <InputGlyph action={s().action ?? ""} size="sm" />
                    </Show>
                    <Show when={s().icon}>
                      <Icon class={`size-icon-xs ${tone()}`} name={s().icon ?? ""} />
                      {words() ? "\u00A0" : ""}
                    </Show>
                    <Show when={s().text}>
                      <Text
                        class={`${tone()} ${s().bold ? "font-bold" : ""} ${s().italic ? "italic" : ""} ${s().underline ? "underline" : ""} ${s().strike ? "line-through" : ""}`}
                        charFx={s().charFx}
                      >
                        {s().text}
                      </Text>
                    </Show>
                  </>
                }
              >
                <Show when={s().gloss} fallback={keywordChip(s, tone)}>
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
