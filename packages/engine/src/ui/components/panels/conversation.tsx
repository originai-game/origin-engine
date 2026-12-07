import {
  For,
  Icon,
  Image,
  Show,
  Text,
  View,
  createEffect,
  createMemo,
  createSignal,
  packClass,
  parseRichMarkup,
  playUiFeedback,
  t,
  untrack,
  useClock,
  useWorld,
  type UiEvent,
} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import type { BadgeTone } from "../../controls/badge";
import { Button } from "../../controls/button";
import { InputGlyph } from "../../controls/input-glyph";
import { RichText } from "../../controls/rich-text";
import "./conversation.en.strings.ts";

/** One reply the player can give. */
export interface ConversationReply {
  /** Stable key; `selected` and `onReply` name the reply by it. */
  id: string;
  /** The figure on the keycap before the reply (1, 2, 3). */
  number: number;
  /** What the player says. */
  text: string;
  /** Already chosen before: quiet, with a check at its end; still pressable. */
  used: boolean;
  /** Optional atlas icon leading the reply (e.g. sword, star, key for skill checks); omitted shows none. */
  icon?: string;
  /** Optional check/tag word at the reply's end (e.g. "Persuade 85%", "Quest"); omitted or empty shows none. */
  tag?: string;
  /** Ink of the check/tag word: neutral, accent (default), success, warn, danger, info, gold, silver, bronze, epic, legendary or mythic. */
  tagTone?: BadgeTone;
}

/** One character bust staged behind the dialogue plate in multi-speaker conversations. */
export interface ConversationStageActor {
  /** Stable key. */
  id: string;
  /** Actor name (used as accessible label). */
  name: string;
  /** Portrait/bust texture (`0` skips rendering). */
  portrait: Texture | 0;
  /** Stage placement behind the dialogue plate. */
  side: "left" | "center" | "right";
  /** Active speaker is lifted and fully lit; inactive speakers softly dim and recede. */
  active?: boolean;
}

export interface ConversationProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The speaker's name; empty is narration. */
  speaker: string;
  /** The speaker's portrait (og.load.texture); 0 hides it. Hidden on narrow screens. */
  portrait: Texture | 0;
  /** Optional multi-speaker stage busts rendered behind the dialogue plate (left / center / right). */
  stage?: ReadonlyArray<ConversationStageActor>;
  /** What is said now. */
  line: string;
  /** Optional stable line identifier: change this when two consecutive lines have identical text so typewriter reveal resets cleanly. */
  lineKey?: string | number;
  /** Characters of the line shown per second, by the world's tick, starting again with each new line; 0 (and when left out) shows the line at once, and setting 0 finishes a line early. A screen reader always reads the whole line. */
  rate?: number;
  /** The player's replies, keyed rows of { id, number, text, used, icon?, tag?, tagTone? }: number the figure before it; used greys a reply already chosen. Empty shows a Continue cue instead. */
  replies: ReadonlyArray<ConversationReply>;
  /** The id of the reply shown as selected; empty is none. */
  selected: string;
  /** Shows optional History, Skip and Auto buttons; hidden in existing compact layouts. Default false. */
  showControls?: boolean;
  /** The game permits opening conversation history. Default true. */
  canBacklog?: boolean;
  /** The game permits requesting a skip; the component never advances dialogue itself. Default false. */
  canSkip?: boolean;
  /** The game permits requesting an automatic-advance setting change. Default true. */
  canAuto?: boolean;
  /** The game's automatic-advance setting; toggleAuto requests a change without advancing dialogue. Default false. */
  auto?: boolean;
  /** The History button pressed (with `showControls`; disabled unless `canBacklog`): the event only. */
  onBacklog?: (e: UiEvent) => void;
  /** The line, Continue cue or `confirm` action pressed once the line is whole and there are no replies: the event only. While the line is still typing, the press finishes it instead. */
  onNext?: (e: UiEvent) => void;
  /** A reply pressed (used ones too): the event and the reply's id. */
  onReply?: (e: UiEvent, key?: string) => void;
  /** The Skip button pressed (with `showControls`; disabled unless `canSkip`): the event only. */
  onSkip?: (e: UiEvent) => void;
  /** The Auto button pressed (with `showControls`; disabled unless `canAuto`): the event only. */
  onToggleAuto?: (e: UiEvent) => void;
  /** The line is whole, typed out or finished early by a press: once per line, only when `rate` is above 0. */
  onRevealed?: (e: UiEvent) => void;
}

