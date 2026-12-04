import { For, Icon, Image, Show, Text, View, createEffect, createMemo, createSignal, packClass, t, untrack, useClock, useWorld, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Badge, type BadgeTone } from "../../controls/badge";
import { Button } from "../../controls/button";
import { InputGlyph } from "../../controls/input-glyph";
import { Toolbar } from "../../controls/toolbar";
import "./conversation.en.strings.ts";

export interface ConversationReply {
  id: string;
  number: number;
  text: string;
  used: boolean;
  /** Optional icon leading the reply (e.g. sword, star, key for skill checks). */
  icon?: string;
  /** Optional check/tag label (e.g. "Persuade 85%", "Quest"). */
  tag?: string;
  /** Optional tone for the check/tag badge. */
  tagTone?: BadgeTone;
}

export interface RpgConversationProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The speaker's name; empty is narration. */
  speaker: string;
  /** The speaker's portrait (og.load.texture); 0 hides it. */
  portrait: Texture | 0;
  /** What is said now. */
  line: string;
  /** Characters of the line shown per second, by the world's tick, starting again with each new line; 0 (and when left out) shows the line at once, and setting 0 finishes a line early. A screen reader always reads the whole line. */
  rate?: number;
  /** The player's replies, keyed rows of { id, number, text, used, icon?, tag?, tagTone? }: number the figure before it; used greys a reply already chosen. Empty shows a Continue cue. */
  replies: ReadonlyArray<ConversationReply>;
  /** The reply the focus rests on; empty is none. */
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
  /** The backlog event, with the row's key where it comes from a row. */
  onBacklog?: (e: UiEvent, key?: string) => void;
  /** The next event, with the row's key where it comes from a row. */
  onNext?: (e: UiEvent, key?: string) => void;
  /** The reply event, with the row's key where it comes from a row. */
  onReply?: (e: UiEvent, key?: string) => void;
  /** The skip event, with the row's key where it comes from a row. */
  onSkip?: (e: UiEvent, key?: string) => void;
  /** The toggleAuto event, with the row's key where it comes from a row. */
  onToggleAuto?: (e: UiEvent, key?: string) => void;
  /** The revealed event: the line is whole, once per line that was revealed at a rate. */
  onRevealed?: (e: UiEvent) => void;
}

/**
 * A game dialogue box docked at the foot of the screen: a portrait bust
 * breaking out of the box, the speaker's name plate on its edge, the line in
 * large type (typed out at `rate`), a pulsing continue arrow, and the
 * player's replies as numbered plates above it with optional icon and
 * check tags. Pressing the box finishes the line, then asks for the next;
 * the game decides what each reply does.
 */
