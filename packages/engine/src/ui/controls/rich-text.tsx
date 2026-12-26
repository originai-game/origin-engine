import { og, type TextSpan } from "@origingame/engine";
import {
  For,
  Icon,
  Show,
  Text,
  View,
  createEffect,
  createMemo,
  createSignal,
  parseRichMarkup,
  untrack,
  useClock,
  useRead,
  type ParsedRichMarkup,
  type RichCharFx,
  type RichPause,
  type RichSpan,
  type RichSpeed,
  type RichTone,
  type UiEvent,
  usePart,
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
  /** Plain words drawn with `attributes`, in place of `markup`: a dialogue line's `text`, a caption's. */
  text?: string | undefined;
  /** The attributes of `text` (`DialogueView.spans`, `TimelineCaption.spans`): `b`, `i`, `u`, `s`, `emphasis`, a tone's name (`[danger]`), `color` with a `value`, a character effect (`[wave]`). Another name is left as plain words. */
  attributes?: readonly TextSpan[] | undefined;
  /** Explicit typewriter character reveal count (`-1` reveals all). Overrides `charsPerSecond`. */
  revealChars?: number | undefined;
  /** Deterministic typewriter reveal rate in characters per second; honors `<pause=s/>` and `<speed=k>` markup tags. */
  charsPerSecond?: number | undefined;
  /** Immediately completes an active `charsPerSecond` typewriter reveal when true. */
  skipReveal?: boolean | undefined;
  /** Fired once when a `charsPerSecond` typewriter reveal reaches the end of the text. */
  onRevealComplete?: (() => void) | undefined;
  /** The skin's part it is drawn with (default `rich-text`): its pieces are one by each tone (`accent`, `danger`, `gold`, `legendary`), `keyword` (the mark under one), `gloss-title` and `gloss`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Fired when a tagged keyword span is activated. */
  onKeyword?: ((e: UiEvent, keyword: string) => void) | undefined;
}

const FLAG: Record<string, Partial<RichSpan>> = {
  b: { bold: true },
  bold: { bold: true },
  strong: { bold: true },
  i: { italic: true },
  italic: { italic: true },
  em: { italic: true },
  emphasis: { italic: true },
  u: { underline: true },
  underline: { underline: true },
  s: { strike: true },
  strike: { strike: true },
  wave: { charFx: "wave" },
  shake: { charFx: "shake" },
  jitter: { charFx: "jitter" },
  pop: { charFx: "pop" },
  rainbow: { charFx: "rainbow" },
};

const TONES: ReadonlySet<string> = new Set<RichTone>(["fg", "muted", "accent", "success", "warn", "danger", "info", "gold", "common", "uncommon", "rare", "epic", "legendary", "mythic"]);

