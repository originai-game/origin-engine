import { For, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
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
  /** The close event, with the row's key where it comes from a row. */
  onClose?: (e: UiEvent, key?: string) => void;
  /** The older event, with the row's key where it comes from a row. */
  onOlder?: (e: UiEvent, key?: string) => void;
  /** The replay event, with the row's key where it comes from a row. */
  onReplay?: (e: UiEvent, key?: string) => void;
  /** The stop event, with the row's key where it comes from a row. */
  onStop?: (e: UiEvent, key?: string) => void;
}

/**
 * The conversation's history: the title and Close, then the lines as cut
 * cards — the speaker in gold small capitals, narration quiet and in
 * italics, the line replaying washed gold with a gold bar — with Load
 * earlier lines over them and Replay or Stop replay under a replayable
 * one. Reports close, older, replay and stop (an entry's key). Answers
 * the back action.
 */
export function RpgConversationBacklog(props: RpgConversationBacklogProps) {
  return (
    <View class={`@container/conversation-backlog-body @Layout.pane w-full gap-3 ${packClass("RpgConversationBacklog", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title || t("rpg.talk.history")} busy={(props.loading ?? false)} onAction={{ back: (e) => props.onClose?.(e) }}>
      <View class={`flex-row flex-wrap items-center gap-2 ${packClass("RpgConversationBacklog", "header")} pb-2`}>
        <Text class={`@Layout.viewport ${packClass("RpgConversationBacklog", "title")}`}>
          {props.title || t("rpg.talk.history")}
        </Text>
        <Button size="sm" class="gap-1 px-4" onPress={(e) => props.onClose?.(e)}>
          <Text>{t("rpg.talk.close")}</Text>
        </Button>
      </View>
      <Show when={(props.loading ?? false)}>
        <View class={`flex-row items-center ${packClass("RpgConversationBacklog", "status")} gap-2 p-2 ${packClass("Well", "frame")}`} role="status">
          <Spinner name={t("rpg.talk.historyLoading")} />
          <Text class="">{t("rpg.talk.historyLoading")}</Text>
        </View>
      </Show>
      <Scroll class="@Layout.fill mask-scroll-y" contentClass={`gap-2 ${packClass("List", "cascade")}`} role="log" label={t("rpg.talk.history")}>
        <Show when={(props.hasOlder ?? false)}>
          <Button size="sm" variant="ghost" class="gap-1 self-center px-4" disabled={(props.loading ?? false)} onPress={(e) => props.onOlder?.(e)}>
            <Text>{t("rpg.talk.older")}</Text>
          </Button>
        </Show>
        <For each={(props.lines ?? [])} key={(entry) => entry.id}>
          {(entry) => (
          <View class={`group/row relative ${packClass("RpgConversationBacklog", "entry")} py-2.5 px-3.5 gap-1.5 ${entry().id === props.playing ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")} ${packClass("RpgConversationBacklog", "entry-state")}`} data-playing={entry().id === props.playing}>
            <View class={`absolute start-0 inset-y-0 w-indicator ${packClass("RpgConversationBacklog", "rail")} hidden group-data-playing/row:block`} />
            <Text class={`${packClass("RpgConversationBacklog", "speaker")}`} data-narration={!entry().speaker}>
              {entry().speaker || t("rpg.talk.narration")}
            </Text>
            <Text class={`${packClass("RpgConversationBacklog", "text")}`} data-narration={!entry().speaker}>
              {entry().text}
            </Text>
            <Show when={entry().id === props.playing} fallback={
                <Show when={entry().canReplay}>
                  <Button size="sm" variant="ghost" class="gap-1 self-start" disabled={(props.loading ?? false)} onPress={(e) => props.onReplay?.(e, entry().id)}>
                    <Text>{t("rpg.talk.replay", { speaker: entry().speaker || t("rpg.talk.narration") })}</Text>
                  </Button>
                </Show>
            }>
              <Button size="sm" variant="primary" class="gap-1 self-start" onPress={(e) => props.onStop?.(e, entry().id)}>
                <Text>{t("rpg.talk.stop")}</Text>
              </Button>
            </Show>
          </View>
          )}
        </For>
        <Show when={!(props.lines ?? []).length && !(props.loading ?? false)}>
          <EmptyState icon="star" title={t("rpg.talk.historyEmpty")} />
        </Show>
      </Scroll>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgConversationBacklogProps>> = {
  default: {"title":"","lines":[{"id":"a","speaker":"Lady Marissa","text":"The road ahead is dangerous.","canReplay":true},{"id":"b","speaker":"Brenna","text":"We have no choice.","canReplay":false},{"id":"c","speaker":"","text":"The wind dies.","canReplay":false}],"playing":"","hasOlder":true,"loading":false},
  empty: {},
  loading: {"loading":true},
  playing: {"playing":"a","lines":[{"id":"a","speaker":"Lady Marissa","text":"The road ahead is dangerous.","canReplay":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Close history"} as const;