export function RpgConversation(props: RpgConversationProps) {
  const clock = useClock();
  const world = useWorld();
  const finishedLine = createSignal("");

  let revealedStart = -1;
  let revealedLine = "";
  // The tick a line began: kept while the same text comes again (a store
  // that rebuilds each tick re-reads it), so the reveal advances.
  let startLine: string | null = null;
  let startTick = 0;
  const start = createMemo(() => {
    const line = props.line;
    if (line !== startLine) {
      startLine = line;
      startTick = untrack(clock).tick;
      revealedLine = "";
      revealedStart = -1;
    }
    return { line, tick: startTick };
  });

  const shown = createMemo(() => {
    const rate = props.rate ?? 0;
    const { line, tick } = start();
    if (rate <= 0 || finishedLine() === line || (revealedLine === line && revealedStart === tick)) return line;
    const chars = Array.from(line);
    const c = clock();
    const n = Math.floor((c.tick - tick) * c.dt * rate);
    if (n >= chars.length) {
      revealedLine = line;
      revealedStart = tick;
      return line;
    }
    return chars.slice(0, Math.max(n, 0)).join("");
  });

  const isTyping = () => shown() !== props.line;

  let told = "";
  createEffect(() => {
    const line = props.line;
    if ((props.rate ?? 0) > 0 && shown() === line && told !== line) {
      told = line;
      untrack(() => props.onRevealed?.({ world, type: "revealed", x: 0, y: 0, key: "", value: "", bounds: null, scroll: null }));
    }
  });

  const handleAdvance = (e: UiEvent) => {
    if (isTyping()) {
      finishedLine.set(props.line);
      return;
    }
    if (props.replies.length === 0) {
      props.onNext?.(e);
    }
  };

  return (
    <View
      class={`@container/conversation-body relative mt-auto w-full @Layout.content flex-col gap-md overflow-visible px-xl pb-xl pt-md ${props.class ?? ""}`}
      label={props.speaker ? props.speaker : t("rpg.talk.narration")}
    >
      <Show when={props.replies.length > 0}>
        <View
          class={`self-end w-pane-lg max-w-full flex-col gap-sm ${props.speaker ? "mb-xxl" : ""} ${packClass("List", "cascade")}`}
          role="listbox"
          label={t("rpg.talk.replies")}
        >
          <For each={props.replies} key={(r) => r.id}>
            {(r) => (
              <View
                class={`group/row flex-row items-center gap-md w-full min-h-control-lg py-sm ps-sm pe-lg corner-cut ${packClass("RpgConversation", "reply")} ${packClass("List", "item")}`}
                role="option"
                tabIndex={0}
                selected={r().id === props.selected}
                onPress={(e) => props.onReply?.(e, r().id)}
                data-used={r().used}
                data-selected={r().id === props.selected}
              >
                <View class={`size-control @Layout.content items-center justify-center clip-diamond ${packClass("RpgConversation", "number")}`}>
                  <Text class="font-display text-lg font-bold tabular-nums">{t("rpg.talk.number", { number: r().number })}</Text>
                </View>
                <Show when={r().icon}>
                  <Icon class="size-icon-lg text-gold @Layout.content" name={r().icon!} />
                </Show>
                <Text class="@Layout.fill text-start text-lg font-semibold leading-snug">{r().text}</Text>
                <Show when={r().tag}>
                  <Badge tone={r().tagTone ?? "accent"} variant="solid" class="@Layout.content">
                    <Text class="text-sm font-bold whitespace-nowrap">{r().tag}</Text>
                  </Badge>
                </Show>
                <Show when={r().used}>
                  <Icon class="size-icon text-fg-subtle @Layout.content" name="check" />
                </Show>
              </View>
            )}
          </For>
        </View>
      </Show>

      <View
        class={`relative w-full overflow-visible flex-row items-stretch gap-xl px-xl py-lg ${packClass("RpgConversation", "box")}`}
        onPress={handleAdvance}
        onAction={{ confirm: handleAdvance }}
      >
        <View class={`absolute inset-x-xl top-0 h-line-thick ${packClass("RpgConversation", "sheen")} pointer-events-none`} />
        <Show when={props.portrait}>
          <View class={`relative -mt-4xl w-4xl h-5xl @Layout.content self-end overflow-hidden corner-cut @max-reflow/conversation-body:hidden ${packClass("RpgConversation", "portrait")}`}>
            <Image class="size-full object-cover object-top" src={props.portrait} />
          </View>
        </Show>

        <View class="@Layout.fill min-w-0 flex-col gap-sm overflow-visible">
          <View class="flex-row items-start justify-between gap-md overflow-visible">
            <Show when={props.speaker} fallback={<View class="@Layout.fill" />}>
              <View class={`-mt-3xl self-start px-xl py-xs corner-cut ${packClass("RpgConversation", "nameplate")}`}>
                <Text class={packClass("RpgConversation", "speaker")}>{props.speaker}</Text>
              </View>
            </Show>
            <Show when={props.showControls ?? false}>
              <Toolbar class="flex-row flex-wrap items-center gap-xs" label={props.speaker || t("rpg.talk.narration")}>
                <Button variant="ghost" size="sm" leadingIcon="book" disabled={!(props.canBacklog ?? true)} onPress={(e) => props.onBacklog?.(e)}>
                  <Text>{t("rpg.talk.backlog")}</Text>
                </Button>
                <Button variant="ghost" size="sm" disabled={!(props.canSkip ?? false)} onPress={(e) => props.onSkip?.(e)}>
                  <Text>{t("rpg.talk.skip")}</Text>
                </Button>
                <Button
                  variant={props.auto ? "neutral" : "ghost"}
                  size="sm"
                  pressed={props.auto ?? false}
                  disabled={!(props.canAuto ?? true)}
                  onPress={(e) => props.onToggleAuto?.(e)}
                >
                  <Text class={props.auto ? "text-gold" : ""}>{t("rpg.talk.auto")}</Text>
                </Button>
              </Toolbar>
            </Show>
          </View>

          <View class="min-h-xxl justify-center">
            <Text class={packClass("RpgConversation", "line")} data-narration={!props.speaker} label={props.line}>
              {shown()}
            </Text>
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
                <Text class="text-base font-semibold text-fg-muted">{t("rpg.talk.continue")}</Text>
                <View class={`size-icon-lg items-center justify-center ${packClass("RpgConversation", "continue")}`} data-typing={isTyping()}>
                  <Icon class="size-icon-lg" name="chevronDown" />
                </View>
              </View>
            </View>
          </Show>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgConversationProps>> = {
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