/** What an attribute draws its words with; nothing for a name RichText does not know. */
function styleOf(attribute: TextSpan): Partial<RichSpan> | null {
  const flag = FLAG[attribute.name];
  if (flag !== undefined) return flag;
  if (TONES.has(attribute.name)) return { tone: attribute.name as RichTone };
  if (attribute.name === "color" || attribute.name === "c") {
    const value = String(attribute.properties?.value ?? attribute.properties?.[attribute.name] ?? "");
    if (TONES.has(value)) return { tone: value as RichTone };
    if (/^#[0-9a-fA-F]{3,8}$/.test(value)) return { color: value };
  }
  return null;
}

/** Plain words cut where their attributes begin and end, each run with the styles of the attributes over it. Offsets count Unicode scalars. */
function attributed(text: string, attributes: readonly TextSpan[] | undefined): RichSpan[] {
  const chars = Array.from(text);
  const styled: { from: number; to: number; style: Partial<RichSpan> }[] = [];
  for (const a of attributes ?? []) {
    const style = a.length > 0 ? styleOf(a) : null;
    if (style !== null) styled.push({ from: Math.max(a.position, 0), to: Math.min(a.position + a.length, chars.length), style });
  }
  const cuts = [...new Set([0, chars.length, ...styled.flatMap((r) => [r.from, r.to])])].filter((c) => c >= 0 && c <= chars.length).sort((a, b) => a - b);
  const out: RichSpan[] = [];
  for (let i = 0; i + 1 < cuts.length; i++) {
    const from = cuts[i]!, to = cuts[i + 1]!;
    const span: RichSpan = { text: chars.slice(from, to).join(""), noSpace: true };
    for (const r of styled) if (r.from <= from && r.to >= to) Object.assign(span, r.style);
    out.push(span);
  }
  return out;
}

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
 * Inline rich text renderer supporting markup tags, keyword actions, and deterministic typewriter reveal.
 *
 * Also known as: typewriter text, dialogue text, text reveal, coloured text, inline icon text, markup text
 */
export function RichText(props: RichTextProps) {
  const look = usePart("rich-text", () => props.part);
  const touch = useRead((world) => og.input.device(world) === "touch");
  const clock = useClock();
  const parsed = createMemo<ParsedRichMarkup | null>(() => {
    if (props.spans && props.spans.length > 0) return null;
    if (props.text !== undefined) return null;
    if (props.markup) return parseRichMarkup(props.markup);
    return null;
  });

  const resolvedSpans = createMemo<ReadonlyArray<RichSpan>>(() => {
    if (props.spans && props.spans.length > 0) return props.spans;
    if (props.text !== undefined) return attributed(props.text, props.attributes);
    return parsed()?.spans ?? [];
  });

  const totalChars = createMemo(() => {
    const p = parsed();
    if (p) return p.totalChars;
    let count = 0;
    for (const s of resolvedSpans()) {
      if (s.icon || s.action) count += 1;
      const words = spanWords(s);
      if (words) count += Array.from(words).length;
    }
    return count;
  });

  const typedChars = createSignal(-1);
  const typingActive = createSignal(false);
  let floatChars = 0;
  let pauseRemaining = 0;
  let nextPauseIdx = 0;
  let lastTick = -1;
  let completed = false;

  createEffect(() => {
    const rate = props.charsPerSecond ?? 0;
    const total = totalChars();
    // Track markup / spans identity so changing dialogue resets the typewriter.
    props.markup;
    props.spans;
    props.text;
    if (props.revealChars !== undefined || rate <= 0 || props.skipReveal || total <= 0) {
      floatChars = total;
      pauseRemaining = 0;
      nextPauseIdx = 0;
      lastTick = -1;
      typedChars.set(-1);
      typingActive.set(false);
      if (props.skipReveal && rate > 0 && !completed && total > 0) {
        completed = true;
        untrack(() => props.onRevealComplete?.());
      }
      return;
    }
    floatChars = 0;
    pauseRemaining = 0;
    nextPauseIdx = 0;
    lastTick = -1;
    completed = false;
    typedChars.set(0);
    typingActive.set(true);
  });

  createEffect(() => {
    if (!typingActive()) return;
    const c = clock();
    if (c.tick === lastTick || c.dt <= 0) return;
    lastTick = c.tick;

    const baseRate = props.charsPerSecond ?? 0;
    const total = untrack(totalChars);
    if (baseRate <= 0 || total <= 0) {
      typingActive.set(false);
      typedChars.set(-1);
      return;
    }
    const p = untrack(parsed);
    const pauses = p?.pauses ?? [];
    const speeds = p?.speeds ?? [];

    let dt = c.dt;
    while (dt > 0 && floatChars < total) {
      if (pauseRemaining > 0) {
        const spent = Math.min(pauseRemaining, dt);
        pauseRemaining -= spent;
        dt -= spent;
        if (pauseRemaining > 0) break;
      }
      while (nextPauseIdx < pauses.length && pauses[nextPauseIdx]!.at <= Math.floor(floatChars)) {
        pauseRemaining += pauses[nextPauseIdx]!.seconds;
        nextPauseIdx++;
      }
      if (pauseRemaining > 0) continue;

      let speedScale = 1;
      const curIdx = Math.floor(floatChars);
      for (let i = 0; i < speeds.length; i++) {
        if (speeds[i]!.at <= curIdx) speedScale = speeds[i]!.scale;
        else break;
      }
      const nextStop =
        nextPauseIdx < pauses.length ? Math.min(total, pauses[nextPauseIdx]!.at) : total;
      const step = baseRate * speedScale * dt;
      if (floatChars + step >= nextStop) {
        const needed = Math.max(0, nextStop - floatChars);
        dt -= needed / Math.max(1e-6, baseRate * speedScale);
        floatChars = nextStop;
      } else {
        floatChars += step;
        dt = 0;
      }
    }

    const revealed = Math.min(total, Math.floor(floatChars));
    if (revealed >= total) {
      typedChars.set(-1);
      typingActive.set(false);
      if (!completed) {
        completed = true;
        untrack(() => props.onRevealComplete?.());
      }
    } else {
      typedChars.set(revealed);
    }
  });

  const effectiveReveal = () => {
    if (props.revealChars !== undefined) return props.revealChars;
    if ((props.charsPerSecond ?? 0) > 0 && !props.skipReveal) return typedChars();
    return undefined;
  };

  const toneClass = (span: RichSpan) => {
    if (span.color) return `text-[${span.color}]`;
    return look().piece(span.tone ?? (span.keyword ? "accent" : "fg"));
  };

  const keywordChip = (span: () => RichSpan, tone: () => string) => (
    <View
      role="button"
      tabIndex={0}
      label={span().keyword}
      description={span().gloss}
      class={`flex-row items-center gap-0.5 ${look().piece("keyword")}`}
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
      class={`min-w-0 shrink leading-normal ${look().class} ${props.class ?? ""}`}
      revealChars={effectiveReveal()}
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
                      <Show when={touch()} fallback={<InputGlyph action={s().action ?? ""} size="sm" />}>
                        <Text class="font-semibold" glyph={s().action} />
                      </Show>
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
                        <Text class={look().piece("gloss-title")}>{s().keyword}</Text>
                        <Text class={look().piece("gloss")}>{s().gloss}</Text>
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
