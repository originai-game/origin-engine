import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Panel } from "../../controls/panel";
import { Progress } from "../../controls/progress";
import "./quest-log.en.strings.ts";

/** A quest row: group a group's id; tracked the one the HUD follows; fresh an update the player has not read. */
export interface QuestLogQuest {
  /** Stable key; `selected` and the callbacks name the quest by it. */
  id: string;
  /** The id of its group; a quest whose group is not in `groups` is not listed. */
  group: string;
  /** The quest's name, on one line. */
  name: string;
  /** The HUD follows this quest: its diamond lit gold (not in a done group). */
  tracked: boolean;
  /** An update the player has not read: a New word at the row's end (not in a done group). */
  fresh: boolean;
  /** The quest's type glyph before its name (an icon name: crown, sword, map); none draws no glyph. */
  icon?: string;
  /** A short line under the name (region, recommended level); omitted or empty hides it. */
  detail?: string;
  /** Progress through the quest, a 0..1 fraction (clamped), as the game counts it; none draws no meter, nor does a done group. */
  progress?: number;
}

export interface QuestLogProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The log's heading (Quest Journal); also its label. */
  title: string;
  /** Draw the list alone, without its window, where a host window holds it (QuestJournal); the title still labels the list. Default false. */
  hideTitle?: boolean;
  /** The groups in order, keyed rows of { id, label, done }: done marks the group of finished quests, shown struck and quiet. A group with no quests is not shown. */
  groups: ReadonlyArray<{ id: string; label: string; done: boolean }>;
  /** The quests, keyed rows of { id, group, name, tracked, fresh }: group a group's id; tracked the one the HUD follows; fresh an update the player has not read. */
  quests: ReadonlyArray<QuestLogQuest>;
  /** The id of the quest shown in detail, its row selected; empty is none. */
  selected: string;
  /** A quest row pressed: the event and the quest's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The `details` action on a focused row, or an agent's track request: the event and the quest's id; the game flips `tracked`. */
  onTrack?: (e: UiEvent, key?: string) => void;
}

/** The quests under their group kickers, each a row with its tracking diamond; QuestJournal holds it in its own window. */
function QuestRows(props: QuestLogProps) {
  return (
    <Show
      when={props.quests.length}
      fallback={
        <View class="justify-center items-center w-full py-6" role="status">
          <Text class={packClass("QuestLog", "empty")}>{t("rpg.quests.empty")}</Text>
        </View>
      }
    >
      <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="py-1 gap-4">
        <For each={props.groups}>
          {(g) => {
            const groupQuests = () => props.quests.filter((q) => q.group === g().id);
            return (
              <Show when={groupQuests().length > 0}>
                <View class="w-full gap-1" label={g().label} data-done={g().done}>
                  <View class="flex-row items-center gap-3 px-2 pb-1" role="heading" level={3}>
                    <Text class={`whitespace-nowrap text-ellipsis overflow-hidden ${packClass("QuestLog", "group")}`} data-done={g().done}>
                      {g().label}
                    </Text>
                    <View class={`@Layout.fill ${packClass("QuestLog", "rule")}`} />
                  </View>
                  <View class="w-full gap-0.5" role="listbox" label={g().label}>
                    <For each={groupQuests()} key={(q) => q.id}>
                      {(q) => (
                        <View
                          class={`group/row flex-row items-center w-full min-h-control-lg ps-3 pe-3 py-2 gap-3 ${packClass("QuestLog", "quest")}`}
                          role="option"
                          tabIndex={0}
                          data-fresh={q().fresh}
                          selected={q().id === props.selected}
                          label={q().name}
                          onPress={(e) => props.onChoose?.(e, q().id)}
                          onAction={{ details: (e) => props.onTrack?.(e, q().id) }}
                          data-tracked={q().tracked && !g().done}
                          data-done={g().done}
                          current={q().tracked}
                          agentActions={props.onTrack ? "track" : undefined}
                          onAgent={(e) => { if (e.key === "track") props.onTrack?.(e, q().id); }}
                        >
                          <View class={`@Layout.content size-dot-lg ${packClass("QuestLog", "marker")}`} data-tracked={q().tracked && !g().done} data-done={g().done} />
                          <Show when={q().icon}>
                            <Icon class={`@Layout.content size-icon-lg ${packClass("QuestLog", "glyph")}`} name={q().icon!} />
                          </Show>
                          <View class="@Layout.fill flex-col gap-1 min-w-0">
                            <Text class={`text-start whitespace-nowrap text-ellipsis overflow-hidden ${packClass("QuestLog", "name")}`}>
                              {q().name}
                            </Text>
                            <Show when={q().detail}>
                              <Text class={`text-start whitespace-nowrap text-ellipsis overflow-hidden ${packClass("QuestLog", "detail")}`}>
                                {q().detail}
                              </Text>
                            </Show>
                            <Show when={q().progress !== undefined && !g().done}>
                              <Progress size="sm" class="mt-0.5 max-w-pane-xs" value={Math.round(Math.min(1, Math.max(0, q().progress!)) * 100)} label={q().name} />
                            </Show>
                          </View>
                          <Show when={q().fresh && !g().done}>
                            <Text class={`@Layout.content ${packClass("QuestLog", "fresh")}`}>{t("rpg.quests.fresh")}</Text>
                          </Show>
                        </View>
                      )}
                    </For>
                  </View>
                </View>
              </Show>
            );
          }}
        </For>
      </Scroll>
    </Show>
  );
}

