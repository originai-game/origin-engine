import {
  For,
  Icon,
  Show,
  Text,
  View,
  createMemo,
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
  /** Pre-parsed rich text spans to render. */
  spans?: ReadonlyArray<RichSpan> | undefined;
  /** Inline rich text markup string parsed into styled spans. */
  markup?: string | undefined;
  /** Typewriter character reveal count (`-1` reveals all). */
  revealChars?: number | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Fired when a tagged keyword span is activated. */
  onKeyword?: ((e: UiEvent, keyword: string) => void) | undefined;
}

const TONE: Record<RichTone, string> = {
  fg: "",
  muted: "text-zinc-400",
  accent: "text-amber-300",
  success: "text-emerald-400",
  warn: "text-amber-400",
  danger: "text-red-400",
  info: "text-sky-400",
  gold: "text-amber-300",
  common: "text-zinc-300",
  uncommon: "text-emerald-400",
  rare: "text-sky-400",
  epic: "text-purple-400",
  legendary: "text-amber-400",
  mythic: "text-rose-400",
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

/** Inline rich text renderer supporting markup tags, keyword actions, and typewriter reveal. */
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
      class="flex-row items-center gap-0.5 px-0.5 border-b border-current/45 hover:border-current focus-visible:outline-2 focus-visible:outline-white/70"
      onFocus={(e) => props.onKeyword?.(e, span().keyword ?? "")}
      onPress={(e) => props.onKeyword?.(e, span().keyword ?? "")}
    >
      <Show when={span().icon}>
        <Icon class={`size-3.5 shrink-0 ${tone()}`} name={span().icon ?? ""} />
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
      class={`min-w-0 shrink leading-normal ${props.class ?? ""}`}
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
                      <Icon class={`size-3.5 ${tone()}`} name={s().icon ?? ""} />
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
                      <View class="flex-col gap-0.5 max-w-[240px]">
                        <Text class="font-bold text-zinc-100">{s().keyword}</Text>
                        <Text class="text-zinc-300">{s().gloss}</Text>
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