/**
 * What a character says to the player now and the replies they can choose:
 * the speaker, their portrait, the line (optionally typed out) and numbered
 * replies. A wide plate docked low over the scene: a portrait bust breaking
 * out of it, the speaker's name on a gilt-edged tab on its top edge, the
 * line in large type (typed out at `rate`), a pulsing advance diamond, and
 * under a rule the player's replies as rows with number keycaps, the
 * selected one lit by the selection bar, an optional icon and a check word
 * in its tone. Pressing the line finishes it, then asks for the next; the
 * game decides what each reply does.
 *
 * Also known as: dialogue box, dialog box, npc talk, speech box, visual novel text box, dialogue choices, chat bubble.
 */
export function Conversation(props: ConversationProps) {
  const clock = useClock();
  const world = useWorld();
  const finishedLineKey = createSignal("");
  const effectiveLineKey = () => (props.lineKey !== undefined ? `${String(props.lineKey)}::${props.line}` : props.line);

  let revealedStart = -1;
  let revealedLineKey = "";
  // The tick a line began: kept while the same key comes again (a store
  // that rebuilds each tick re-reads it), so the reveal advances.
  let startLineKey: string | null = null;
  let startTick = 0;
  const start = createMemo(() => {
    const key = effectiveLineKey();
    if (key !== startLineKey) {
      startLineKey = key;
      startTick = untrack(clock).tick;
      revealedLineKey = "";
      revealedStart = -1;
    }
    return { key, tick: startTick };
  });

  const parsed = createMemo(() => {
    const line = props.line;
    if (/<[a-z/]/i.test(line)) {
      return { hasMarkup: true as const, ...parseRichMarkup(line) };
    }
    const chars = Array.from(line);
    return {
      hasMarkup: false as const,
      spans: [],
      pauses: [],
      speeds: [],
      totalChars: chars.length,
      plainText: line,
    };
  });

  // Precompute cumulative reveal timestamp (seconds) per character honoring
  // punctuation pauses (`. ! ?` ~240ms, `, ; :` ~110ms), `<pause=s/>`, and `<speed=k>`.
  const schedule = createMemo(() => {
    const p = parsed();
    const rate = props.rate ?? 0;
    const chars = Array.from(p.plainText);
    const total = Math.max(p.totalChars, chars.length);
    const times = new Float32Array(total + 1);
    if (rate <= 0 || total === 0) {
      return { times, chars, total };
    }
    let pauseIdx = 0;
    let speedIdx = 0;
    let speed = 1;
    let tSec = 0;
    for (let i = 0; i < total; i++) {
      while (speedIdx < p.speeds.length && p.speeds[speedIdx]!.at <= i) {
        speed = p.speeds[speedIdx]!.scale;
        speedIdx++;
      }
      while (pauseIdx < p.pauses.length && p.pauses[pauseIdx]!.at <= i) {
        tSec += p.pauses[pauseIdx]!.seconds;
        pauseIdx++;
      }
      times[i] = tSec;
      const ch = chars[i] ?? "";
      tSec += 1 / Math.max(1e-3, rate * speed);
      if (ch === "." || ch === "!" || ch === "?" || ch === "。" || ch === "！" || ch === "？") {
        tSec += 0.24;
      } else if (ch === "," || ch === ";" || ch === ":" || ch === "，" || ch === "；" || ch === "、") {
        tSec += 0.11;
      }
    }
    times[total] = tSec;
    return { times, chars, total };
  });

  const reveal = createMemo<number | undefined>(() => {
    const rate = props.rate ?? 0;
    const { key, tick } = start();
    const { times, total } = schedule();
    if (
      rate <= 0 ||
      total === 0 ||
      finishedLineKey() === key ||
      (revealedLineKey === key && revealedStart === tick)
    ) {
      return undefined;
    }
    const c = clock();
    const elapsed = Math.max(0, (c.tick - tick) * c.dt);
    if (elapsed >= times[total]!) {
      revealedLineKey = key;
      revealedStart = tick;
      return undefined;
    }
    let lo = 0;
    let hi = total;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (times[mid]! <= elapsed) lo = mid;
      else hi = mid - 1;
    }
    const t0 = times[lo]!;
    const t1 = times[Math.min(lo + 1, total)]!;
    const frac = t1 > t0 ? Math.max(0, Math.min(1, (elapsed - t0) / (t1 - t0))) : 1;
    return lo + frac;
  });

  const isTyping = () => reveal() !== undefined;

  let lastBlipChar = -1;
  let lastBlipTime = -1;
  let blipLineKey = "";
  createEffect(() => {
    const key = effectiveLineKey();
    if (key !== blipLineKey) {
      blipLineKey = key;
      lastBlipChar = -1;
      lastBlipTime = -1;
    }
    const rev = reveal();
    if (rev === undefined) return;
    const idx = Math.floor(rev);
    if (idx <= lastBlipChar) return;
    const { chars } = schedule();
    const ch = chars[idx] ?? "";
    lastBlipChar = idx;
    if (!ch || /\s/.test(ch)) return;
    const c = untrack(clock);
    const now = c.tick * c.dt;
    if (lastBlipTime < 0 || now - lastBlipTime >= 0.045) {
      lastBlipTime = now;
      playUiFeedback("tick", 0);
    }
  });

  let told = "";
  createEffect(() => {
    const key = effectiveLineKey();
    if ((props.rate ?? 0) > 0 && !isTyping() && told !== key) {
      told = key;
      untrack(() => props.onRevealed?.({ world, type: "revealed", x: 0, y: 0, key: "", value: "", bounds: null, scroll: null }));
    }
  });

  const handleAdvance = (e: UiEvent) => {
    if (isTyping()) {
      finishedLineKey.set(effectiveLineKey());
      return;
    }
    if (props.replies.length === 0) {
      props.onNext?.(e);
    }
  };

  return (
    <View
      class={`@container/conversation-body relative mt-auto w-full @Layout.content flex-col overflow-visible px-xl pb-xl pt-3xl ${props.class ?? ""}`}
      label={props.speaker ? props.speaker : t("rpg.talk.narration")}
    >
      <Show when={(props.stage ?? []).some((a) => a.portrait)}>
        <View class="relative w-full h-5xl flex-row items-end justify-between px-xxl -mb-md pointer-events-none overflow-visible @max-reflow/conversation-body:hidden">
          <For each={(props.stage ?? []).filter((a) => a.portrait)} key={(a) => a.id}>
            {(a) => {
              const sideCls = () =>
                a().side === "center" ? "mx-auto" : a().side === "right" ? "ms-auto" : "me-auto";
              return (
                <View
                  class={`relative w-5xl h-6xl overflow-hidden transition-all duration-200 ${sideCls()} ${a().active ? "-translate-y-2 scale-105 opacity-100" : "translate-y-1 scale-95 opacity-50"}`}
                  role="image"
                  label={a().name}
                >
                  <Image class="size-full object-contain object-bottom" src={a().portrait} />
                </View>
              );
            }}
          </For>
        </View>
      </Show>
      <View class={`relative w-full overflow-visible flex-row items-stretch gap-xl px-xl pt-lg pb-md @Surface.window @Frame.window`}>
        <Show when={props.portrait}>
          <View class={`relative w-4xl h-5xl -mt-3xl @Layout.content self-end overflow-hidden @max-reflow/conversation-body:hidden @Surface.slot @Frame.slot`}>
            <Image class="size-full object-cover object-top" src={props.portrait} />
          </View>
        </Show>

        <View class="@Layout.fill min-w-0 flex-col gap-sm overflow-visible">
          <View class="flex-col gap-sm overflow-visible" onPress={handleAdvance} onAction={{ confirm: handleAdvance }}>
            <View class="flex-row items-start justify-between gap-md overflow-visible">
              <Show when={props.speaker} fallback={<View class="@Layout.fill" />}>
                <View class={`-mt-xxl self-start px-lg py-xs ${packClass("Conversation", "nameplate")}`}>
                  <Text class={packClass("Conversation", "speaker")}>{props.speaker}</Text>
                </View>
              </Show>
              <Show when={props.showControls ?? false}>
                <View class="flex-row flex-wrap items-center gap-xs" role="toolbar" label={props.speaker || t("rpg.talk.narration")}>
                  <Button variant="ghost-muted" size="sm" leadingIcon="book" disabled={!(props.canBacklog ?? true)} onPress={(e) => props.onBacklog?.(e)}>
                    <Text>{t("rpg.talk.backlog")}</Text>
                  </Button>
                  <Button variant="ghost-muted" size="sm" disabled={!(props.canSkip ?? false)} onPress={(e) => props.onSkip?.(e)}>
                    <Text>{t("rpg.talk.skip")}</Text>
                  </Button>
                  <Button
                    variant="ghost-muted"
                    size="sm"
                    pressed={props.auto ?? false}
                    disabled={!(props.canAuto ?? true)}
                    onPress={(e) => props.onToggleAuto?.(e)}
                  >
                    <Text>{t("rpg.talk.auto")}</Text>
                  </Button>
                </View>
              </Show>
            </View>

            <View class="min-h-xxl justify-center">
              <Show
                when={parsed().hasMarkup}
                fallback={
                  <Text
                    class={packClass("Conversation", "line")}
                    data-narration={!props.speaker}
                    label={parsed().plainText}
                    revealChars={reveal()}
                  >
                    {props.line}
                  </Text>
                }
              >
                <RichText
                  class={packClass("Conversation", "line")}
                  spans={parsed().spans}
                  revealChars={reveal()}
                  label={parsed().plainText}
                />
              </Show>
            </View>

            <Show when={props.replies.length === 0}>
              <View class="flex-row items-center justify-end gap-sm">
                <View
                  class="flex-row items-center gap-sm"
                  role="button"
                  tabIndex={-1}
                  label={t("rpg.talk.continue")}
                  onPress={handleAdvance}
                >
                  <InputGlyph action="confirm" />
                  <Text class={packClass("Conversation", "continue-label")}>{t("rpg.talk.continue")}</Text>
                  <View class={`size-dot-lg ms-xs ${packClass("Conversation", "continue")}`} data-typing={isTyping()} />
                </View>
              </View>
            </Show>
          </View>

          <Show when={props.replies.length > 0}>
            <View class={`w-full h-line @Surface.hairline`} />
            <View
              class={`w-full flex-col gap-0.5 ${packClass("List", "cascade")}`}
              role="listbox"
              label={t("rpg.talk.replies")}
            >
              <For each={props.replies} key={(r) => r.id}>
                {(r) => (
                  <View
                    class={`group/row flex-row items-center gap-md w-full min-h-control-lg py-xs ps-sm pe-md ${packClass("Conversation", "reply")} ${packClass("List", "item")}`}
                    role="option"
                    tabIndex={0}
                    selected={r().id === props.selected}
                    onPress={(e) => props.onReply?.(e, r().id)}
                    data-used={r().used}
                  >
                    <InputGlyph keyLabel={t("rpg.talk.number", { number: r().number })} variant="badge" size="sm" />
                    <Show when={r().icon}>
                      <Icon class={`size-icon-lg @Layout.content ${packClass("Conversation", "reply-icon")}`} name={r().icon!} />
                    </Show>
                    <Text class={`@Layout.fill text-start ${packClass("Conversation", "reply-text")}`}>{r().text}</Text>
                    <Show when={r().tag}>
                      <Text class={`@Layout.content whitespace-nowrap ${packClass("Conversation", "tag", r().tagTone ?? "accent")}`}>{r().tag}</Text>
                    </Show>
                    <Show when={r().used}>
                      <Icon class={`size-icon @Layout.content ${packClass("Conversation", "used")}`} name="check" />
                    </Show>
                  </View>
                )}
              </For>
            </View>
          </Show>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ConversationProps>> = {
  default: {
    speaker: "Lady Marissa",
    portrait: 0,
    line: "The road ahead is dangerous. Once we cross the Ashbridge, there is no turning back.",
    replies: [
      { id: "r1", number: 1, text: "We have no choice. Lead the way.", used: false, icon: "sword", tag: "Resolve", tagTone: "gold" },
      { id: "r2", number: 2, text: "Perhaps we can bargain with the watch.", used: false, icon: "star", tag: "Persuade 80%", tagTone: "accent" },
      { id: "r3", number: 3, text: "Tell me again what lies beyond the bridge.", used: true },
    ],
    selected: "r1",
  },
  line: { speaker: "", portrait: 0, line: "The wind dies across the sunken courtyard.", replies: [], selected: "" },
  controls: { speaker: "Marissa", line: "There is still time to turn back before the bells toll.", showControls: true, canSkip: true, replies: [] },
  typing: { speaker: "Marissa", line: "The lanterns went out one by one.", rate: 30, replies: [] },
  auto: { speaker: "", line: "The bell rings across the marsh.", showControls: true, auto: true, replies: [] },
  disabled: { speaker: "", line: "Choose your answer before continuing.", showControls: true, canBacklog: false, canSkip: false, canAuto: false, replies: [] },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Continue" } as const;