/**
 * The player's quests as a list grouped as the game groups it (main, side,
 * finished), with which one is tracked, which are new and how far each has
 * got. A window of rows under kickers and rules: a gold diamond on the
 * tracked quest, a hollow one on the rest, the selected row lit by the
 * selection bar, a New word on a fresh quest, a framed meter of its
 * progress; a finished group quiet and struck.
 *
 * Also known as: quest list, mission list, task list, objectives list, journal, quest tracker list.
 */
export function QuestLog(props: QuestLogProps) {
  return (
    <Show
      when={!props.hideTitle}
      fallback={
        <View class={`@Layout.pane w-full max-h-full ${props.class ?? ""}`} label={props.title}>
          <QuestRows {...props} />
        </View>
      }
    >
      <Panel class={`@Layout.pane w-full max-h-full ${props.class ?? ""}`} icon="quest" title={props.title} bodyClass="min-h-0 px-3 py-3">
        <QuestRows {...props} />
      </Panel>
    </Show>
  );
}

export const fixtures: Record<string, Partial<QuestLogProps>> = {
  default: {"title":"Quest Journal","groups":[{"id":"main","label":"Main Quests","done":false},{"id":"side","label":"Side Quests","done":false},{"id":"done","label":"Completed","done":true}],"quests":[{"id":"crown","group":"main","name":"The Hollow Crown","tracked":true,"fresh":false,"icon":"crown","detail":"Greywater Keep · Level 14","progress":0.6},{"id":"bell","group":"side","name":"The Sunken Bell","tracked":false,"fresh":true,"icon":"map","detail":"Drowned Abbey · Level 12","progress":0.25},{"id":"wolves","group":"side","name":"Wolves at the Mill","tracked":false,"fresh":false,"icon":"sword","detail":"Millbrook · Level 10","progress":0.8},{"id":"heir","group":"done","name":"The Lost Heir","tracked":false,"fresh":false,"icon":"crown","detail":"Greywater Keep"}],"selected":"crown"},
  empty: {"title":"Quest Journal","groups":[],"quests":[],"selected":""},
  overflow: {"title":"Quest Journal of the Long Campaign","groups":[{"id":"main","label":"Main Quests of the Second Act","done":false},{"id":"side","label":"Side Quests","done":false},{"id":"done","label":"Completed","done":true}],"quests":[{"id":"crown","group":"main","name":"The Hollow Crown","tracked":true,"fresh":false},{"id":"gate","group":"main","name":"Ashes of the Ninefold Gate beneath the Drowned Abbey","tracked":false,"fresh":true},{"id":"bell","group":"side","name":"The Sunken Bell","tracked":false,"fresh":false},{"id":"lantern","group":"side","name":"A Lantern for the Ferryman’s Daughter","tracked":false,"fresh":true},{"id":"heir","group":"done","name":"The Lost Heir","tracked":false,"fresh":false},{"id":"mill","group":"done","name":"Wolves at the Mill","tracked":false,"fresh":false}],"selected":"crown"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"details":"Track"} as const;
