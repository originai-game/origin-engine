import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { IconButton } from "../../controls/icon-button";
import { EmptyState } from "../base/empty-state";
import { Spinner } from "../base/spinner";
import "./dialogue.en.strings.ts";

export interface RpgConversationBacklogProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The history title; empty uses Conversation history. */
  title?: string;
  /** Chronological keyed { id, speaker, text, canReplay } entries. Empty speaker is narration. The game supplies history and audio availability; lines keep their original wording. Default []. */
  lines?: ReadonlyArray<{ id: string; speaker: string; text: string; canReplay: boolean }>;
  /** The entry currently replaying; empty means no replay. The game owns playback and reports completion by clearing this id. */
  playing?: string;
  /** Earlier history is available; older asks the game to prepend it, preserving row ids. Default false. */
  hasOlder?: boolean;
  /** History is loading; earlier-line and replay actions are disabled, close remains available. Default false. */
  loading?: boolean;
  /** The close button pressed or the `back` action: the event only, no key. Available while loading. */
  onClose?: (e: UiEvent, key?: string) => void;
  /** The "load earlier lines" button pressed (shown with `hasOlder`, disabled while loading): the event only, no key. */
  onOlder?: (e: UiEvent, key?: string) => void;
  /** A line's Replay button pressed (shown when it `canReplay` and is not playing; disabled while loading): the event and the line's id. */
  onReplay?: (e: UiEvent, key?: string) => void;
  /** The playing line's Stop button pressed: the event and the line's id. */
  onStop?: (e: UiEvent, key?: string) => void;
}

/**
 * The lines already spoken in a conversation, for the player to read back and
 * replay voiced ones: the game gives the history, which line is playing and
 * whether older lines exist. A scrolling log: each line a plate with the
 * speaker's name in gold display type beside a portrait mark, the line in
 * large type, narration quiet and in italics; the line replaying lit gold
 * with a pulsing bar and Stop, a replayable one offering Replay. Load
 * earlier lines heads the log. Reports close, older, replay and stop (an
 * entry's key) and answers back.
 *
 * Also known as: dialogue log, backlog, chat history, message log, transcript, text history.
 */
export function RpgConversationBacklog(props: RpgConversationBacklogProps) {
  return (
    <View class={`@container/conversation-backlog-body @Layout.pane w-pane-lg max-w-full max-h-full gap-md ${packClass("RpgConversationBacklog", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title || t("rpg.talk.history")} busy={(props.loading ?? false)} onAction={{ back: (e) => props.onClose?.(e) }}>
      <View class={`flex-row items-center gap-md pb-sm ${packClass("RpgConversationBacklog", "header")}`}>
        <Icon class="size-icon-xl text-gold" name="book" />
        <Text class={`@Layout.viewport ${packClass("RpgConversationBacklog", "title")}`}>
          {props.title || t("rpg.talk.history")}
        </Text>
        <IconButton size="lg" icon="close" label={t("rpg.talk.close")} onPress={(e) => props.onClose?.(e)} />
      </View>
      <Show when={(props.loading ?? false)}>
        <View class={`flex-row items-center gap-sm p-sm ${packClass("RpgConversationBacklog", "status")} ${packClass("Well", "frame")}`} role="status">
          <Spinner name={t("rpg.talk.historyLoading")} />
          <Text>{t("rpg.talk.historyLoading")}</Text>
        </View>
      </Show>
      <Scroll class="@Layout.fill mask-scroll-y" contentClass={`w-full gap-sm ${packClass("List", "cascade")}`} role="log" label={t("rpg.talk.history")}>
        <Show when={(props.hasOlder ?? false)}>
          <Button size="md" variant="ghost" leadingIcon="chevronDown" class="self-center" disabled={(props.loading ?? false)} onPress={(e) => props.onOlder?.(e)}>
            <Text>{t("rpg.talk.older")}</Text>
          </Button>
        </Show>
        <For each={(props.lines ?? [])} key={(entry) => entry.id}>
          {(entry) => (
            <View
              class={`group/row relative flex-row items-start gap-md py-md ps-lg pe-md corner-cut ${packClass("RpgConversationBacklog", "entry")} ${packClass("List", "item")}`}
              data-playing={entry().id === props.playing}
              data-narration={!entry().speaker}
            >
              <View class={`absolute start-0 inset-y-0 w-indicator ${packClass("RpgConversationBacklog", "rail")}`} />
              <View class={`size-lg @Layout.content items-center justify-center clip-octagon ${packClass("RpgConversationBacklog", "mark")}`}>
                <Show when={entry().speaker} fallback={<Icon class="size-icon-lg" name="book" />}>
                  <Text class="font-display text-2xl font-bold">{Array.from(entry().speaker)[0] ?? ""}</Text>
                </Show>
              </View>
              <View class="@Layout.fill min-w-0 gap-xs">
                <Text class={packClass("RpgConversationBacklog", "speaker")} data-narration={!entry().speaker}>
                  {entry().speaker || t("rpg.talk.narration")}
                </Text>
                <Text class={packClass("RpgConversationBacklog", "text")} data-narration={!entry().speaker}>
                  {entry().text}
                </Text>
              </View>
              <Show when={entry().id === props.playing} fallback={
                <Show when={entry().canReplay}>
                  <IconButton size="md" icon="play" label={t("rpg.talk.replay", { speaker: entry().speaker || t("rpg.talk.narration") })} disabled={(props.loading ?? false)} onPress={(e) => props.onReplay?.(e, entry().id)} />
                </Show>
              }>
                <IconButton size="md" variant="primary" icon="pause" label={t("rpg.talk.stop")} onPress={(e) => props.onStop?.(e, entry().id)} />
              </Show>
            </View>
          )}
        </For>
        <Show when={!(props.lines ?? []).length && !(props.loading ?? false)}>
          <EmptyState icon="book" title={t("rpg.talk.historyEmpty")} />
        </Show>
      </Scroll>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgConversationBacklogProps>> = {
  default: {"title":"","lines":[{"id":"a","speaker":"Lady Marissa","text":"The road ahead is dangerous. Once we cross the Ashbridge, there is no turning back.","canReplay":true},{"id":"b","speaker":"Brenna","text":"We have no choice. Lead the way.","canReplay":true},{"id":"c","speaker":"","text":"The wind dies across the sunken courtyard.","canReplay":false},{"id":"d","speaker":"Lady Marissa","text":"Then keep your blade close and your lantern closer.","canReplay":true}],"playing":"b","hasOlder":true,"loading":false},
  empty: {},
  loading: {"loading":true},
  playing: {"playing":"a","lines":[{"id":"a","speaker":"Lady Marissa","text":"The road ahead is dangerous.","canReplay":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Close history"} as const;
