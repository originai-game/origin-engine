import { For, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { IconButton } from "../../controls/icon-button";
import { Panel } from "../../controls/panel";
import { Spinner } from "../base/spinner";
import "./dialogue.en.strings.ts";

export interface ConversationBacklogProps {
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
  /** The close button pressed or the `back` action: the event only. Available while loading. */
  onClose?: (e: UiEvent) => void;
  /** The "load earlier lines" button pressed (shown with `hasOlder`, disabled while loading): the event only. */
  onOlder?: (e: UiEvent) => void;
  /** A line's Replay button pressed (shown when it `canReplay` and is not playing; disabled while loading): the event and the line's id. */
  onReplay?: (e: UiEvent, key?: string) => void;
  /** The playing line's Stop button pressed: the event and the line's id. */
  onStop?: (e: UiEvent, key?: string) => void;
}

/**
 * The lines already spoken in a conversation, for the player to read back and
 * replay voiced ones: the game gives the history, which line is playing and
 * whether older lines exist. A window of ruled lines: each the speaker's
 * name as a kicker over the line in large type, narration quiet and in
 * italics; the line replaying lit by the selection bar with Stop, a
 * replayable one offering Replay. Load earlier lines heads the log; the
 * foot band carries the keyed close. Reports close, older, replay and stop
 * (an entry's key) and answers back.
 *
 * Also known as: dialogue log, backlog, chat history, message log, transcript, text history.
 */
export function ConversationBacklog(props: ConversationBacklogProps) {
  const title = () => props.title || t("rpg.talk.history");
  return (
    <Panel
      onAction={{ back: (e) => props.onClose?.(e) }}
      class={`w-pane-lg max-w-full max-h-full ${props.class ?? ""}`}
      variant="flush"
      icon="book"
      title={title()}
      busy={props.loading ?? false}
      headerActions={() => <IconButton icon="close" label={t("rpg.talk.close")} onPress={(e) => props.onClose?.(e)} />}
      footer={() => <><View class="@Layout.fill" /><HintBar hints={[{ action: "back", label: t("rpg.talk.close"), onPress: (e) => props.onClose?.(e) }]} /></>}
    >
      <Show when={props.loading ?? false}>
        <View class={`flex-row items-center gap-sm mx-5 mt-4 px-4 py-2 ${packClass("ConversationBacklog", "status")}`} role="status">
          <Spinner size="sm" name={t("rpg.talk.historyLoading")} />
          <Text>{t("rpg.talk.historyLoading")}</Text>
        </View>
      </Show>
      <Scroll class="@Layout.fill min-h-0 mask-scroll-y" contentClass={`w-full px-3 py-3 gap-0 ${packClass("List", "cascade")}`} role="log" label={t("rpg.talk.history")}>
        <Show when={props.hasOlder ?? false}>
          <Button size="sm" variant="ghost-muted" leadingIcon="chevronUp" class="self-center mb-2" disabled={props.loading ?? false} onPress={(e) => props.onOlder?.(e)}>
            <Text>{t("rpg.talk.older")}</Text>
          </Button>
        </Show>
        <For each={props.lines ?? []} key={(entry) => entry.id}>
          {(entry, i) => (
            <View class={`w-full ${packClass("List", "item")}`}>
              <Show when={i() > 0}>
                <View class={`mx-3 ${packClass("ConversationBacklog", "rule")}`} />
              </Show>
              <View
                class={`group/row flex-row items-center gap-md py-3 ps-4 pe-3 ${packClass("ConversationBacklog", "entry")}`}
                selected={entry().id === props.playing}
                data-narration={!entry().speaker}
              >
                <View class="@Layout.fill min-w-0 gap-1.5">
                  <Text class={packClass("ConversationBacklog", "speaker")} data-narration={!entry().speaker}>
                    {entry().speaker || t("rpg.talk.narration")}
                  </Text>
                  <Text class={packClass("ConversationBacklog", "text")} data-narration={!entry().speaker}>
                    {entry().text}
                  </Text>
                </View>
                <Show when={entry().id === props.playing} fallback={
                  <Show when={entry().canReplay}>
                    <IconButton size="md" icon="play" label={t("rpg.talk.replay", { speaker: entry().speaker || t("rpg.talk.narration") })} disabled={props.loading ?? false} onPress={(e) => props.onReplay?.(e, entry().id)} />
                  </Show>
                }>
                  <IconButton size="md" variant="primary" icon="pause" label={t("rpg.talk.stop")} onPress={(e) => props.onStop?.(e, entry().id)} />
                </Show>
              </View>
            </View>
          )}
        </For>
        <Show when={!(props.lines ?? []).length && !(props.loading ?? false)}>
          <Text class={`self-center py-6 ${packClass("ConversationBacklog", "empty")}`}>{t("rpg.talk.historyEmpty")}</Text>
        </Show>
      </Scroll>
    </Panel>
  );
}

export const fixtures: Record<string, Partial<ConversationBacklogProps>> = {
  default: {"title":"","lines":[{"id":"a","speaker":"Lady Marissa","text":"The road ahead is dangerous. Once we cross the Ashbridge, there is no turning back.","canReplay":true},{"id":"b","speaker":"Brenna","text":"We have no choice. Lead the way.","canReplay":true},{"id":"c","speaker":"","text":"The wind dies across the sunken courtyard.","canReplay":false},{"id":"d","speaker":"Lady Marissa","text":"Then keep your blade close and your lantern closer.","canReplay":true}],"playing":"b","hasOlder":true,"loading":false},
  empty: {},
  loading: {"loading":true},
  playing: {"playing":"a","lines":[{"id":"a","speaker":"Lady Marissa","text":"The road ahead is dangerous.","canReplay":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Close history"} as const;
