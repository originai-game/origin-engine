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
 * Commercial VN/RPG bottom-docked conversation box: auto-height dialogue bar
 * anchored to the foot of the screen, protruding speaker nameplate, portrait
 * bust breakout, bouncing continue indicator (▼), click-anywhere advance/skip,
 * and floating choices with optional icon and skill-check tags.
 */
export function RpgConversation(props: RpgConversationProps) {
  const clock = useClock();
  const world = useWorld();
  const finishedLine = createSignal("");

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
      class={`@container/conversation-body relative mt-auto w-full @Layout.content flex-col gap-md overflow-visible px-lg pb-lg pt-md ${props.class ?? ""}`}
      label={props.speaker ? props.speaker : t("rpg.talk.narration")}
    >
      <Show when={props.replies.length > 0}>
        <View
          class={`self-end w-pane-md max-w-full flex-col gap-xs ${packClass("List", "cascade")}`}
          role="listbox"
          label={t("rpg.talk.replies")}
        >
          <For each={props.replies} key={(r) => r.id}>
            {(r) => (
              <View class={`w-full ${packClass("List", "item")}`}>
                <View
                  class={`flex-row items-center justify-start gap-sm group/row relative ${packClass("RpgConversation", "reply")} w-full min-h-control py-sm px-md ${packClass("Plate", "frame", "tight")} ${r().id === props.selected ? "border-accent ring-hairline ring-accent" : ""} ${packClass("RpgConversation", "reply-state")}`}
                  role="option"
                  tabIndex={0}
                  selected={r().id === props.selected}
                  onPress={(e) => props.onReply?.(e, r().id)}
                  data-used={r().used}
                  data-selected={r().id === props.selected}
                >
                  <View class={`absolute start-0 inset-y-0 w-indicator ${packClass("RpgConversation", "indicator")} hidden group-data-selected/row:block`} />
                  <Badge
                    tone={r().id === props.selected ? "gold" : "neutral"}
                    variant={r().id === props.selected ? "solid" : "soft"}
                    class={`min-w-icon-lg justify-center @Layout.content ${packClass("RpgConversation", "number")}`}
                  >
                    {t("rpg.talk.number", { number: r().number })}
                  </Badge>
                  <Show when={r().icon}>
                    <Icon class="size-icon-sm text-gold @Layout.content" name={r().icon!} />
                  </Show>
                  <Text class="@Layout.fill text-start font-medium">{r().text}</Text>
                  <Show when={r().tag}>
                    <Badge tone={r().tagTone ?? "accent"} variant="soft" class="@Layout.content">
                      <Text class="whitespace-nowrap">{r().tag}</Text>
                    </Badge>
                  </Show>
                  <Show when={r().used}>
                    <Icon class="size-icon-xs text-fg-subtle @Layout.content" name="check" />
                  </Show>
                  <View class={`${packClass("RpgConversation", "marker")} size-dot-lg @Layout.content invisible group-data-selected/row:visible`} />
                </View>
              </View>
            )}
          </For>
        </View>
      </Show>

      <View
        class={`relative w-full overflow-visible ${packClass("Plate", "frame")} ${packClass("RpgConversation", "root")} px-lg py-md`}
        onPress={handleAdvance}
        onAction={{ confirm: handleAdvance }}
      >
        <View class={`absolute start-lg end-3/10 top-0 h-line ${packClass("RpgConversation", "sheen")} pointer-events-none`} />

        <View class="flex-row items-end gap-lg overflow-visible @max-reflow/conversation-body:flex-col @max-reflow/conversation-body:items-stretch">
          <Show when={props.portrait}>
            <View class="relative -mt-3xl self-end @Layout.content overflow-visible @max-reflow/conversation-body:mt-0 @max-reflow/conversation-body:self-start">
              <Image
                class="w-3xl h-4xl rounded-card object-cover object-top shadow-lg border border-border @max-reflow/conversation-body:size-art"
                src={props.portrait}
              />
            </View>
          </Show>

          <View class="@Layout.fill flex-col gap-sm overflow-visible">
            <View class="flex-row items-center justify-between gap-sm overflow-visible">
              <Show when={props.speaker} fallback={<View class="@Layout.fill" />}>
                <View class="-mt-xl self-start overflow-visible">
                  <Badge
                    tone="gold"
                    variant="solid"
                    class={`${packClass("RpgConversation", "speaker")} px-md py-xs shadow-md`}
                  >
                    <Text class="font-display font-bold tracking-wide">{props.speaker}</Text>
                  </Badge>
                </View>
              </Show>

              <Show when={props.showControls ?? false}>
                <Toolbar
                  class="flex-row flex-wrap items-center gap-xs"
                  label={props.speaker || t("rpg.talk.narration")}
                >
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={!(props.canBacklog ?? true)}
                    onPress={(e) => props.onBacklog?.(e)}
                  >
                    <Text>{t("rpg.talk.backlog")}</Text>
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={!(props.canSkip ?? false)}
                    onPress={(e) => props.onSkip?.(e)}
                  >
                    <Text>{t("rpg.talk.skip")}</Text>
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    class="group/auto relative"
                    pressed={props.auto ?? false}
                    disabled={!(props.canAuto ?? true)}
                    onPress={(e) => props.onToggleAuto?.(e)}
                    data-selected={props.auto ?? false}
                  >
                    <View class={`absolute start-0 inset-y-xs w-indicator ${packClass("RpgConversation", "auto-mark")} hidden group-data-selected/auto:block`} />
                    <Text>{t("rpg.talk.auto")}</Text>
                  </Button>
                </Toolbar>
              </Show>
            </View>

            <View class="min-h-xl justify-center py-xs">
              <Text class={`${packClass("RpgConversation", "line")} leading-relaxed`} label={props.line}>
                {shown()}
              </Text>
            </View>

            <Show when={props.replies.length === 0}>
              <View class="flex-row items-center justify-end gap-sm pt-xxs">
                <Button
                  variant="ghost"
                  size="sm"
                  class="gap-xs"
                  onPress={handleAdvance}
                  onAction={{ confirm: handleAdvance }}
                >
                  <InputGlyph action="confirm" />
                  <Text class="text-xs font-semibold uppercase tracking-kicker text-fg-muted">
                    {t("rpg.talk.continue")}
                  </Text>
                  <Text class="text-gold text-sm font-bold animate-nudge">▼</Text>
                </Button>
              </View>
            </Show>
          </View>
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
