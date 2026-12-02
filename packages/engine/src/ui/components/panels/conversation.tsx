import { For, Image, Show, Text, View, createEffect, createMemo, packClass, t, untrack, useClock, useWorld, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import "./conversation.en.strings.ts";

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
  /** The player's replies, keyed rows of { id, number, text, used }: number the figure before it; used greys a reply already chosen. Empty shows a Continue button. */
  replies: ReadonlyArray<{ id: string; number: number; text: string; used: boolean }>;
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
 * A conversation across the foot of the screen: the speaker's portrait,
 * name and line, and the player's numbered replies. Reports reply (a
 * reply's key) and next (the Continue button, or confirm, while there are
 * no replies). With a rate the line shows a few characters at a time by
 * the world's tick (always whole to a screen reader) and reports revealed
 * once it is whole; the game decides what a press before that does.
 *
 * The line types out under reduced motion too: the TSX UI cannot read the
 * setting yet.
 */
export function RpgConversation(props: RpgConversationProps) {
  const clock = useClock();
  const world = useWorld();
  // The tick the line started on: a new line starts its reveal again.
  let revealedStart = -1;
  let revealedLine = "";
  const start = createMemo(() => {
    const line = props.line;
    const tick = untrack(clock).tick;
    if (line !== revealedLine) {
      revealedLine = "";
      revealedStart = -1;
    }
    return { line, tick };
  });
  const shown = createMemo(() => {
    const rate = props.rate ?? 0;
    const { line, tick } = start();
    if (rate <= 0 || (revealedLine === line && revealedStart === tick)) return line;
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
  // Revealed once a line shown at a rate is whole.
  let told = "";
  createEffect(() => {
    const line = props.line;
    if ((props.rate ?? 0) > 0 && shown() === line && told !== line) {
      told = line;
      untrack(() => props.onRevealed?.({ world, type: "revealed", x: 0, y: 0, key: "", value: "", bounds: null, scroll: null }));
    }
  });
  return (
    <View class={`@container/conversation-body flex-row @Layout.fill flex-wrap overflow-y-auto gap-4 ${packClass("Plate", "frame")} ${packClass("RpgConversation", "root")} ${props.class ?? ""}`} label={props.speaker ? props.speaker : t("rpg.talk.narration")}>
      <View class={`absolute start-lg end-3/10 top-0 h-line ${packClass("RpgConversation", "sheen")} pointer-events-none`} />
      <Show when={props.portrait}>
        <Image class="w-3xl object-cover object-top @max-reflow/conversation-body:size-art @Layout.content" src={props.portrait} />
      </Show>
      <View class="w-21/50 py-3 px-0 gap-2 @max-reflow/conversation-body:w-full @max-reflow/conversation-body:@Layout.fill @max-reflow/conversation-body:p-0">
        <Show when={props.speaker}>
          <Badge tone="gold" variant="solid" class={`self-start ${packClass("RpgConversation", "speaker")} px-3 py-0.5 max-w-full`}>
            {props.speaker}
          </Badge>
        </Show>
        <Text class={`${packClass("RpgConversation", "line")}`} label={props.line}>
          {shown()}
        </Text>
        <Show when={(props.showControls ?? false)}>
          <Toolbar class="flex-row flex-wrap items-center gap-1" label={props.speaker || t("rpg.talk.narration")}>
            <Button class="gap-1 min-h-control px-4" disabled={!(props.canBacklog ?? true)} onPress={(e) => props.onBacklog?.(e)}>
              <Text>{t("rpg.talk.backlog")}</Text>
            </Button>
            <Button class="gap-1 min-h-control px-4" disabled={!(props.canSkip ?? false)} onPress={(e) => props.onSkip?.(e)}>
              <Text>{t("rpg.talk.skip")}</Text>
            </Button>
            <Button class="gap-1 group/auto relative min-h-control px-4" pressed={(props.auto ?? false)} disabled={!(props.canAuto ?? true)} onPress={(e) => props.onToggleAuto?.(e)} data-selected={(props.auto ?? false)}>
              <View class={`absolute start-0 inset-y-0 w-indicator ${packClass("RpgConversation", "auto-mark")} hidden group-data-selected/auto:block`} />
              <Text>{t("rpg.talk.auto")}</Text>
            </Button>
          </Toolbar>
        </Show>
      </View>
      <Show when={props.replies.length} fallback={
          <View class="@Layout.fill items-end justify-end p-3 gap-2 @max-reflow/conversation-body:@Layout.break @max-reflow/conversation-body:p-0">
            <Button onPress={(e) => props.onNext?.(e)} onAction={{ confirm: (e) => props.onNext?.(e) }}>
              <Text>{t("rpg.talk.continue")}</Text>
            </Button>
          </View>
      }>
        <View class={`@Layout.fill justify-center py-3 px-0 gap-1 @max-reflow/conversation-body:@Layout.break @max-reflow/conversation-body:p-0 ${packClass("List", "cascade")}`} role="listbox" label={t("rpg.talk.replies")}>
          <For each={props.replies} key={(r) => r.id}>
            {(r) => (
            <View class={`w-full ${packClass("List", "item")}`}>
              <View class={`flex-row items-center justify-start gap-1 group/row relative ${packClass("RpgConversation", "reply")} w-full min-h-control-sm pointer-coarse:min-h-control py-1.5 px-3 ${r().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("RpgConversation", "reply-state")}`} role="option" selected={r().id === props.selected} onPress={(e) => props.onReply?.(e, r().id)} data-used={r().used} data-selected={r().id === props.selected}>
                <View class={`absolute start-0 inset-y-0 w-indicator ${packClass("RpgConversation", "indicator")} hidden group-data-selected/row:block`} />
                <View class="flex-row items-center w-full gap-3">
                  <Badge tone={r().id === props.selected ? "gold" : "neutral"} variant={r().id === props.selected ? "solid" : "soft"} class={`min-w-icon-lg justify-center ${packClass("RpgConversation", "number")}`}>
                    {t("rpg.talk.number", { number: r().number })}
                  </Badge>
                  <Text class="@Layout.fill text-start">{r().text}</Text>
                  <View class={`${packClass("RpgConversation", "marker")} size-dot-lg @Layout.content invisible group-data-selected/row:visible`} />
                </View>
              </View>
            </View>
            )}
          </For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgConversationProps>> = {
  default: {"speaker":"Lady Marissa","portrait":0,"line":"The road ahead is dangerous.","replies":[{"id":"r1","number":1,"text":"We have no choice.","used":false},{"id":"r2","number":2,"text":"Perhaps another way.","used":true}],"selected":"r1"},
  line: {"speaker":"","portrait":0,"line":"The wind dies.","replies":[],"selected":""},
  controls: {"speaker":"Marissa","line":"There is still time to turn back.","showControls":true,"canSkip":true,"replies":[]},
  typing: {"speaker":"Marissa","line":"The lanterns went out one by one.","rate":30,"replies":[]},
  auto: {"speaker":"","line":"The bell rings across the marsh.","showControls":true,"auto":true,"replies":[]},
  disabled: {"speaker":"","line":"Choose your answer before continuing.","showControls":true,"canBacklog":false,"canSkip":false,"canAuto":false,"replies":[]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Continue"} as const;
